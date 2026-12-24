/**
 * Rebobinado de conversación (`session.revert.*` de opencode 2.6).
 *
 * El servidor marca con `revert.messageID` el corte: los mensajes desde ese
 * mensaje (incluido) quedan fuera de la conversación activa hasta que se
 * confirma el revert con un envío o se restaura con `revert.clear`.
 */
import type { ChatMessage } from "./messages";

export type RevertInfo = { messageID: string };

/**
 * Separa los mensajes visibles de los rebobinados a partir del mensaje marcado.
 * Sin marcador o si el mensaje ya no está, devuelve la lista completa intacta.
 */
export function splitRevertedMessages(
  messages: ChatMessage[],
  revertMessageID: string | null,
): { visible: ChatMessage[]; reverted: ChatMessage[] } {
  if (!revertMessageID) return { visible: messages, reverted: [] };
  const index = messages.findIndex((message) => message.id === revertMessageID);
  if (index === -1) return { visible: messages, reverted: [] };
  return {
    visible: messages.slice(0, index),
    reverted: messages.slice(index),
  };
}
