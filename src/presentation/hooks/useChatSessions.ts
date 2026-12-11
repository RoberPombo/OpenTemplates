/**
 * Sesión de chat de un workspace: id activo, historial de mensajes y lista de
 * sesiones (carga, renombrado, borrado, archivado/restaurado, apertura externa
 * y conversación nueva).
 *
 * Toda la persistencia de sesión (`prefKeys.session`) vive aquí. El streaming y
 * el catálogo siguen en `useChat`: este hook solo avisa por callbacks estables,
 * de modo que `reload` y `refreshSessions` no cambian entre renders.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { prefKeys } from "../../domain/repositories/Preferences";
import type { Workspace } from "../../types";
import { errorTextOr } from "../../domain/shared";
import {
  mergeChatMessages,
  toChatMessages,
  type ChatMessage,
  type RawSessionMessage,
} from "../../domain/chat/messages";
import { parseModelRef } from "../../domain/chat/selection";
import {
  profileMetadata,
  sortSessionsByRecent,
  toSessionSummaries,
  type SessionProfile,
  type SessionSummary,
} from "../../domain/chat/sessions";

/**
 * Tamaño de página para pedir solo lo nuevo. El cursor no admite `order`, así
 * que la paginación continúa con `cursor.next` mientras la página venga llena.
 */
const INCREMENTAL_PAGE = 50;

export type UseChatSessionsInput = {
  client: ChatServer;
  workspace: Workspace;
  root: CompositionRoot;
  /** Ámbito de sesiones (huella del contexto/perfil); separa historiales. */
  scope?: string;
  /** Perfil activo que se guarda en la metadata de las sesiones nuevas. */
  profile?: SessionProfile | null;
  /** Sesión externa que debe abrirse (corridas de una carrera). */
  openSessionId?: string | null;
  onSessionOpened?: () => void;
  onSessionChange?: (sessionId: string | null) => void;
  /** Sesión creada por la app antes de montar el chat (coordinador). */
  initialSessionId?: string | null;
  /** Aviso de error para la vista; el estado de streaming vive en `useChat`. */
  onError: (message: string) => void;
  /** Reinicia el estado de streaming al cambiar o limpiar la sesión. */
  onSessionReset: () => void;
};

export function useChatSessions({
  client,
  workspace,
  root,
  scope,
  profile,
  openSessionId,
  onSessionOpened,
  onSessionChange,
  initialSessionId,
  onError,
  onSessionReset,
}: UseChatSessionsInput) {
  const storageKey = prefKeys.session(workspace.id, scope);
  const sessionProfileMetadata = useMemo(() => profileMetadata(profile), [profile]);

  const [sessionId, setSessionId] = useState<string | null>(
    () => initialSessionId ?? root.preferences.get(storageKey),
  );
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [sessions, setSessions] = useState<SessionSummary[]>([]);
  /** Modo «Archivadas»: pide `archived: true`; el listado normal excluye archivadas. */
  const [archivedView, setArchivedView] = useState(false);
  const [sessionsError, setSessionsError] = useState<string | null>(null);
  const [sessionsNotice, setSessionsNotice] = useState<string | null>(null);
  /** Sesión cuyos mensajes ya están cargados (puerta de reanudación del objetivo). */
  const [loadedSession, setLoadedSession] = useState<string | null>(null);
  const sessionsRef = useRef<SessionSummary[]>([]);
  /** Cursor para pedir los mensajes posteriores al último cargado. */
  const messageCursorRef = useRef<{ sessionId: string; cursor: string } | null>(null);
  // El modelo del perfil se pasa al crear la sesión; no se fija en la config.
  const workspaceModelRef = useMemo(() => parseModelRef(workspace.model), [workspace.model]);

  useEffect(() => {
    onSessionChange?.(sessionId);
  }, [onSessionChange, sessionId]);

  const reload = useCallback(async () => {
    if (!sessionId) return;
    try {
      const response = await client.message.list({
        sessionID: sessionId,
        limit: 200,
        order: "asc",
      });
      // El cursor solo se conserva si la respuesta trae ancla; sin ella, el
      // siguiente cierre de turno cae a la recarga completa.
      messageCursorRef.current = response.cursor?.next
        ? { sessionId, cursor: response.cursor.next }
        : null;
      setMessages(toChatMessages(response.data));
      setLoadedSession(sessionId);
    } catch (err) {
      messageCursorRef.current = null;
      root.preferences.remove(storageKey);
      setSessionId(null);
      setMessages([]);
      setLoadedSession(null);
      onError(errorTextOr(err));
    }
  }, [client, sessionId, storageKey, root, onError]);

  /**
   * Al cerrar un turno pide solo los mensajes posteriores al último conocido y
   * los fusiona con el historial visible. Sin cursor (historial vacío o
   * adaptador que no lo expone) cae a la recarga completa.
   */
  const reloadIncremental = useCallback(async () => {
    if (!sessionId) return;
    const anchor = messageCursorRef.current;
    if (!anchor || anchor.sessionId !== sessionId) {
      await reload();
      return;
    }
    try {
      let cursor = anchor.cursor;
      const fetched: RawSessionMessage[] = [];
      let advanced = false;
      for (;;) {
        const response = await client.message.list({
          sessionID: sessionId,
          cursor,
          limit: INCREMENTAL_PAGE,
        });
        // La sesión pudo cambiar mientras la petición estaba en vuelo.
        if (messageCursorRef.current?.sessionId !== sessionId) return;
        fetched.push(...response.data);
        const next = response.cursor?.next;
        if (next) {
          cursor = next;
          advanced = true;
        }
        if (response.data.length < INCREMENTAL_PAGE || !next) break;
      }
      const additions = toChatMessages(fetched);
      if (additions.length > 0) {
        setMessages((current) => mergeChatMessages(current, additions));
      }
      messageCursorRef.current = advanced ? { sessionId, cursor } : anchor;
      setLoadedSession(sessionId);
    } catch (err) {
      onError(errorTextOr(err));
    }
  }, [client, sessionId, reload, onError]);

  const refreshSessions = useCallback(async () => {
    try {
      const response = await client.session.list({
        directory: workspace.projectPath,
        limit: 100,
        archived: archivedView,
      });
      setSessions(sortSessionsByRecent(toSessionSummaries(response.data)));
      setSessionsError(null);
    } catch (err) {
      setSessionsError(errorTextOr(err));
    }
  }, [client, workspace.projectPath, archivedView]);

  useEffect(() => {
    // Carga de la lista de sesiones del workspace (I/O externa). El setState
    // ocurre al resolver la promesa; el analizador no distingue ese límite.
    // oxlint-disable-next-line react/set-state-in-effect -- carga asíncrona de sesiones
    void refreshSessions();
  }, [refreshSessions]);

  useEffect(() => {
    sessionsRef.current = sessions;
  }, [sessions]);

  const selectSession = useCallback(
    (id: string) => {
      if (id === sessionId) return;
      setSessionsNotice(null);
      root.preferences.set(storageKey, id);
      messageCursorRef.current = null;
      setSessionId(id);
      setMessages([]);
      onSessionReset();
    },
    [sessionId, storageKey, root, onSessionReset],
  );

  const openedSessionRef = useRef<string | null>(null);
  useEffect(() => {
    if (!openSessionId) {
      openedSessionRef.current = null;
      return;
    }
    if (openedSessionRef.current === openSessionId) return;
    openedSessionRef.current = openSessionId;
    // `openSessionId` es una petición externa (carrera o coordinador) de abrir
    // una sesión: hay que aplicarla una sola vez y avisar al solicitante.
    // oxlint-disable-next-line react/set-state-in-effect -- apertura de sesión externa
    if (openSessionId !== sessionId) selectSession(openSessionId);
    onSessionOpened?.();
  }, [openSessionId, sessionId, selectSession, onSessionOpened]);

  const renameSession = useCallback(
    async (id: string, title: string) => {
      const next = title.trim();
      if (!next) return;
      try {
        await client.session.update({ sessionID: id, title: next });
        await refreshSessions();
      } catch (err) {
        setSessionsError(errorTextOr(err));
      }
    },
    [client, refreshSessions],
  );

  /**
   * Archiva una sesión (`session.update` `archived: true`). No archiva la
   * sesión activa: hay que cerrarla o cambiar de sesión antes. Actualiza la
   * lista al momento y luego la refresca; el evento `session.archived` también.
   */
  const archiveSession = useCallback(
    async (id: string) => {
      if (id === sessionId) return;
      try {
        await client.session.update({ sessionID: id, archived: true });
        setSessions((current) => current.filter((session) => session.id !== id));
        setSessionsError(null);
        await refreshSessions();
      } catch (err) {
        setSessionsError(errorTextOr(err));
      }
    },
    [client, sessionId, refreshSessions],
  );

  /** Restaura una sesión archivada (`archived: false`); actualiza al momento. */
  const unarchiveSession = useCallback(
    async (id: string) => {
      try {
        await client.session.update({ sessionID: id, archived: false });
        setSessions((current) => current.filter((session) => session.id !== id));
        setSessionsError(null);
        await refreshSessions();
      } catch (err) {
        setSessionsError(errorTextOr(err));
      }
    },
    [client, refreshSessions],
  );

  const deleteSession = useCallback(
    async (id: string) => {
      try {
        await client.session.remove({ sessionID: id });
        if (id === sessionId) {
          root.preferences.remove(storageKey);
          messageCursorRef.current = null;
          setSessionId(null);
          setMessages([]);
          onSessionReset();
        }
        await refreshSessions();
      } catch (err) {
        setSessionsError(errorTextOr(err));
      }
    },
    [client, sessionId, storageKey, root, onSessionReset, refreshSessions],
  );

  const newConversation = useCallback(() => {
    root.preferences.remove(storageKey);
    messageCursorRef.current = null;
    setSessionId(null);
    setMessages([]);
    setSessionsNotice(null);
    onSessionReset();
  }, [storageKey, root, onSessionReset]);

  useEffect(() => {
    // La huella del ámbito (workspace + perfil) cambia la sesión persistida: el
    // historial de la anterior no debe sobrevivir. Es un reset por cambio de
    // fuente, no un valor derivable, y debe aplicarse antes de la recarga.
    messageCursorRef.current = null;
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de ámbito
    setSessionId(initialSessionId ?? root.preferences.get(storageKey));
    setMessages([]);
    setLoadedSession(null);
  }, [storageKey, initialSessionId, root]);

  useEffect(() => {
    // Cambia la sesión activa: se invalida el cursor y el historial cargado y se
    // pide el de la nueva. El efecto es el punto correcto porque la recarga es
    // I/O externa y el reset debe precederla en el mismo commit.
    messageCursorRef.current = null;
    // oxlint-disable-next-line react/set-state-in-effect -- reset y recarga al cambiar de sesión
    setLoadedSession(null);
    if (!sessionId) {
      setMessages([]);
      return;
    }
    void reload();
  }, [sessionId, reload]);

  useEffect(() => {
    if (sessionId || initialSessionId) return;
    let alive = true;
    (async () => {
      try {
        const session = await client.session.create({
          location: { directory: workspace.projectPath },
          title: `Chat · ${workspace.name}`,
          ...(workspaceModelRef ? { model: workspaceModelRef } : {}),
          ...(sessionProfileMetadata ? { metadata: sessionProfileMetadata } : {}),
        });
        if (!alive) return;
        setSessionId(session.id);
        root.preferences.set(storageKey, session.id);
        void refreshSessions();
      } catch (err) {
        if (alive) onError(errorTextOr(err));
      }
    })();
    return () => {
      alive = false;
    };
  }, [
    client,
    sessionId,
    initialSessionId,
    storageKey,
    workspace.name,
    workspace.projectPath,
    workspaceModelRef,
    sessionProfileMetadata,
    root,
    refreshSessions,
    onError,
  ]);

  return {
    sessionId,
    messages,
    setMessages,
    sessions,
    sessionsRef,
    sessionsError,
    sessionsNotice,
    setSessionsError,
    setSessionsNotice,
    archivedView,
    setArchivedView,
    loadedSession,
    reload,
    reloadIncremental,
    refreshSessions,
    selectSession,
    renameSession,
    archiveSession,
    unarchiveSession,
    deleteSession,
    newConversation,
  };
}
