/**
 * Datos del Inspector: proyecto/VCS, sesión, límites del proveedor, modelos,
 * MCPs, recursos del sistema y consumo del workspace, con su sondeo.
 *
 * La carga tolera fallos parciales con `Promise.allSettled`: si una fuente cae,
 * el resto se sigue pintando con lo último que hubiera. La vista conserva los
 * derivados de presentación y el render; aquí solo se orquestan los puertos.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { prefKeys } from "../../domain/repositories/Preferences";
import { errorText } from "../../domain/shared";
import type { CatalogModel } from "../../domain/chat/selection";
import type { McpServerStatus } from "../../domain/chat/mcp";
import type { SessionContextRaw, SessionContextUsage } from "../../domain/chat/context";
import {
  parseBudgetUsd,
  toSessionUsage,
  usageStatsInput,
  type SessionUsage,
  type UsageLimits,
  type UsageRange,
  type WorkspaceStats,
} from "../../domain/chat/usage";
import type { ResourceUsage, ServerInfo, Workspace } from "../../types";

export type InspectorSessionIdentity = {
  /** Agente con el que corre la sesión; `null` si no se pudo leer. */
  agent: string | null;
  /** Perfil con el que se creó la sesión, si quedó anotado. */
  profileId: string | null;
};

export type InspectorProjectSummary = {
  branch: string | null;
  files: number;
  additions: number;
  deletions: number;
};

export type UseInspectorDataInput = {
  client: ChatServer;
  root: CompositionRoot;
  workspace: Workspace;
  server: ServerInfo;
  sessionId: string | null;
  /** Rango de consumo elegido en la vista; forma parte de la consulta. */
  usageRange: UsageRange;
  /** El sondeo solo corre mientras una pestaña del inspector está visible. */
  active: boolean;
  /** Pide el desglose de contexto en cada ciclo de sondeo (pestaña Contexto). */
  contextActive?: boolean;
};

function safe<T>(call: () => Promise<T>): Promise<T> {
  try {
    return call();
  } catch (error) {
    return Promise.reject(error);
  }
}

/** Cadencia de sondeo con la ventana en primer plano y actividad reciente. */
export const INSPECTOR_POLL_FAST_MS = 5_000;
/** Cadencia cuando el inspector lleva más de `INSPECTOR_POLL_FAST_WINDOW_MS` abierto. */
export const INSPECTOR_POLL_SLOW_MS = 15_000;
/** Ventana tras el último evento o refresco manual en la que se mantiene el sondeo rápido. */
export const INSPECTOR_POLL_FAST_WINDOW_MS = 2 * 60_000;
/** Cadencia de las lecturas caras (límites del proveedor y recursos del sistema). */
export const INSPECTOR_SLOW_POLL_MS = 30_000;

/**
 * El sondeo solo corre con la pestaña visible y la ventana enfocada. `hasFocus`
 * cubre el caso de una app tapada por otra con la pestaña aún "visible".
 */
function canPoll(): boolean {
  return document.visibilityState !== "hidden" && document.hasFocus();
}

export function useInspectorData({
  client,
  root,
  workspace,
  server,
  sessionId,
  usageRange,
  active,
  contextActive = false,
}: UseInspectorDataInput) {
  const [project, setProject] = useState<InspectorProjectSummary | null>(null);
  const [session, setSession] = useState<SessionUsage | null>(null);
  const [identity, setIdentity] = useState<InspectorSessionIdentity | null>(null);
  const [usage, setUsage] = useState<UsageLimits | null>(null);
  const [models, setModels] = useState<CatalogModel[]>([]);
  const [statuses, setStatuses] = useState<Record<string, McpServerStatus>>({});
  const [resources, setResources] = useState<ResourceUsage | null>(null);
  const [stats, setStats] = useState<WorkspaceStats | null>(null);
  const [statsError, setStatsError] = useState<string | null>(null);
  const [contextUsage, setContextUsage] = useState<SessionContextUsage | null>(null);
  const [contextError, setContextError] = useState<string | null>(null);
  const [contextRaw, setContextRaw] = useState<SessionContextRaw | null>(null);
  const [contextRawLoading, setContextRawLoading] = useState(false);
  const [contextRawError, setContextRawError] = useState<string | null>(null);
  // El presupuesto vive en preferencias: se deriva del workspace activo en vez
  // de copiarlo a estado y sincronizarlo con un efecto.
  const monthlyBudget = useMemo(
    () => parseBudgetUsd(root.preferences.get(prefKeys.budget(workspace.id))),
    [root, workspace.id],
  );
  /** Inicio de la ventana de sondeo rápido; el efecto lo fija y lo reinician eventos y refresco manual. */
  const pollStartedAt = useRef(0);
  /** Última lectura de límites del proveedor y recursos del sistema. */
  const lastSlowRefreshAt = useRef(0);
  /** Rearma el temporizador desde fuera del efecto de sondeo (eventos MCP, refresco manual). */
  const restartPolling = useRef<() => void>(() => {});

  const location = useMemo(() => ({ directory: workspace.projectPath }), [workspace.projectPath]);
  const timeZone = useMemo(() => {
    try {
      return new Intl.DateTimeFormat().resolvedOptions().timeZone;
    } catch {
      return undefined;
    }
  }, []);

  useEffect(() => {
    // Al cambiar de workspace no deben verse las estadísticas del anterior.
    // El reset es síncrono a propósito; el estado nuevo llega del sondeo. Las
    // dependencias no se leen en el cuerpo: definen cuándo hay que reiniciar.
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de workspace
    setStats(null);
    setStatsError(null);
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- deps de reset, no de lectura
  }, [root, workspace.id]);

  useEffect(() => {
    // Al cambiar de sesión no deben verse el contexto ni el prompt crudo de la
    // anterior; el refresco los vuelve a pedir si la pestaña está activa.
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de sesión
    setContextUsage(null);
    setContextError(null);
    setContextRaw(null);
    setContextRawError(null);
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- deps de reset, no de lectura
  }, [sessionId]);

  useEffect(() => {
    let alive = true;
    safe(() => client.model.list({ location, types: ["chat"] }))
      .then((result) => {
        if (alive) setModels(result.data);
        return undefined;
      })
      .catch(() => undefined);
    return () => {
      alive = false;
    };
  }, [client, location]);

  const loadSnapshot = useCallback(
    async (includeSlow = true) => {
      const slow = includeSlow || Date.now() - lastSlowRefreshAt.current >= INSPECTOR_SLOW_POLL_MS;
      if (slow) lastSlowRefreshAt.current = Date.now();
      const limitsPromise: Promise<{ data: UsageLimits | null } | null> = slow
        ? safe(() => client.usage.limits())
        : Promise.resolve(null);
      const resourcesPromise: Promise<{ value: ResourceUsage } | null> = slow
        ? root.resources.usage(server.pid).then((value) => ({ value }))
        : Promise.resolve(null);
      const [vcs, vcsInfo, limits, mcpList, resourcesNow] = await Promise.allSettled([
        safe(() => client.vcs.status({ location })),
        safe(() => client.vcs.get({ location })),
        limitsPromise,
        safe(() => client.mcp.list({ location })),
        resourcesPromise,
      ]);

      if (vcs.status === "fulfilled") {
        const files = vcs.value.data;
        setProject((prev) => ({
          branch:
            vcsInfo.status === "fulfilled"
              ? (vcsInfo.value.data.branch.current ?? null)
              : (prev?.branch ?? null),
          files: files.length,
          additions: files.reduce((total, file) => total + file.additions, 0),
          deletions: files.reduce((total, file) => total + file.deletions, 0),
        }));
      } else if (vcsInfo.status === "fulfilled") {
        setProject((prev) => ({
          branch: vcsInfo.value.data.branch.current ?? null,
          files: prev?.files ?? 0,
          additions: prev?.additions ?? 0,
          deletions: prev?.deletions ?? 0,
        }));
      }

      if (slow && limits.status === "fulfilled") {
        setUsage(limits.value?.data ?? null);
      }

      if (mcpList.status === "fulfilled") {
        setStatuses(Object.fromEntries(mcpList.value.data.map((item) => [item.name, item])));
      }

      if (slow) {
        setResources(
          resourcesNow.status === "fulfilled" ? (resourcesNow.value?.value ?? null) : null,
        );
      }
    },
    [client, location, server.pid, root],
  );

  /**
   * Refresco manual de la vista: relee la instantánea y vuelve a la cadencia
   * rápida, porque la interacción indica que el usuario está mirando.
   */
  const refresh = useCallback(async () => {
    restartPolling.current();
    await loadSnapshot();
  }, [loadSnapshot]);

  const refreshMcp = useCallback(async () => {
    try {
      const result = await client.mcp.list({ location });
      setStatuses(Object.fromEntries(result.data.map((item) => [item.name, item])));
    } catch {
      // El servidor puede estar parando; el siguiente ciclo reintenta.
    }
  }, [client, location]);

  // `mcp.status.changed` avisa cuando un servidor se conecta, falla o cierra:
  // se relee el estado sin esperar al sondeo y se rearma el backoff.
  useEffect(() => {
    const abort = new AbortController();
    (async () => {
      try {
        for await (const event of client.event.subscribe({ signal: abort.signal })) {
          if (event.type !== "mcp.status.changed") continue;
          await refreshMcp();
          restartPolling.current();
        }
      } catch {
        // El cierre de la suscripción no es un error de la vista.
      }
    })();
    return () => abort.abort();
    // La suscripción se reabre al cambiar el cliente o el lector de MCPs; es
    // el efecto correcto para un stream externo. El analizador no ve las
    // dependencias detrás de la IIFE async.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- falso positivo con IIFE async
  }, [client, refreshMcp]);

  const refreshSession = useCallback(async () => {
    if (!sessionId) {
      setSession(null);
      setIdentity(null);
      return;
    }
    try {
      const [messages, info] = await Promise.all([
        client.message.list({
          sessionID: sessionId,
          limit: 10,
          order: "desc",
        }),
        client.session.get({ sessionID: sessionId }).catch(() => null),
      ]);
      setSession(toSessionUsage(messages.data, info));
      let metadata: Record<string, unknown> | null = null;
      if (typeof info?.metadata === "string") {
        try {
          metadata = JSON.parse(info.metadata) as Record<string, unknown>;
        } catch {
          metadata = null;
        }
      } else {
        metadata = info?.metadata ?? null;
      }
      const profile = metadata?.["opentemplates.profile"] as { id?: unknown } | undefined;
      setIdentity({
        agent: info?.agent ?? null,
        profileId: typeof profile?.id === "string" ? profile.id : null,
      });
    } catch {
      setSession(null);
      setIdentity(null);
    }
  }, [client, sessionId]);

  const refreshStats = useCallback(async () => {
    try {
      const result = await client.session.stats(usageStatsInput(usageRange, Date.now(), timeZone));
      setStats(result.data);
      setStatsError(null);
    } catch (err) {
      setStats(null);
      setStatsError(errorText(err));
    }
  }, [client, timeZone, usageRange]);

  const refreshContext = useCallback(async () => {
    if (!sessionId) {
      setContextUsage(null);
      setContextError(null);
      return;
    }
    try {
      const result = await client.session.contextUsage({
        sessionID: sessionId,
        topItems: 8,
        includeText: false,
      });
      setContextUsage(result);
      setContextError(null);
    } catch (err) {
      // El adaptador ya degrada servidores sin el método a `null`; si algo más
      // falla, la pestaña muestra el aviso sin romper el resto del inspector.
      setContextUsage(null);
      setContextError(errorText(err));
    }
  }, [client, sessionId]);

  /** Carga el prompt crudo bajo demanda (opt-in del usuario); no se sondea. */
  const loadContextRaw = useCallback(async () => {
    if (!sessionId) {
      setContextRaw(null);
      return;
    }
    setContextRawLoading(true);
    setContextRawError(null);
    try {
      const raw = await client.session.contextRaw({ sessionID: sessionId, includePrompt: true });
      setContextRaw(raw);
    } catch (err) {
      setContextRaw(null);
      setContextRawError(errorText(err));
    } finally {
      setContextRawLoading(false);
    }
  }, [client, sessionId]);

  // Sondeo adaptativo: primer ciclo inmediato y luego 5 s durante la ventana
  // reciente, 15 s cuando el inspector lleva un rato abierto. Solo corre con la
  // ventana enfocada y la pestaña visible; al recuperar el foco se refresca una
  // vez y se rearma el temporizador.
  useEffect(() => {
    if (!active) return;
    let alive = true;
    let timer: number | null = null;

    const stopTimer = () => {
      if (timer !== null) {
        window.clearTimeout(timer);
        timer = null;
      }
    };

    const schedule = () => {
      stopTimer();
      if (!alive || !canPoll()) return;
      const fast = Date.now() - pollStartedAt.current < INSPECTOR_POLL_FAST_WINDOW_MS;
      timer = window.setTimeout(poll, fast ? INSPECTOR_POLL_FAST_MS : INSPECTOR_POLL_SLOW_MS);
    };

    const poll = () => {
      if (!alive) return;
      timer = null;
      // Sin foco no hay peticiones periódicas: los listeners reanudan al volver.
      if (!canPoll()) return;
      void loadSnapshot(false);
      void refreshSession();
      void refreshStats();
      if (contextActive) void refreshContext();
      schedule();
    };

    // Vuelta a primer plano: un refresco inmediato y el intervalo desde ahora.
    const resume = () => {
      if (!alive || timer !== null || !canPoll()) return;
      void loadSnapshot(false);
      void refreshSession();
      void refreshStats();
      if (contextActive) void refreshContext();
      schedule();
    };

    const onFocusChanged = () => {
      if (!alive) return;
      if (canPoll()) resume();
      else stopTimer();
    };

    // El primer ciclo no espera al intervalo ni al foco.
    pollStartedAt.current = Date.now();
    // Sondeo externo: los setState llegan al resolver las lecturas; el
    // analizador no distingue ese límite y marca la llamada como síncrona.
    // oxlint-disable-next-line react/set-state-in-effect -- primer ciclo de sondeo
    void loadSnapshot();
    // oxlint-disable-next-line react/set-state-in-effect -- sin sesión limpia estado de forma síncrona
    void refreshSession();
    void refreshStats();
    if (contextActive) void refreshContext();
    if (canPoll()) schedule();

    restartPolling.current = () => {
      pollStartedAt.current = Date.now();
      if (canPoll()) schedule();
      else stopTimer();
    };

    document.addEventListener("visibilitychange", onFocusChanged);
    window.addEventListener("focus", onFocusChanged);
    window.addEventListener("blur", onFocusChanged);

    return () => {
      alive = false;
      stopTimer();
      restartPolling.current = () => {};
      document.removeEventListener("visibilitychange", onFocusChanged);
      window.removeEventListener("focus", onFocusChanged);
      window.removeEventListener("blur", onFocusChanged);
    };
  }, [active, loadSnapshot, refreshSession, refreshStats, contextActive, refreshContext]);

  return {
    project,
    session,
    identity,
    usage,
    models,
    statuses,
    resources,
    stats,
    statsError,
    contextUsage,
    contextError,
    contextRaw,
    contextRawLoading,
    contextRawError,
    monthlyBudget,
    location,
    timeZone,
    refresh,
    refreshMcp,
    refreshSession,
    refreshStats,
    refreshContext,
    loadContextRaw,
  };
}
