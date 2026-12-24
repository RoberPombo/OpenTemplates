/**
 * Estado del stream de chat (reducer de `domain/chat/stream`) y suscripción
 * SSE con avisos nativos. Mantiene el estado de selección/modelo/agente y
 * traduce eventos a solicitudes, inbox, revert, recargas y notificaciones.
 */
import { useCallback, useEffect, useReducer, useRef, type Dispatch, type RefObject } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { Workspace } from "../../types";
import { errorTextOr } from "../../domain/shared";
import type { ModelOption } from "../../domain/chat/selection";
import type { AgentForm } from "../../domain/chat/forms";
import type { PermissionRequest } from "../../domain/chat/permissions";
import type { QueuedMessage, InboxDelivery } from "../../domain/chat/inbox";
import type { SessionSummary } from "../../domain/chat/sessions";
import {
  chatStreamReducer,
  eventRequestsReload,
  initialChatStreamState,
  type ChatStreamAction,
  type ChatStreamState,
} from "../../domain/chat/stream";
import {
  decideNotification,
  describeNotification,
  eventSessionId,
  isThrottledKind,
  notificationsEnabled,
} from "../../domain/chat/notifications";
import { eventTouchesSessionList } from "../../domain/chat/sessions";

type StreamStateInput = {
  workspace: Workspace;
  root: CompositionRoot;
  modelStorageKey: string;
  agentStorageKey: string;
  variantStorageKey: string;
  agentForce?: { id: string; nonce: number } | null;
};

export function useChatStreamState({
  workspace,
  root,
  modelStorageKey,
  agentStorageKey,
  variantStorageKey,
  agentForce,
}: StreamStateInput) {
  const [stream, dispatch] = useReducer(chatStreamReducer, undefined, () =>
    initialChatStreamState({
      branch: workspace.branch ?? null,
      modelChoice: root.preferences.get(modelStorageKey) ?? "",
      agentChoice: root.preferences.get(agentStorageKey) ?? "",
      variant: root.preferences.get(variantStorageKey) ?? "",
    }),
  );

  const reportSessionError = useCallback((message: string) => {
    dispatch({ kind: "error", error: message });
  }, []);
  const resetSessionState = useCallback(() => {
    dispatch({ kind: "reset" });
  }, []);

  const chooseVariant = useCallback((value: string) => {
    dispatch({ kind: "choices", variant: value });
  }, []);

  const chooseAgent = useCallback((id: string) => {
    dispatch({ kind: "choices", agentChoice: id });
  }, []);

  // La cabecera del workspace elige agente; el chat usa el mismo estado para
  // que la siguiente sesión y los turnos actuales lo respeten.
  // oxlint-disable-next-line react/exhaustive-effect-dependencies -- el nonce fuerza reaplicar el agente
  useEffect(() => {
    if (agentForce?.id) dispatch({ kind: "choices", agentChoice: agentForce.id });
  }, [
    agentForce?.id,
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- el nonce fuerza reaplicar el agente
    agentForce?.nonce,
  ]);

  return { stream, dispatch, reportSessionError, resetSessionState, chooseVariant, chooseAgent };
}

type StreamInput = {
  client: ChatServer;
  workspace: Workspace;
  root: CompositionRoot;
  modelStorageKey: string;
  agentStorageKey: string;
  variantStorageKey: string;
  initialSessionId?: string | null;
  sessionId: string | null;
  sessionsRef: RefObject<SessionSummary[]>;
  stream: ChatStreamState;
  dispatch: Dispatch<ChatStreamAction>;
  selectedModel: ModelOption | null;
  effectiveVariant: string;
  reload: () => Promise<void>;
  reloadIncremental: () => Promise<void>;
  refreshSessions: () => Promise<void>;
  upsertPermission: (permission: PermissionRequest) => void;
  removePermission: (id: string) => void;
  upsertForm: (form: AgentForm) => void;
  removeForm: (id: string) => void;
  hasInboxItem: (id: string) => boolean;
  upsertInboxItem: (item: QueuedMessage) => void;
  removeInboxItem: (id: string) => boolean;
  updateInboxDelivery: (id: string, delivery: InboxDelivery) => void;
  markStaged: (messageID: string) => void;
  markCleared: () => void;
  onTurnEnd: (failed: boolean) => void;
  onWorkspaceActivity?: (workspaceId: string) => void;
};

export function useChatStream({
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
}: StreamInput) {
  const { modelChoice, agentChoice } = stream;
  // Avisos: último turno avisado por sesión y permisos ya avisados (sin repetir).
  const lastNotifiedAt = useRef<Record<string, number>>({});
  const notifiedRequests = useRef<Set<string>>(new Set());
  /** Sesión a la que pertenecen los ids de `notifiedRequests`. */
  const notifiedSession = useRef<string | null>(null);

  // Reinicio del compositor al cambiar de workspace o de ámbito: el reducer
  // recarga las preferencias del ámbito nuevo en una única transición.
  useEffect(() => {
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
    dispatch,
  ]);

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
  }, [client, workspace.projectPath, workspace.branch, dispatch]);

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
      dispatch,
    ],
  );

  useEffect(() => {
    if (!sessionId) return;
    applySelection(sessionId).catch((err) => dispatch({ kind: "error", error: errorTextOr(err) }));
  }, [applySelection, sessionId, dispatch]);

  // oxlint-disable-next-line react/exhaustive-effect-dependencies -- suscripción SSE reabierta por sus dependencias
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
    // La suscripción se reabre cuando cambia cualquiera de estas dependencias:
    // es el efecto correcto para un stream externo.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- falso positivo con IIFE async
  }, [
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
    dispatch,
  ]);

  return applySelection;
}
