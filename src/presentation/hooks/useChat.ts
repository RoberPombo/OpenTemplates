/**
 * Chat de un workspace como composición: sesión, historial y lista
 * (`useChatSessions`), catálogo y streaming, solicitudes del agente
 * (`useChatRequests`), objetivos (`useChatGoal`) y transferencia
 * (`useChatTransfer`). Los efectos secundarios viven en los hooks; aquí solo se
 * encadenan.
 */
import { useCallback, useEffect, useMemo, useReducer, useRef, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { Workspace } from "../../types";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { errorTextOr } from "../../domain/shared";
import {
  resolveCommandInvocation,
  selectWorkspaceSkills,
  type ChatCommand,
  type ChatSkill,
} from "../../domain/chat/commands";
import {
  agentLabel,
  effectiveVariant as supportedVariant,
  groupModelsByProvider,
  modelLabel,
  selectWorkspaceModels,
  toAgentOptions,
  toModelOptions,
  type AgentOption,
  type ModelOption,
} from "../../domain/chat/selection";
import type { QueuedMessage } from "../../domain/chat/inbox";
import type { ChatMessage } from "../../domain/chat/messages";
import { replaceChatMessageId } from "../../domain/chat/messages";
import { splitRevertedMessages } from "../../domain/chat/revert";
import {
  chatStreamReducer,
  eventRequestsReload,
  initialChatStreamState,
} from "../../domain/chat/stream";
import { latestTodoList } from "../../domain/chat/todos";
import {
  decideNotification,
  describeNotification,
  eventSessionId,
  isThrottledKind,
  notificationsEnabled,
} from "../../domain/chat/notifications";
import { eventTouchesSessionList, type SessionProfile } from "../../domain/chat/sessions";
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

/** El catálogo puede tardar en calentar; reintentos antes de darlo por vacío. */
const CATALOG_RETRIES = 8;
const CATALOG_RETRY_MS = 1500;

export function useChat({
  client,
  workspace,
  scope,
  profile,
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

  const [input, setInput] = useState("");
  const [sending, setSending] = useState(false);
  const [models, setModels] = useState<ModelOption[]>([]);
  const [catalogLoading, setCatalogLoading] = useState(true);
  const [agents, setAgents] = useState<AgentOption[]>([]);
  const [commands, setCommands] = useState<ChatCommand[]>([]);
  const [skillCatalog, setSkillCatalog] = useState<ChatSkill[]>([]);
  const [command, setCommand] = useState<ChatCommand | null>(null);
  const [selectedSkills, setSelectedSkills] = useState<ChatSkill[]>([]);
  // Avisos: último turno avisado por sesión y permisos ya avisados (sin repetir).
  const lastNotifiedAt = useRef<Record<string, number>>({});
  const notifiedRequests = useRef<Set<string>>(new Set());
  /** Sesión a la que pertenecen los ids de `notifiedRequests`. */
  const notifiedSession = useRef<string | null>(null);

  const [stream, dispatch] = useReducer(chatStreamReducer, undefined, () =>
    initialChatStreamState({
      branch: workspace.branch ?? null,
      modelChoice: root.preferences.get(modelStorageKey) ?? "",
      agentChoice: root.preferences.get(agentStorageKey) ?? "",
      variant: root.preferences.get(variantStorageKey) ?? "",
    }),
  );
  const { streaming, busy, liveTools, branch, modelChoice, agentChoice, variant, error } = stream;
  const streamTodos = stream.todos;

  const reportSessionError = useCallback((message: string) => {
    dispatch({ kind: "error", error: message });
  }, []);
  const resetSessionState = useCallback(() => {
    dispatch({ kind: "reset" });
  }, []);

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
  const todos = useMemo(() => streamTodos ?? latestTodoList(messages), [streamTodos, messages]);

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

  const selectedModel = useMemo(
    () => models.find((model) => model.key === modelChoice) ?? null,
    [models, modelChoice],
  );
  const modelGroups = useMemo(() => groupModelsByProvider(models), [models]);
  const effectiveVariant = supportedVariant(variant, selectedModel);
  const skills = useMemo(
    () => selectWorkspaceSkills(skillCatalog, workspace.skills, workspace.disabledSkills),
    [skillCatalog, workspace.skills, workspace.disabledSkills],
  );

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

  // La ejecución y las solicitudes pendientes mantienen vivo el contexto.
  useContextLease(
    contextHash,
    `chat-exec:${workspace.id}:${sessionId ?? "none"}`,
    "execution",
    Boolean(busy || streaming || sending),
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

  const modelName = useCallback(
    (model: { providerID: string; id: string } | undefined) => modelLabel(models, model),
    [models],
  );
  const agentName = useCallback((id: string | undefined) => agentLabel(agents, id), [agents]);

  useEffect(() => {
    // Reinicio del compositor al cambiar de workspace o de ámbito: el comando y
    // las skills forman parte de un borrador de UI que no sobrevive al cambio, y
    // el reducer recarga las preferencias del ámbito nuevo. No es un valor
    // derivable porque el cambio llega por props y debe aplicarse como una única
    // transición junto al `dispatch`.
    // oxlint-disable-next-line react/set-state-in-effect -- reset deliberado por cambio de workspace/scope
    setCommand(null);
    setSelectedSkills([]);
    dispatch({
      kind: "workspaceChanged",
      modelChoice: root.preferences.get(modelStorageKey) ?? "",
      agentChoice: root.preferences.get(agentStorageKey) ?? "",
      variant: root.preferences.get(variantStorageKey) ?? "",
    });
  }, [
    modelStorageKey,
    agentStorageKey,
    variantStorageKey,
    // `initialSessionId` no se lee en el efecto, pero identifica una sesión
    // abierta desde fuera (coordinador o carrera): su cambio debe reiniciar la
    // selección del compositor igual que un cambio de ámbito.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- reinicio intencional al abrir sesión externa
    initialSessionId,
    root,
  ]);

  // Catálogo de modelos y agentes del workspace.
  useEffect(() => {
    let alive = true;
    (async () => {
      // Al arrancar el servidor tarda: reintentamos para no dejar "Cargando…".
      const loadCatalog = async () => {
        for (let attempt = 0; ; attempt++) {
          const response = await client.model.list({
            location: { directory: workspace.projectPath },
          });
          const options = toModelOptions(response.data);
          if (options.length > 0 || attempt >= CATALOG_RETRIES) return options;
          await new Promise((resolve) => setTimeout(resolve, CATALOG_RETRY_MS));
          if (!alive) return null;
        }
      };

      try {
        const [catalog, agentResponse, defaultResponse] = await Promise.all([
          loadCatalog(),
          client.agent.list({ location: { directory: workspace.projectPath } }),
          client.model
            .default({ location: { directory: workspace.projectPath } })
            .catch(() => null),
        ]);
        if (!alive || !catalog) return;

        const nextModels = selectWorkspaceModels(catalog, workspace.models);
        const nextAgents = toAgentOptions(agentResponse.data);
        setModels(nextModels);
        setAgents(nextAgents);
        setCatalogLoading(false);

        dispatch({
          kind: "catalogResolved",
          models: nextModels,
          agents: nextAgents,
          savedModel: root.preferences.get(modelStorageKey),
          savedAgent: root.preferences.get(agentStorageKey),
          workspaceModel: workspace.model,
          serverDefault: defaultResponse?.data ?? null,
        });
      } catch (err) {
        if (alive) {
          setCatalogLoading(false);
          dispatch({ kind: "error", error: errorTextOr(err) });
        }
      }
    })();
    return () => {
      alive = false;
    };
  }, [
    client,
    workspace.projectPath,
    workspace.model,
    workspace.models,
    modelStorageKey,
    agentStorageKey,
    root,
  ]);

  // Comandos y skills del servidor; si fallan, el composer sigue funcionando.
  useEffect(() => {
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
  }, [client, workspace.projectPath]);

  useEffect(() => {
    if (modelChoice) root.preferences.set(modelStorageKey, modelChoice);
    if (agentChoice) root.preferences.set(agentStorageKey, agentChoice);
    if (effectiveVariant) root.preferences.set(variantStorageKey, effectiveVariant);
    else root.preferences.remove(variantStorageKey);
  }, [
    modelChoice,
    agentChoice,
    effectiveVariant,
    modelStorageKey,
    agentStorageKey,
    variantStorageKey,
    root,
  ]);

  // Rama de git del directorio de trabajo.
  useEffect(() => {
    dispatch({ kind: "branch", branch: workspace.branch ?? null });
    let alive = true;
    void (async () => {
      try {
        const response = await client.vcs.get({
          location: { directory: workspace.projectPath },
        });
        if (!alive) return;
        dispatch({ kind: "branch", branch: response.data.branch.current ?? null });
      } catch {
        // El directorio puede no ser un repositorio git.
      }
    })();
    return () => {
      alive = false;
    };
  }, [client, workspace.projectPath, workspace.branch]);

  const applySelection = useCallback(
    async (id: string) => {
      if (selectedModel) {
        const signature = `${id}|${selectedModel.key}|${effectiveVariant}`;
        if (stream.appliedModel !== signature) {
          await client.session.switchModel({
            sessionID: id,
            model: {
              id: selectedModel.id,
              providerID: selectedModel.providerID,
              ...(effectiveVariant ? { variant: effectiveVariant } : {}),
            },
          });
          dispatch({ kind: "applied", model: signature });
        }
      }
      if (agentChoice) {
        const signature = `${id}|${agentChoice}`;
        if (stream.appliedAgent !== signature) {
          await client.session.switchAgent({ sessionID: id, agent: agentChoice });
          dispatch({ kind: "applied", agent: signature });
        }
      }
    },
    [
      agentChoice,
      client,
      effectiveVariant,
      selectedModel,
      stream.appliedModel,
      stream.appliedAgent,
    ],
  );

  useEffect(() => {
    if (!sessionId) return;
    applySelection(sessionId).catch((err) => dispatch({ kind: "error", error: errorTextOr(err) }));
  }, [applySelection, sessionId]);
  useEffect(() => {
    let alive = true;
    const abort = new AbortController();
    // Los ids avisados son de la sesión anterior: se liberan al abrir su
    // suscripción, no en un efecto aparte. Comparar la sesión evita borrarlos
    // si la suscripción se reabre por otro motivo.
    if (notifiedSession.current !== sessionId) {
      notifiedSession.current = sessionId;
      notifiedRequests.current.clear();
    }
    (async () => {
      try {
        for await (const event of client.event.subscribe({
          signal: abort.signal,
        })) {
          if (!alive) break;
          // Aviso nativo y marca del sidebar: se evalúa con el foco actual.
          const now = Date.now();
          const focused = typeof document === "undefined" ? true : document.hasFocus();
          const eventSession = eventSessionId(event);
          const sessionTitle = eventSession
            ? (sessionsRef.current.find((item) => item.id === eventSession)?.title ?? null)
            : null;
          const context = {
            workspace: { id: workspace.id, name: workspace.name },
            sessionTitle,
          };
          const activity = describeNotification(event, context);
          if (activity && !focused) onWorkspaceActivity?.(workspace.id);
          const payload = decideNotification(event, context, {
            enabled: notificationsEnabled(root.preferences.get(prefKeys.notifications)),
            focused,
            now,
            lastNotifiedAt: activity ? (lastNotifiedAt.current[activity.sessionId] ?? null) : null,
          });
          const duplicate = Boolean(
            payload?.requestId && notifiedRequests.current.has(payload.requestId),
          );
          if (payload && !duplicate) {
            if (payload.requestId) notifiedRequests.current.add(payload.requestId);
            if (isThrottledKind(payload.kind)) {
              lastNotifiedAt.current[payload.sessionId] = now;
            }
            void root.notifications.notify({
              title: payload.title,
              body: payload.body,
              workspaceId: payload.workspaceId,
            });
          }
          const permission = event.permission;
          if (permission && permission.sessionID === sessionId) {
            upsertPermission(permission);
          }
          const permissionReply = event.permissionReply;
          if (permissionReply) notifiedRequests.current.delete(permissionReply.requestID);
          if (permissionReply && permissionReply.sessionID === sessionId) {
            removePermission(permissionReply.requestID);
          }
          const form = event.form;
          if (form && form.sessionID === sessionId) {
            upsertForm(form);
          }
          const formSettled = event.formSettled;
          if (formSettled) notifiedRequests.current.delete(formSettled.formID);
          if (formSettled && formSettled.sessionID === sessionId) {
            removeForm(formSettled.formID);
          }
          const inboxEnqueued = event.inboxEnqueued;
          if (inboxEnqueued && inboxEnqueued.sessionID === sessionId) {
            // Un envío normal en reposo también emite inbox.enqueued con
            // delivery «queue»; solo se pinta lo que ya estaba o llega como steer.
            const item = inboxEnqueued.item;
            if (item.delivery === "steer" || hasInboxItem(item.id)) upsertInboxItem(item);
          }
          const inboxRemoved = event.inboxRemoved;
          if (inboxRemoved && inboxRemoved.sessionID === sessionId) {
            const wasPending = removeInboxItem(inboxRemoved.id);
            // Al entregarse un pendiente, el mensaje ya vive en el historial.
            if (wasPending) void reloadIncremental();
          }
          const inboxDelivery = event.inboxDelivery;
          if (inboxDelivery && inboxDelivery.sessionID === sessionId) {
            updateInboxDelivery(inboxDelivery.id, inboxDelivery.delivery);
          }
          const revertStaged = event.revertStaged;
          if (revertStaged && revertStaged.sessionID === sessionId) {
            markStaged(revertStaged.messageID);
          }
          const revertCleared = event.revertCleared;
          if (revertCleared && revertCleared.sessionID === sessionId) {
            markCleared();
          }
          const revertCommitted = event.revertCommitted;
          if (revertCommitted && revertCommitted.sessionID === sessionId) {
            markCleared();
            // El commit borra el tramo rebobinado en el servidor: recarga completa.
            void reload();
          }
          dispatch({ kind: "event", event, sessionId });
          if (eventRequestsReload(event, sessionId)) {
            void reloadIncremental().finally(() => {
              dispatch({ kind: "streamCleared" });
              onTurnEnd(event.type === "session.execution.failed");
            });
          }
          if (eventTouchesSessionList(event)) {
            void refreshSessions();
          }
        }
      } catch (err) {
        if (alive && !abort.signal.aborted) {
          dispatch({ kind: "error", error: errorTextOr(err) });
        }
      }
    })();
    return () => {
      alive = false;
      abort.abort();
    };
  }, [
    // La suscripción se reabre cuando cambia cualquiera de estas dependencias:
    // es el efecto correcto para un stream externo. El analizador no las ve
    // porque se leen dentro de la IIFE async y las marca como innecesarias.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- falso positivo con IIFE async
    client,
    sessionId,
    reloadIncremental,
    refreshSessions,
    sessionsRef,
    root,
    workspace.id,
    workspace.name,
    onWorkspaceActivity,
    onTurnEnd,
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
    reload,
  ]);

  const chooseModel = useCallback(
    (key: string) => {
      const next = models.find((model) => model.key === key);
      dispatch({ kind: "modelChosen", key, model: next });
    },
    [models],
  );

  const chooseVariant = useCallback((value: string) => {
    dispatch({ kind: "choices", variant: value });
  }, []);

  const chooseAgent = useCallback((id: string) => {
    dispatch({ kind: "choices", agentChoice: id });
  }, []);

  // La cabecera del workspace elige agente; el chat usa el mismo estado para
  // que la siguiente sesión y los turnos actuales lo respeten.
  useEffect(() => {
    if (agentForce?.id) dispatch({ kind: "choices", agentChoice: agentForce.id });
  }, [agentForce?.id, agentForce?.nonce]);

  const chooseCommand = useCallback((next: ChatCommand) => {
    setCommand(next);
  }, []);

  const clearCommand = useCallback(() => setCommand(null), []);

  const chooseSkill = useCallback((skill: ChatSkill) => {
    setSelectedSkills((prev) =>
      prev.some((item) => item.id === skill.id) ? prev : [...prev, skill],
    );
  }, []);

  const removeSkill = useCallback((id: string) => {
    setSelectedSkills((prev) => prev.filter((item) => item.id !== id));
  }, []);

  async function send() {
    const text = input.trim();
    const invocation = resolveCommandInvocation({ text, selected: command, commands });
    if ((!text && !invocation) || sending || !sessionId) return;
    const queueing = busy;
    setSending(true);
    if (revertMessageID) {
      // Enviar con un revert marcado lo confirma en el servidor: se adelanta el
      // commit para limpiar también la cola local antes del mensaje nuevo.
      const committed = await commitRevert();
      if (!committed) {
        setSending(false);
        return;
      }
      setMessages((prev) => splitRevertedMessages(prev, revertMessageID).visible);
    }
    dispatch({ kind: "error", error: null });
    const attachedSkills = selectedSkills.map((skill) => ({ id: skill.id }));
    const bubbleText = invocation
      ? `/${invocation.command.name}${invocation.args ? ` ${invocation.args}` : ""}`
      : text;
    setInput("");
    setCommand(null);
    setSelectedSkills([]);
    const localId = `local-${Date.now()}`;
    try {
      const id = sessionId;
      if (!queueing) {
        setMessages((prev) => [
          ...prev,
          {
            id: localId,
            role: "user",
            text: bubbleText,
            reasoning: "",
            tools: [],
            created: Date.now(),
          },
        ]);
        dispatch({ kind: "executionStarted" });
      }
      try {
        await applySelection(id);
      } catch (err) {
        dispatch({ kind: "error", error: errorTextOr(err) });
      }
      const delivery = queueing ? ("steer" as const) : undefined;
      if (invocation) {
        await client.session.command({
          sessionID: id,
          name: invocation.command.name,
          text: invocation.args,
          ...(attachedSkills.length > 0 ? { skills: attachedSkills } : {}),
          ...(delivery ? { delivery } : {}),
        });
      } else {
        const admitted = await client.session.prompt({
          sessionID: id,
          text,
          ...(attachedSkills.length > 0 ? { skills: attachedSkills } : {}),
          ...(delivery ? { delivery } : {}),
        });
        if (admitted) {
          if (queueing) {
            upsertInboxItem(admitted);
          } else {
            setMessages((prev) => replaceChatMessageId(prev, localId, admitted.id));
          }
        }
      }
    } catch (err) {
      dispatch({ kind: "error", error: errorTextOr(err) });
      if (queueing) {
        setInput(text);
      } else {
        dispatch({ kind: "busy", busy: false });
      }
    } finally {
      setSending(false);
    }
  }

  async function editInboxItem(item: QueuedMessage) {
    const cancelled = await cancelInboxItem(item.id);
    if (!cancelled) return;
    setInput((prev) => {
      const current = prev.trim();
      return current ? `${current}\n\n${item.text}` : item.text;
    });
  }

  async function stop() {
    if (!sessionId) return;
    pauseGoalIfActive();
    try {
      await client.session.interrupt({ sessionID: sessionId });
    } catch (err) {
      dispatch({ kind: "error", error: errorTextOr(err) });
    } finally {
      dispatch({ kind: "executionStopped" });
    }
  }

  async function rewindToMessage(message: ChatMessage) {
    if (!sessionId || message.role !== "user") return;
    const staged = await stageRevert(message.id);
    if (!staged) return;
    // El prompt original vuelve al composer (sin pisar lo que ya hubiera).
    setInput((prev) => {
      const current = prev.trim();
      return current ? `${current}\n\n${message.text}` : message.text;
    });
  }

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
    input,
    setInput,
    sending,
    models,
    catalogLoading,
    agents,
    commands,
    skills,
    command,
    selectedSkills,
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
    canSend: Boolean((input.trim() || command) && sessionId && !sending),
    chooseModel,
    chooseVariant,
    chooseAgent,
    chooseCommand,
    clearCommand,
    chooseSkill,
    removeSkill,
    send,
    stop,
    rewindToMessage,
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
    editInboxItem,
    removeInboxItem: cancelInboxItem,
    changeInboxDelivery,
  };
}
