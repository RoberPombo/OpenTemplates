/**
 * Mensajes enviados que el servidor aún no ha entregado al agente (inbox de
 * `session.inbox.*`). Modelo de la tira pendiente y funciones puras para
 * mantenerla al día con la lista y los eventos. Sin React ni HTTP.
 */

/** Forma en que el servidor entrega un mensaje pendiente (`delivery`). */
export type InboxDelivery = "steer" | "queue";

export type QueuedMessage = {
  id: string;
  text: string;
  delivery: InboxDelivery;
};

export function isInboxDelivery(value: unknown): value is InboxDelivery {
  return value === "steer" || value === "queue";
}

export function inboxDeliveryLabel(delivery: InboxDelivery): string {
  return delivery === "steer" ? "Siguiente paso" : "Tras la respuesta";
}

/** Añade un pendiente o reemplaza el existente por id sin mutar la lista. */
export function upsertQueuedMessage(
  messages: QueuedMessage[],
  message: QueuedMessage,
): QueuedMessage[] {
  const index = messages.findIndex((item) => item.id === message.id);
  if (index === -1) return [...messages, message];
  const next = messages.slice();
  next[index] = message;
  return next;
}

/** Quita un pendiente; devuelve la misma referencia si no estaba. */
export function removeQueuedMessage(messages: QueuedMessage[], id: string): QueuedMessage[] {
  if (!messages.some((item) => item.id === id)) return messages;
  return messages.filter((item) => item.id !== id);
}

/** Cambia la entrega de un pendiente sin tocar el resto; misma ref si no cambia. */
export function setQueuedDelivery(
  messages: QueuedMessage[],
  id: string,
  delivery: InboxDelivery,
): QueuedMessage[] {
  const index = messages.findIndex((item) => item.id === id);
  if (index === -1 || messages[index]?.delivery === delivery) return messages;
  const next = messages.slice();
  next[index] = { ...(messages[index] as QueuedMessage), delivery };
  return next;
}
