/**
 * Ejecución de una carrera multi-run sobre el servidor de un workspace: crea
 * los worktrees y las sesiones, envía el mismo encargo, sigue el estado por el
 * stream SSE existente y limpia las perdedoras. El catálogo se comparte con el
 * chat (`useChatCatalog`) y las operaciones de lanzamiento, reconciliación,
 * limpieza y fusión viven en helpers separados.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { GitGateway } from "../../domain/repositories/GitGateway";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { Preferences } from "../../domain/repositories/Preferences";
import { folderName } from "../../domain/shared";
import type { ModelOption } from "../../domain/chat/selection";
import { summarizeChanges } from "../../domain/workspace/changes";
import {
  createRace,
  parseRace,
  projectIdFor,
  raceIsLive,
  recoverRace,
  runSummaryFromMessages,
  serializeRace,
  setRunDetails,
  type Race,
  type RaceModelChoice,
  type RaceRun,
} from "../../domain/race/races";
import type { Workspace } from "../../types";
import { useChatCatalog } from "./useChatCatalog";
import { launchRaceRun } from "./race/launchRaceRun";
import { useRaceCleanup } from "./race/useRaceCleanup";
import { useRaceReconciliation } from "./race/useRaceReconciliation";
import { useRaceStream } from "./race/useRaceStream";

/** Identificador del arranque de la app: distingue navegar de reabrir. */
const APP_BOOT_ID =
  typeof crypto !== "undefined" && "randomUUID" in crypto
    ? crypto.randomUUID()
    : `boot-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;

function newRaceId(): string {
  return `race-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

type UseRaceInput = {
  client: ChatServer;
  git: GitGateway;
  workspace: Workspace;
  worktreesRoot: string;
  repoPath: string | null;
  /** Sesión activa del chat, para resolver el proyecto si `project.list` no basta. */
  sessionId: string | null;
  preferences: Preferences;
};

export type StartRaceInput = {
  prompt: string;
  modelKeys: string[];
  agent: string | null;
  useWorktrees: boolean;
};

function modelChoice(model: ModelOption): RaceModelChoice {
  return {
    key: model.key,
    providerID: model.providerID,
    id: model.id,
    name: model.name,
  };
}

function toChanges(
  files: Array<{
    file: string;
    additions: number;
    deletions: number;
    status: "added" | "deleted" | "modified";
  }>,
) {
  const summary = summarizeChanges(files);
  return { files: summary.files, additions: summary.additions, deletions: summary.deletions };
}

export function useRace({
  client,
  git,
  workspace,
  worktreesRoot,
  repoPath,
  sessionId,
  preferences,
}: UseRaceInput) {
  const storageKey = prefKeys.race(workspace.id);
  const [race, setRace] = useState<Race | null>(() => {
    const stored = parseRace(preferences.get(storageKey));
    return stored ? recoverRace(stored, APP_BOOT_ID, Date.now()) : null;
  });
  const [catalogError, setCatalogError] = useState<string | null>(null);
  const [launchError, setLaunchError] = useState<string | null>(null);
  const [merging, setMerging] = useState(false);
  const [mergeError, setMergeError] = useState<string | null>(null);
  const [projectInfo, setProjectInfo] = useState<{
    isGit: boolean;
    baseBranch: string | null;
    projectID: string | null;
  } | null>(null);
  const raceRef = useRef<Race | null>(race);

  const commit = useCallback((next: Race | null) => {
    raceRef.current = next;
    setRace(next);
  }, []);

  const update = useCallback((change: (current: Race) => Race) => {
    const current = raceRef.current;
    if (!current) return;
    const next = change(current);
    if (next === current) return;
    raceRef.current = next;
    setRace(next);
  }, []);

  useEffect(() => {
    if (race) preferences.set(storageKey, serializeRace(race));
    else preferences.remove(storageKey);
  }, [race, storageKey, preferences]);

  // Catálogo de modelos/agentes compartido con el chat.
  const chatCatalog = useChatCatalog({
    client,
    workspace,
    modelStorageKey: prefKeys.model(workspace.id),
    agentStorageKey: prefKeys.agent(workspace.id),
    loadChatExtras: false,
    resilient: true,
    onError: setCatalogError,
    onResolved: () => setCatalogError(null),
  });

  // Datos del proyecto y estado git del workspace.
  useEffect(() => {
    let alive = true;
    (async () => {
      const [vcsResponse, projectResponse] = await Promise.allSettled([
        client.vcs.get({ location: { directory: workspace.projectPath } }),
        client.project.list(),
      ]);
      if (!alive) return;
      const isGit =
        vcsResponse.status === "fulfilled" &&
        typeof vcsResponse.value.data.branch.current === "string";
      const baseBranch =
        vcsResponse.status === "fulfilled"
          ? (vcsResponse.value.data.branch.current ?? workspace.branch ?? null)
          : (workspace.branch ?? null);
      const projects = projectResponse.status === "fulfilled" ? projectResponse.value.data : [];
      let projectID = projectIdFor(projects, {
        projectPath: workspace.projectPath,
        repoPath,
      });
      if (!projectID && sessionId) {
        projectID =
          (await client.session.get({ sessionID: sessionId }).catch(() => null))?.projectID ?? null;
      }
      if (!alive) return;
      setProjectInfo({ isGit, baseBranch, projectID });
    })();
    return () => {
      alive = false;
    };
  }, [client, workspace.projectPath, workspace.branch, repoPath, sessionId]);

  const catalog = useMemo(
    () =>
      projectInfo && !chatCatalog.catalogLoading
        ? {
            models: chatCatalog.models,
            agents: chatCatalog.agents,
            isGit: projectInfo.isGit,
            baseBranch: projectInfo.baseBranch,
            projectID: projectInfo.projectID,
          }
        : null,
    [chatCatalog.agents, chatCatalog.catalogLoading, chatCatalog.models, projectInfo],
  );

  const loadRunDetails = useCallback(
    async (run: RaceRun) => {
      if (!run.sessionId) return;
      const id = run.sessionId;
      const [info, diff, messages] = await Promise.allSettled([
        client.session.get({ sessionID: id }),
        client.session.diff({ sessionID: id }),
        client.message.list({ sessionID: id, limit: 10, order: "desc" }),
      ]);
      const session = info.status === "fulfilled" ? info.value : null;
      const changes =
        diff.status === "fulfilled"
          ? toChanges(
              diff.value.data.map((file) => ({
                file: file.file,
                additions: file.additions,
                deletions: file.deletions,
                status: file.status,
              })),
            )
          : undefined;
      const summary =
        messages.status === "fulfilled" ? runSummaryFromMessages(messages.value.data) : undefined;
      update((current) =>
        setRunDetails(current, run.id, {
          cost: session?.cost,
          tokens: session?.tokens,
          changes,
          summary,
        }),
      );
    },
    [client, update],
  );

  const hasRace = race !== null;

  useRaceStream({
    client,
    hasRace,
    raceRef,
    update,
    loadRunDetails,
    setCatalogError,
  });

  useRaceReconciliation({
    client,
    hasRace,
    catalogReady: catalog !== null,
    raceRef,
    update,
    loadRunDetails,
  });

  const launchRun = useCallback(
    (
      created: Race,
      run: RaceRun,
      index: number,
      baseBranch: string | null,
      projectID: string | null,
      parent: string | null,
      agent: string | null,
    ) =>
      launchRaceRun(
        { client, baseDirectory: workspace.projectPath, raceRef, update },
        created,
        run,
        index,
        baseBranch,
        projectID,
        parent,
        agent,
      ),
    [client, raceRef, update, workspace.projectPath],
  );

  const startRace = useCallback(
    (input: StartRaceInput): string | null => {
      if (!catalog) return "El catálogo de modelos todavía no está listo.";
      if (input.modelKeys.length < 2) return "Elige al menos 2 modelos.";
      if (input.modelKeys.length > 5) return "Como mucho 5 modelos por arena.";
      const models = input.modelKeys
        .map((key) => catalog.models.find((model) => model.key === key))
        .filter((model): model is ModelOption => Boolean(model));
      if (models.length !== input.modelKeys.length) return "Algún modelo ya no está disponible.";
      const useWorktrees = input.useWorktrees && catalog.isGit && catalog.projectID !== null;
      const parent =
        useWorktrees && worktreesRoot.trim()
          ? `${worktreesRoot.replace(/\/$/, "")}/${folderName(repoPath ?? workspace.projectPath)}`
          : null;
      const result = createRace({
        id: newRaceId(),
        workspaceId: workspace.id,
        prompt: input.prompt,
        agent: input.agent,
        useWorktrees: useWorktrees && parent !== null,
        bootId: APP_BOOT_ID,
        models: models.map(modelChoice),
        baseDirectory: workspace.projectPath,
        baseBranch: catalog.baseBranch ?? workspace.branch ?? null,
      });
      if ("error" in result) return result.error;
      const created = result.race;
      commit(created);
      setLaunchError(null);
      void Promise.all(
        created.runs.map((run, index) =>
          launchRun(
            created,
            run,
            index,
            catalog.baseBranch,
            catalog.projectID,
            parent,
            input.agent,
          ),
        ),
      );
      return null;
    },
    [
      catalog,
      commit,
      launchRun,
      worktreesRoot,
      repoPath,
      workspace.id,
      workspace.projectPath,
      workspace.branch,
    ],
  );

  const { keepWinner, retryMerge, discard, clearRace } = useRaceCleanup({
    client,
    git,
    workspace,
    projectID: catalog?.projectID ?? null,
    raceRef,
    update,
    commit,
    setMerging,
    setMergeError,
    setLaunchError,
  });

  return {
    race,
    models: catalog?.models ?? [],
    agents: catalog?.agents ?? [],
    isGit: catalog?.isGit ?? false,
    baseBranch: catalog?.baseBranch ?? null,
    projectID: catalog?.projectID ?? null,
    catalogError,
    launchError,
    merging,
    mergeError,
    hasLiveRace: race ? raceIsLive(race) : false,
    startRace,
    keepWinner,
    retryMerge,
    discard,
    clearRace,
    refreshDetails: loadRunDetails,
  };
}
