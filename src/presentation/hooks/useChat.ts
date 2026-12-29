/**
 * Chat de un workspace como composición: catálogo compartido
 * (`useChatCatalog`), stream/SSE (`useChatStream`), sesiones
 * (`useChatSessions`), solicitudes (`useChatRequests`), inbox (`useChatInbox`),
 * revert (`useChatRevert`), objetivo (`useChatGoal`), transferencia
 * (`useChatTransfer`) y compositor (`useChatComposer`). Aquí solo se encadenan.
 */
import { useCallback, useMemo } from "react";
import { useAppContext } from "../context/AppContext";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { ModelPolicy, Workspace } from "../../types";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { latestTodoList } from "../../domain/chat/todos";
import type { SessionProfile } from "../../domain/chat/sessions";
import { resolveAgentPolicyModel } from "../../domain/models/policy";
import { useChatCatalog } from "./useChatCatalog";
import { useChatSelection } from "./useChatSelection";
import { useChatStream, useChatStreamState } from "./useChatStream";
import { useChatComposer } from "./useChatComposer";
import { useChatHandoff } from "./useChatHandoff";
import { useChatDelegations } from "./useChatDelegations";
import { useChatGoal } from "./useChatGoal";
import { useChatInbox } from "./useChatInbox";
import { useChatRequests } from "./useChatRequests";
import { useChatRevert } from "./useChatRevert";
import { useChatSessions } from "./useChatSessions";
import { useChatTransfer } from "./useChatTransfer";
import { useContextLease } from "./useContextLease";

type UseChatInput = {
  client: ChatServer;
  workspace: Workspace;
  /** Ámbito de sesiones (huella del contexto/perfil); separa historiales. */
  scope?: string;
  /** Perfil activo que se guarda en la metadata de las sesiones nuevas. */
  profile?: SessionProfile | null;
  /** Política de modelos por agente/fase del perfil activo. */
  modelPolicy?: ModelPolicy | null;
  /** Agente elegido en la cabecera; fuerza la selección del chat al cambiar. */
  agentForce?: { id: string; nonce: number } | null;
  onSessionChange?: (sessionId: string | null) => void;
  /** Marca actividad de este workspace terminada sin foco (aviso en el sidebar). */
  onWorkspaceActivity?: (workspaceId: string) => void;
  /** Sesión externa que debe abrirse (corridas de una carrera). */
  openSessionId?: string | null;
  onSessionOpened?: () => void;
  /** Sesión creada por la app antes de montar el chat (coordinador). */
  initialSessionId?: string | null;
  /** Huella del contexto activo, para leases de actividad. */
  contextHash?: string | null;
};

export function useChat({
  client,
  workspace,
  scope,
  profile,
  modelPolicy,
  agentForce,
  onSessionChange,
  onWorkspaceActivity,
  openSessionId,
  onSessionOpened,
  initialSessionId,
  contextHash,
}: UseChatInput) {
  const root = useAppContext();
  const modelStorageKey = prefKeys.model(workspace.id, scope);
  const agentStorageKey = prefKeys.agent(workspace.id, scope);
  const variantStorageKey = prefKeys.variant(workspace.id, scope);

  const { stream, dispatch, reportSessionError, resetSessionState, chooseVariant, chooseAgent } =
    useChatStreamState({
      workspace,
      root,
      modelStorageKey,
      agentStorageKey,
      variantStorageKey,
      agentForce,
    });
  const { streaming, busy, liveTools, branch, modelChoice, agentChoice, variant, error } = stream;

  const { models, agents, commands, skillCatalog, catalogLoading } = useChatCatalog({
    client,
    workspace,
    modelStorageKey,
    agentStorageKey,
    loadChatExtras: true,
    onResolved: ({ models: nextModels, agents: nextAgents, serverDefault }) => {
      dispatch({
        kind: "catalogResolved",
        models: nextModels,
        agents: nextAgents,
        savedModel: root.preferences.get(modelStorageKey),
        savedAgent: root.preferences.get(agentStorageKey),
        workspaceModel: workspace.model,
        serverDefault,
      });
    },
    onError: (message) => dispatch({ kind: "error", error: message }),
  });

  const chooseModel = useCallback(
    (key: string) => {
      const next = models.find((model) => model.key === key);
      dispatch({ kind: "modelChosen", key, model: next });
    },
    [models, dispatch],
  );

  const chooseAgentWithPolicy = useCallback(
    (id: string) => {
      chooseAgent(id);
      const policyModel = resolveAgentPolicyModel(modelPolicy, id);
      if (!policyModel) return;
      const next = models.find((model) => model.key === policyModel);
      if (!next) return;
      dispatch({ kind: "modelChosen", key: next.key, model: next });
    },
    [chooseAgent, dispatch, modelPolicy, models],
  );

  // Sesión activa, historial y lista: toda la persistencia de sesión.
  const {
    sessionId,
    messages,
    setMessages,
    sessions,
    sessionsRef,
    sessionsError,
    sessionsNotice,
    setSessionsError,
    setSessionsNotice,
    loadedSession,
    reload,
    reloadIncremental,
    refreshSessions,
    selectSession,
    renameSession,
    deleteSession,
    archiveSession,
    unarchiveSession,
    archivedView,
    setArchivedView,
    newConversation,
  } = useChatSessions({
    client,
    workspace,
    root,
    scope,
    profile,
    openSessionId,
    onSessionOpened,
    onSessionChange,
    initialSessionId,
    onError: reportSessionError,
    onSessionReset: resetSessionState,
  });

  // El stream en vivo manda mientras dure el turno; el historial persistido
  // corrige cualquier evento perdido y cubre los turnos anteriores.
  const todos = useMemo(() => stream.todos ?? latestTodoList(messages), [stream.todos, messages]);

  // Transferencia de sesiones: exportar, importar y bifurcar. Comparte los
  // avisos del panel con `useChatSessions` (un único mensaje para la vista).
  const { exportSession, importSession, forkSession } = useChatTransfer({
    client,
    root,
    workspace,
    sessionsRef,
    refreshSessions,
    selectSession,
    busy,
    setSessionsError,
    setSessionsNotice,
  });

  const { selectedModel, modelGroups, effectiveVariant, skills, modelName, agentName } =
    useChatSelection({
      models,
      agents,
      skillCatalog,
      workspace,
      modelChoice,
      variant,
    });

  // Solicitudes del agente (permisos y formularios): carga, respuestas y
  // operaciones estrechas para el bucle SSE.
  const {
    permissions,
    forms,
    requestError,
    requestBusy,
    replyPermission,
    replyForm,
    cancelForm,
    upsertPermission,
    removePermission,
    upsertForm,
    removeForm,
  } = useChatRequests({ client, sessionId });

  // Inbox de mensajes pendientes del servidor (steer/queue y edición).
  const {
    inbox,
    inboxBusy,
    inboxError,
    hasInboxItem,
    upsertInboxItem,
    removeInboxItem,
    updateInboxDelivery,
    changeInboxDelivery,
    cancelInboxItem,
  } = useChatInbox({ client, sessionId });

  // Rebobinado de conversación: corte marcado y acciones stage/clear/commit.
  const {
    revertMessageID,
    revertBusy,
    revertError,
    stageRevert,
    clearRevert,
    commitRevert,
    markStaged,
    markCleared,
  } = useChatRevert({ client, sessionId });

  // Objetivo de la sesión: estado, evaluación al cerrar turno y acciones.
  const { onTurnEnd, pauseGoalIfActive, ...goalApi } = useChatGoal({
    client,
    sessionId,
    workspace,
    root,
    sessions,
    messages,
    sessionsRef,
    loadedSession,
    busy,
    permissionsCount: permissions.length,
    formsCount: forms.length,
    dispatch,
  });

  const applySelection = useChatStream({
    client,
    workspace,
    root,
    modelStorageKey,
    agentStorageKey,
    variantStorageKey,
    initialSessionId,
    sessionId,
    sessionsRef,
    stream,
    dispatch,
    selectedModel,
    effectiveVariant,
    reload,
    reloadIncremental,
    refreshSessions,
    upsertPermission,
    removePermission,
    upsertForm,
    removeForm,
    hasInboxItem,
    upsertInboxItem,
    removeInboxItem,
    updateInboxDelivery,
    markStaged,
    markCleared,
    onTurnEnd,
    onWorkspaceActivity,
  });

  const composer = useChatComposer({
    client,
    sessionId,
    commands,
    busy,
    revertMessageID,
    commitRevert,
    stageRevert,
    cancelInboxItem,
    upsertInboxItem,
    pauseGoalIfActive,
    setMessages,
    dispatch,
    applySelection,
    modelStorageKey,
    agentStorageKey,
    variantStorageKey,
    initialSessionId,
    root,
  });

  const { handoff } = useChatHandoff({
    client,
    sessionId,
    models,
    agents,
    modelChoice,
    agentChoice,
    variant,
    goal: goalApi.goal,
    busy,
    revertMessageID,
    inboxCount: inbox.length,
    dispatch,
    setMessages,
  });

  const delegationsApi = useChatDelegations({
    client,
    workspace,
    sessionId,
    profile,
    modelPolicy,
    goal: goalApi.goal,
    models,
    agents,
    sessions,
    busy,
    revertMessageID,
    inbox,
    preferences: root.preferences,
    refreshSessions,
  });

  // La ejecución y las solicitudes pendientes mantienen vivo el contexto.
  useContextLease(
    contextHash,
    `chat-exec:${workspace.id}:${sessionId ?? "none"}`,
    "execution",
    Boolean(busy || streaming || composer.sending),
  );
  useContextLease(
    contextHash,
    `chat-requests:${workspace.id}:${sessionId ?? "none"}`,
    "requests",
    permissions.length > 0 ||
      forms.length > 0 ||
      inbox.length > 0 ||
      Boolean(requestBusy) ||
      Boolean(inboxBusy),
  );

  return {
    ...goalApi,
    sessionId,
    messages,
    todos,
    sessions,
    sessionsError,
    sessionsNotice,
    permissions,
    forms,
    revertMessageID,
    revertBusy,
    revertError,
    requestError,
    requestBusy,
    inbox,
    inboxBusy,
    inboxError,
    models,
    catalogLoading,
    agents,
    commands,
    skills,
    ...composer,
    handoff,
    ...delegationsApi,
    streaming,
    busy,
    liveTools,
    branch,
    modelChoice,
    agentChoice,
    effectiveVariant,
    error,
    selectedModel,
    modelGroups,
    modelName,
    agentName,
    canSend: Boolean((composer.input.trim() || composer.command) && sessionId && !composer.sending),
    chooseModel,
    chooseVariant,
    chooseAgent: chooseAgentWithPolicy,
    restoreRevert: clearRevert,
    newConversation,
    selectSession,
    renameSession,
    deleteSession,
    archiveSession,
    unarchiveSession,
    archivedView,
    setArchivedView,
    exportSession,
    importSession,
    forkSession,
    replyPermission,
    replyForm,
    cancelForm,
    removeInboxItem: cancelInboxItem,
    changeInboxDelivery,
  };
}
