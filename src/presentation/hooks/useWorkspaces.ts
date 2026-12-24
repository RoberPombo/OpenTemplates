/**
 * Orquestación de workspaces (carga, polling, selección, arranque/parada/borrado).
 * Consume los puertos del CompositionRoot vía contexto; el borrado delega en el
 * caso de uso DeleteWorkspace (política de confirmación en el dominio).
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { errorText } from "../../domain/shared";
import { groupWorkspacesByRepo } from "../../domain/workspace/grouping";
import { prefKeys } from "../../domain/repositories/Preferences";
import type {
  Bootstrap,
  ContextRuntimeInfo,
  Library,
  Repo,
  ServerInfo,
  ProfileManifest,
  Subprofile,
  Workspace,
} from "../../types";

const EMPTY_LIBRARY: Library = {
  agents: [],
  commands: [],
  plugins: [],
  skills: [],
  mcps: [],
};

const MAX_RECENT_WORKSPACES = 8;

/** Cadencia del sondeo con algún contexto activo o arrancando. */
export const WORKSPACES_POLL_ACTIVE_MS = 5_000;
/** Cadencia cuando no hay servidores corriendo. */
export const WORKSPACES_POLL_IDLE_MS = 15_000;

function sameStrings(left: readonly string[], right: readonly string[]): boolean {
  return left.length === right.length && left.every((value, index) => value === right[index]);
}

export function sameServerInfos(
  left: readonly ServerInfo[],
  right: readonly ServerInfo[],
): boolean {
  return (
    left.length === right.length &&
    left.every((item, index) => {
      const other = right[index];
      return (
        other !== undefined &&
        item.workspaceId === other.workspaceId &&
        item.contextHash === other.contextHash &&
        item.baseUrl === other.baseUrl &&
        item.password === other.password &&
        item.port === other.port &&
        item.pid === other.pid &&
        item.model === other.model &&
        sameStrings(item.models ?? [], other.models ?? [])
      );
    })
  );
}

export function sameRuntimeInfos(
  left: readonly ContextRuntimeInfo[],
  right: readonly ContextRuntimeInfo[],
): boolean {
  return (
    left.length === right.length &&
    left.every((item, index) => {
      const other = right[index];
      return (
        other !== undefined &&
        item.contextHash === other.contextHash &&
        item.state === other.state &&
        sameStrings(item.workspaces, other.workspaces) &&
        sameStrings(item.features, other.features) &&
        item.baseUrl === other.baseUrl &&
        item.lastActivityAt === other.lastActivityAt &&
        item.suspendedAt === other.suspendedAt &&
        item.lastResumeMs === other.lastResumeMs &&
        item.lastFreedBytes === other.lastFreedBytes
      );
    })
  );
}

function runtimeHasActivity(runtime: readonly ContextRuntimeInfo[]): boolean {
  return runtime.some((item) => item.state === "active" || item.state === "starting");
}

function parseRecentWorkspaces(value: string | null): string[] {
  if (!value) return [];
  try {
    const parsed: unknown = JSON.parse(value);
    if (!Array.isArray(parsed)) return [];
    return parsed
      .filter((item): item is string => typeof item === "string")
      .slice(0, MAX_RECENT_WORKSPACES);
  } catch {
    return [];
  }
}

export function useWorkspaces() {
  const root = useAppContext();

  const [boot, setBoot] = useState<Bootstrap | null>(null);
  const [workspaces, setWorkspaces] = useState<Workspace[]>([]);
  const [repos, setRepos] = useState<Repo[]>([]);
  const [profiles, setProfiles] = useState<ProfileManifest[]>([]);
  const [subprofiles, setSubprofiles] = useState<Subprofile[]>([]);
  const [library, setLibrary] = useState<Library>(EMPTY_LIBRARY);
  const [worktreesRoot, setWorktreesRoot] = useState("");
  const [contexts, setContexts] = useState<ServerInfo[]>([]);
  const [runtime, setRuntime] = useState<ContextRuntimeInfo[]>([]);
  const contextsRef = useRef<ServerInfo[]>([]);
  const runtimeRef = useRef<ContextRuntimeInfo[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(() =>
    root.preferences.get(prefKeys.selectedWorkspace),
  );
  const [recentWorkspaceIds, setRecentWorkspaceIds] = useState<string[]>(() =>
    parseRecentWorkspaces(root.preferences.get(prefKeys.recentWorkspaces)),
  );
  const selectedIdRef = useRef(selectedId);
  useEffect(() => {
    selectedIdRef.current = selectedId;
  }, [selectedId]);
  useEffect(() => {
    contextsRef.current = contexts;
  }, [contexts]);
  useEffect(() => {
    runtimeRef.current = runtime;
  }, [runtime]);
  const [startingId, setStartingId] = useState<string | null>(null);
  // Claves de suspensión ya reanudadas: evita bucles si el arranque falla.
  const resumedSuspensions = useRef<Set<string>>(new Set());
  const [notice, setNotice] = useState<string | null>(null);
  const [fatal, setFatal] = useState<string | null>(null);
  // Avisos sin ver por workspace: turnos o peticiones terminadas sin foco.
  const [unseen, setUnseen] = useState<Record<string, number>>({});

  const selected = useMemo(
    () => workspaces.find((workspace) => workspace.id === selectedId) ?? null,
    [workspaces, selectedId],
  );

  // Un workspace puede tener varios contextos arrancados (un perfil cada uno).
  // `running` conserva el servidor por defecto para el resto de la UI.
  const running = useMemo(() => {
    const map: Record<string, ServerInfo> = {};
    for (const context of contexts) {
      const workspace = workspaces.find((item) => item.id === context.workspaceId);
      const isDefault = Boolean(
        workspace?.contextHash && workspace.contextHash === context.contextHash,
      );
      if (isDefault || !map[context.workspaceId]) {
        map[context.workspaceId] = context;
      }
    }
    return map;
  }, [contexts, workspaces]);

  const runtimeFor = useCallback(
    (workspaceId: string, contextHash?: string | null) => {
      if (contextHash) {
        const exact = runtime.find(
          (item) =>
            item.contextHash === contextHash &&
            (item.workspaces.includes(workspaceId) || item.features.includes(workspaceId)),
        );
        if (exact) return exact;
      }
      return runtime.find(
        (item) => item.workspaces.includes(workspaceId) || item.features.includes(workspaceId),
      );
    },
    [runtime],
  );

  const groups = useMemo(() => groupWorkspacesByRepo(workspaces, repos), [workspaces, repos]);

  const rememberWorkspace = useCallback(
    (id: string) => {
      setRecentWorkspaceIds((prev) => {
        const next = [id, ...prev.filter((item) => item !== id)].slice(0, MAX_RECENT_WORKSPACES);
        root.preferences.set(prefKeys.recentWorkspaces, JSON.stringify(next));
        return next;
      });
    },
    [root],
  );

  const refresh = useCallback(async () => {
    try {
      const bootstrap = await root.bootstrap.bootstrap();
      setBoot(bootstrap);
      setWorkspaces(bootstrap.workspaces);
      setRepos(bootstrap.repos);
      setProfiles(bootstrap.profiles);
      setSubprofiles(bootstrap.subprofiles ?? []);
      setWorktreesRoot(bootstrap.worktreesRoot);
      setContexts(bootstrap.running);
      if (bootstrap.notices.length > 0) {
        setNotice(bootstrap.notices.join(" · "));
      }
      const current = selectedIdRef.current;
      const next =
        current && bootstrap.workspaces.some((workspace) => workspace.id === current)
          ? current
          : (bootstrap.workspaces[0]?.id ?? null);
      if (next) {
        root.preferences.set(prefKeys.selectedWorkspace, next);
        rememberWorkspace(next);
      }
      setSelectedId(next);
      const [libraryList, states] = await Promise.all([
        root.library.library(),
        root.contexts.runtime().catch(() => []),
      ]);
      setLibrary(libraryList);
      setRuntime(states);
    } catch (error) {
      setFatal(errorText(error));
    }
  }, [root, rememberWorkspace]);

  useEffect(() => {
    // Carga inicial y recarga al cambiar las dependencias de `refresh` (I/O
    // externa); el setState llega al resolver la promesa.
    // oxlint-disable-next-line react/set-state-in-effect -- carga asíncrona del bootstrap
    void refresh();
  }, [refresh]);

  useEffect(() => {
    let alive = true;
    let timer: number | null = null;

    const clearTimer = () => {
      if (timer !== null) {
        window.clearTimeout(timer);
        timer = null;
      }
    };

    const schedule = (active: boolean) => {
      clearTimer();
      if (!alive || document.visibilityState === "hidden") return;
      timer = window.setTimeout(tick, active ? WORKSPACES_POLL_ACTIVE_MS : WORKSPACES_POLL_IDLE_MS);
    };

    function tick() {
      timer = null;
      // Con la ventana oculta no hace falta sondear: al volver, visibilitychange
      // lanza un ciclo inmediato.
      if (!alive || document.visibilityState === "hidden") return;
      void Promise.all([root.workspaces.status(), root.contexts.runtime()])
        .then(([items, states]) => {
          if (!alive) return undefined;
          if (!sameServerInfos(contextsRef.current, items)) {
            contextsRef.current = items;
            setContexts(items);
          }
          if (!sameRuntimeInfos(runtimeRef.current, states)) {
            runtimeRef.current = states;
            setRuntime(states);
          }
          schedule(items.length > 0 || runtimeHasActivity(states));
          return undefined;
        })
        .catch(() => {
          if (alive) schedule(false);
        });
    }

    const onVisibilityChange = () => {
      if (document.visibilityState === "hidden") {
        clearTimer();
        return;
      }
      if (timer === null) tick();
    };

    schedule(true);
    document.addEventListener("visibilitychange", onVisibilityChange);
    return () => {
      alive = false;
      clearTimer();
      document.removeEventListener("visibilitychange", onVisibilityChange);
    };
  }, [root]);

  const select = useCallback(
    (id: string) => {
      setSelectedId(id);
      root.preferences.set(prefKeys.selectedWorkspace, id);
      rememberWorkspace(id);
      setNotice(null);
      // Mirar el workspace limpia su marca de actividad pendiente.
      setUnseen((prev) => {
        if (!prev[id]) return prev;
        const next = { ...prev };
        delete next[id];
        return next;
      });
    },
    [root, rememberWorkspace],
  );

  const markUnseen = useCallback((id: string) => {
    setUnseen((prev) => ({ ...prev, [id]: (prev[id] ?? 0) + 1 }));
  }, []);

  const start = useCallback(
    async (id: string) => {
      setStartingId(id);
      setNotice(null);
      try {
        const server = await root.workspaces.start(id);
        setContexts((prev) => [...prev.filter((context) => context.workspaceId !== id), server]);
      } catch (error) {
        setNotice(errorText(error));
      } finally {
        setStartingId(null);
      }
    },
    [root],
  );

  // Abrir un workspace suspendido lo reanuda una vez. Las claves incluyen la
  // marca de suspensión para no reintentar en bucle si el arranque falla.
  useEffect(() => {
    if (!selected) return;
    const info = runtimeFor(selected.id, selected.contextHash);
    if (!info) return;
    if (info.state !== "suspended") {
      resumedSuspensions.current.clear();
      return;
    }
    const key = `${info.contextHash}:${info.suspendedAt ?? "?"}`;
    if (resumedSuspensions.current.has(key)) return;
    resumedSuspensions.current.add(key);
    void start(selected.id);
  }, [selected, runtimeFor, start]);

  const stop = useCallback(
    async (id: string) => {
      setNotice(null);
      try {
        await root.workspaces.stop(id);
        setContexts((prev) => prev.filter((context) => context.workspaceId !== id));
      } catch (error) {
        setNotice(errorText(error));
      }
    },
    [root],
  );

  const remove = useCallback(
    async (id: string) => {
      const workspace = workspaces.find((item) => item.id === id);
      if (!workspace) return;
      try {
        const { deleted } = await root.provideDeleteWorkspace().execute(workspace);
        if (!deleted) return;
        setWorkspaces((prev) => prev.filter((item) => item.id !== id));
        setUnseen((prev) => {
          if (!prev[id]) return prev;
          const next = { ...prev };
          delete next[id];
          return next;
        });
        setContexts((prev) => prev.filter((context) => context.workspaceId !== id));
        setRecentWorkspaceIds((prev) => {
          if (!prev.includes(id)) return prev;
          const next = prev.filter((item) => item !== id);
          root.preferences.set(prefKeys.recentWorkspaces, JSON.stringify(next));
          return next;
        });
        if (selectedId === id) {
          const next = workspaces.find((item) => item.id !== id);
          setSelectedId(next?.id ?? null);
          if (next) {
            root.preferences.set(prefKeys.selectedWorkspace, next.id);
            rememberWorkspace(next.id);
          } else {
            root.preferences.remove(prefKeys.selectedWorkspace);
          }
        }
      } catch (error) {
        setNotice(errorText(error));
      }
    },
    [root, workspaces, selectedId, rememberWorkspace],
  );

  const repair = useCallback(
    async (id: string) => {
      const workspace = workspaces.find((item) => item.id === id);
      if (!workspace) return;
      setNotice(null);
      try {
        const result = await root.provideRepairWorkspace().execute(workspace);
        if (!result.repaired) return;
        // Re-bootstrap recalcula `missing` y el estado del workspace.
        await refresh();
        const warnings = result.outcome.warnings;
        setNotice(["Workspace reparado.", ...warnings].join(" · "));
      } catch (error) {
        setNotice(errorText(error));
      }
    },
    [root, workspaces, refresh],
  );

  const startProfile = useCallback(
    async (workspaceId: string, profileId: string) => {
      const server = await root.workspaces.startProfile(workspaceId, profileId);
      setContexts((prev) => [
        ...prev.filter((context) => context.contextHash !== server.contextHash),
        server,
      ]);
      return server;
    },
    [root],
  );

  const updated = useCallback((workspace: Workspace, warnings: string[]) => {
    setWorkspaces((prev) => prev.map((item) => (item.id === workspace.id ? workspace : item)));
    if (warnings.length > 0) setNotice(warnings.join(" · "));
  }, []);

  /** Recarga la biblioteca global sin rehacer bootstrap (p. ej. tras instalar una skill). */
  const refreshLibrary = useCallback(async () => {
    setLibrary(await root.library.library());
  }, [root]);

  /** Actualiza un solo worktree a la revisión actual del perfil del repo. */
  const updateProfile = useCallback(
    async (id: string) => {
      setNotice(null);
      try {
        const outcome = await root.workspaces.updateProfile(id);
        setWorkspaces((prev) =>
          prev.map((item) => (item.id === outcome.workspace.id ? outcome.workspace : item)),
        );
        const servers = await root.workspaces.status().catch(() => []);
        setContexts(servers);
        const warnings = outcome.warnings;
        setNotice(["Perfil del worktree actualizado.", ...warnings].join(" · "));
      } catch (error) {
        setNotice(errorText(error));
      }
    },
    [root],
  );

  /** Añade o actualiza un perfil recién guardado y mantiene el orden del listado. */
  const profileCreated = useCallback((profile: ProfileManifest) => {
    setProfiles((prev) => {
      const next = [profile, ...prev.filter((item) => item.id !== profile.id)];
      next.sort((a, b) => a.name.toLowerCase().localeCompare(b.name.toLowerCase()));
      return next;
    });
  }, []);

  const created = useCallback(
    (workspace: Workspace, warnings: string[], startNow: boolean) => {
      setWorkspaces((prev) => [...prev, workspace]);
      select(workspace.id);
      if (warnings.length > 0) setNotice(warnings.join(" · "));
      if (startNow) void start(workspace.id);
    },
    [select, start],
  );

  return {
    boot,
    workspaces,
    repos,
    profiles,
    subprofiles,
    library,
    worktreesRoot,
    running,
    contexts,
    runtime,
    runtimeFor,
    selectedId,
    selected,
    recentWorkspaceIds,
    groups,
    startingId,
    notice,
    unseen,
    fatal,
    select,
    markUnseen,
    start,
    startProfile,
    stop,
    remove,
    repair,
    updated,
    updateProfile,
    profileCreated,
    created,
    refreshLibrary,
    setNotice,
    setRepos,
    setProfiles,
    setSubprofiles,
    setWorktreesRoot,
  };
}
