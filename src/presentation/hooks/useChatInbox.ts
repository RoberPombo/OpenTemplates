/**
 * Mensajes pendientes del inbox de la sesión (`session.inbox.*`).
 *
 * Carga los pendientes al abrir o cambiar de sesión, expone operaciones
 * estrechas para que el bucle SSE mantenga la tira al día y degrada sin ruido
 * si el servidor aún no tiene el inbox (opencode < 2.6). Sin DOM ni componentes:
 * solo el puerto `ChatServer` y estado de React.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import {
  removeQueuedMessage,
  setQueuedDelivery,
  upsertQueuedMessage,
  type InboxDelivery,
  type QueuedMessage,
} from "../../domain/chat/inbox";
import { errorTextOr } from "../../domain/shared";

export type UseChatInboxInput = {
  client: ChatServer;
  sessionId: string | null;
};

export function useChatInbox({ client, sessionId }: UseChatInboxInput) {
  const [inbox, setInboxState] = useState<QueuedMessage[]>([]);
  const inboxRef = useRef<QueuedMessage[]>([]);
  const [inboxBusy, setInboxBusy] = useState<string | null>(null);
  const [inboxError, setInboxError] = useState<string | null>(null);

  const setInbox = useCallback((update: (prev: QueuedMessage[]) => QueuedMessage[]) => {
    const next = update(inboxRef.current);
    if (next === inboxRef.current) return;
    inboxRef.current = next;
    setInboxState(next);
  }, []);

  // La lista de pendientes es de la sesión anterior: se limpia al cambiarla y
  // se pregunta al servidor por la nueva. Un error de carga se ignora para que
  // un servidor sin inbox no ensucie el chat.
  useEffect(() => {
    let alive = true;
    inboxRef.current = [];
    // oxlint-disable-next-line react/set-state-in-effect -- reset y carga al cambiar de sesión
    setInboxState([]);
    setInboxError(null);
    setInboxBusy(null);
    if (!sessionId) return;
    void (async () => {
      try {
        const items = await client.inbox.list({ sessionID: sessionId });
        if (!alive) return;
        inboxRef.current = items;
        setInboxState(items);
      } catch {
        // Servidor antiguo o inbox no disponible: la tira queda vacía.
      }
    })();
    return () => {
      alive = false;
    };
  }, [client, sessionId]);

  const hasInboxItem = useCallback((id: string) => {
    return inboxRef.current.some((item) => item.id === id);
  }, []);

  const upsertInboxItem = useCallback(
    (item: QueuedMessage) => setInbox((prev) => upsertQueuedMessage(prev, item)),
    [setInbox],
  );

  /** Quita un pendiente localmente; devuelve si estaba para decidir recargas. */
  const removeInboxItem = useCallback(
    (id: string): boolean => {
      if (!inboxRef.current.some((item) => item.id === id)) return false;
      setInbox((prev) => removeQueuedMessage(prev, id));
      return true;
    },
    [setInbox],
  );

  const updateInboxDelivery = useCallback(
    (id: string, delivery: InboxDelivery) => {
      setInbox((prev) => setQueuedDelivery(prev, id, delivery));
    },
    [setInbox],
  );

  const changeInboxDelivery = useCallback(
    async (id: string, delivery: InboxDelivery): Promise<boolean> => {
      if (!sessionId) return false;
      setInboxBusy(id);
      try {
        await client.inbox.update({ sessionID: sessionId, inboxID: id, delivery });
        updateInboxDelivery(id, delivery);
        setInboxError(null);
        return true;
      } catch (err) {
        setInboxError(errorTextOr(err));
        return false;
      } finally {
        setInboxBusy(null);
      }
    },
    [client, sessionId, updateInboxDelivery],
  );

  const cancelInboxItem = useCallback(
    async (id: string): Promise<boolean> => {
      if (!sessionId) return false;
      setInboxBusy(id);
      try {
        await client.inbox.cancel({ sessionID: sessionId, inboxID: id });
        removeInboxItem(id);
        setInboxError(null);
        return true;
      } catch (err) {
        setInboxError(errorTextOr(err));
        return false;
      } finally {
        setInboxBusy(null);
      }
    },
    [client, sessionId, removeInboxItem],
  );

  return {
    inbox,
    inboxBusy,
    inboxError,
    hasInboxItem,
    upsertInboxItem,
    removeInboxItem,
    updateInboxDelivery,
    changeInboxDelivery,
    cancelInboxItem,
  };
}
