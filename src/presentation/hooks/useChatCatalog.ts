/**
 * Catálogo de modelos/agentes del workspace para chat y carreras, con
 * reintentos mientras el servidor calienta, más comandos y skills del chat.
 * La selección y el filtrado viven en `domain/chat/selection`.
 */
import { useEffect, useRef, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { Workspace } from "../../types";
import { errorTextOr } from "../../domain/shared";
import {
  selectWorkspaceModels,
  toAgentOptions,
  toModelOptions,
  type AgentOption,
  type ModelOption,
} from "../../domain/chat/selection";
import type { ChatCommand, ChatSkill } from "../../domain/chat/commands";

/** El catálogo puede tardar en calentar; reintentos antes de darlo por vacío. */
const CATALOG_RETRIES = 8;
const CATALOG_RETRY_MS = 1500;

type ServerDefault = { providerID: string; id: string } | null;

export type ChatCatalogResolved = {
  models: ModelOption[];
  agents: AgentOption[];
  serverDefault: ServerDefault;
};

type Input = {
  client: ChatServer;
  workspace: Workspace;
  /** Claves de preferencia que identifican el ámbito; un cambio recarga el catálogo. */
  modelStorageKey: string;
  agentStorageKey: string;
  /** Carga comandos/skills del composer (el chat sí; la carrera no los usa). */
  loadChatExtras?: boolean;
  /** En carreras un fallo de agentes no invalida los modelos cargados. */
  resilient?: boolean;
  onResolved?: (catalog: ChatCatalogResolved) => void;
  onError?: (message: string) => void;
};

async function loadModelOptions(
  client: ChatServer,
  directory: string,
  isAlive: () => boolean,
): Promise<ModelOption[] | null> {
  for (let attempt = 0; ; attempt++) {
    const response = await client.model.list({ location: { directory } });
    const options = toModelOptions(response.data);
    if (options.length > 0 || attempt >= CATALOG_RETRIES) return options;
    await new Promise((resolve) => setTimeout(resolve, CATALOG_RETRY_MS));
    if (!isAlive()) return null;
  }
}

export function useChatCatalog({
  client,
  workspace,
  modelStorageKey,
  agentStorageKey,
  loadChatExtras = true,
  resilient = false,
  onResolved,
  onError,
}: Input) {
  const [models, setModels] = useState<ModelOption[]>([]);
  const [agents, setAgents] = useState<AgentOption[]>([]);
  const [commands, setCommands] = useState<ChatCommand[]>([]);
  const [skillCatalog, setSkillCatalog] = useState<ChatSkill[]>([]);
  const [catalogLoading, setCatalogLoading] = useState(true);
  const callbacks = useRef({ onResolved, onError });
  useEffect(() => {
    callbacks.current = { onResolved, onError };
  });

  // El ámbito (`modelStorageKey`/`agentStorageKey`) recarga el catálogo aunque
  // no se lea dentro: `onResolved` resuelve la selección guardada del ámbito.
  // oxlint-disable-next-line react/exhaustive-effect-dependencies -- recarga deliberada al cambiar de ámbito
  useEffect(() => {
    let alive = true;
    const isAlive = () => alive;
    const directory = workspace.projectPath;

    const load = async () => {
      if (resilient) {
        const [modelResult, agentResult] = await Promise.allSettled([
          loadModelOptions(client, directory, isAlive),
          client.agent.list({ location: { directory } }),
        ]);
        if (!alive) return;
        const nextModels =
          modelResult.status === "fulfilled" && modelResult.value
            ? selectWorkspaceModels(modelResult.value, workspace.models)
            : [];
        const nextAgents =
          agentResult.status === "fulfilled" ? toAgentOptions(agentResult.value.data) : [];
        setModels(nextModels);
        setAgents(nextAgents);
        setCatalogLoading(false);
        if (modelResult.status === "rejected") {
          callbacks.current.onError?.(errorTextOr(modelResult.reason));
        } else {
          callbacks.current.onResolved?.({
            models: nextModels,
            agents: nextAgents,
            serverDefault: null,
          });
        }
        return;
      }

      try {
        const [catalog, agentResponse, defaultResponse] = await Promise.all([
          loadModelOptions(client, directory, isAlive),
          client.agent.list({ location: { directory } }),
          client.model.default({ location: { directory } }).catch(() => null),
        ]);
        if (!alive || !catalog) return;
        const nextModels = selectWorkspaceModels(catalog, workspace.models);
        const nextAgents = toAgentOptions(agentResponse.data);
        setModels(nextModels);
        setAgents(nextAgents);
        setCatalogLoading(false);
        callbacks.current.onResolved?.({
          models: nextModels,
          agents: nextAgents,
          serverDefault: defaultResponse?.data ?? null,
        });
      } catch (err) {
        if (alive) {
          setCatalogLoading(false);
          callbacks.current.onError?.(errorTextOr(err));
        }
      }
    };
    void load();
    return () => {
      alive = false;
    };
  }, [
    client,
    workspace.projectPath,
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- recarga para resolver la selección del workspace
    workspace.model,
    workspace.models,
    modelStorageKey,
    agentStorageKey,
    resilient,
  ]);

  useEffect(() => {
    if (!loadChatExtras) return;
    let alive = true;
    (async () => {
      const location = { directory: workspace.projectPath };
      const [commandResponse, skillResponse] = await Promise.allSettled([
        client.command.list({ location }),
        client.skill.list({ location }),
      ]);
      if (!alive) return;
      setCommands(commandResponse.status === "fulfilled" ? commandResponse.value.data : []);
      setSkillCatalog(skillResponse.status === "fulfilled" ? skillResponse.value.data : []);
    })();
    return () => {
      alive = false;
    };
  }, [client, workspace.projectPath, loadChatExtras]);

  return { models, agents, commands, skillCatalog, catalogLoading };
}
