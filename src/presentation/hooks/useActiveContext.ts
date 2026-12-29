/**
 * Contexto activo de un workspace: servidores disponibles, perfil/servidor
 * activo, workspace derivado para el chat, estado suspendido/reanudando y
 * notificación de contexto/perfil a la barra lateral.
 */
import { useEffect, useMemo } from "react";
import { sessionProfile } from "../../domain/chat/sessions";
import type { ContextRuntimeInfo, ProfileManifest, ServerInfo, Workspace } from "../../types";
import { useContextLease } from "./useContextLease";

type Input = {
  workspace: Workspace;
  defaultServer?: ServerInfo;
  contexts: ServerInfo[];
  profiles: ProfileManifest[];
  runtime?: ContextRuntimeInfo;
  starting: boolean;
  onContextChange?: (
    workspaceId: string,
    contextHash: string | undefined,
    profileId: string | null,
  ) => void;
};

export function useActiveContext({
  workspace,
  defaultServer,
  contexts,
  profiles,
  runtime,
  starting,
  onContextChange,
}: Input) {
  const defaultProfileId = workspace.profileId ?? profiles[0]?.id ?? null;
  const servers = useMemo(() => {
    const byHash = new Map<string, ServerInfo>();
    for (const item of [defaultServer, ...contexts]) {
      if (item) byHash.set(item.contextHash ?? `${item.workspaceId}:${item.port}`, item);
    }
    return [...byHash.values()];
  }, [defaultServer, contexts]);
  const activeProfileId = defaultProfileId;
  const activeServer = useMemo(
    () =>
      servers.find((item) => item.contextHash === workspace.contextHash) ??
      defaultServer ??
      servers[0],
    [servers, workspace.contextHash, defaultServer],
  );
  const server = activeServer;
  const activeContextHash = server?.contextHash;

  useEffect(() => {
    // La barra lateral lista las sesiones de este mismo contexto y etiqueta las
    // altas con el perfil del repo.
    onContextChange?.(workspace.id, activeContextHash, activeProfileId);
  }, [onContextChange, workspace.id, activeContextHash, activeProfileId]);

  const serverModel = server?.model;
  const serverModels = server?.models;
  const activeProfile = useMemo(
    () => profiles.find((item) => item.id === activeProfileId) ?? null,
    [profiles, activeProfileId],
  );
  const activeSessionProfile = useMemo(
    () => (activeProfile ? sessionProfile(activeProfile) : null),
    [activeProfile],
  );
  const chatWorkspace = useMemo(
    () => ({
      ...workspace,
      model: serverModel ?? workspace.model,
      models: serverModels?.length ? serverModels : workspace.models,
    }),
    [workspace, serverModel, serverModels],
  );

  useContextLease(
    activeContextHash,
    `view:${workspace.id}`,
    "view",
    Boolean(activeContextHash) && Boolean(server),
  );

  const suspended = !server && runtime?.state === "suspended";
  const resuming = !server && (starting || runtime?.state === "starting");

  return {
    server,
    activeContextHash,
    activeProfile,
    activeSessionProfile,
    chatWorkspace,
    suspended,
    resuming,
  };
}
