/**
 * Resumen legible a partir de mensajes crudos del servidor: primer mensaje del
 * asistente con texto, recortado. Lo comparten la arena y las delegaciones.
 */
import type { RawSessionMessage } from "./messages";

export function runSummaryFromMessages(
  messages: RawSessionMessage[],
  maxLength = 240,
): string | null {
  for (const message of messages) {
    if (message.type !== "assistant") continue;
    const text = (message.content ?? [])
      .filter((part) => part.type === "text")
      .map((part) => part.text ?? "")
      .join("\n\n")
      .replace(/[ \t]+\n/g, "\n")
      .trim();
    if (!text) continue;
    return text.length > maxLength ? `${text.slice(0, maxLength - 1).trimEnd()}…` : text;
  }
  return null;
}
