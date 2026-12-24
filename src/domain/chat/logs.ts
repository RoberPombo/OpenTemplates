/**
 * Líneas legibles del stream `experimental.session.log`.
 *
 * El adaptador estrecha cada `SessionLogItem` a `SessionLogLine`; aquí viven
 * el tipo, la clasificación por nivel, el ring buffer con tope y el formato de
 * hora. Sin React ni SDK: dominio puro.
 */
export type SessionLogLevel = "debug" | "info" | "warn" | "error";

export type SessionLogLine = {
  id: string;
  type: string;
  level: SessionLogLevel;
  message: string;
  /** Marca de tiempo en ms; `null` si el evento no la trae (`log.synced`). */
  at: number | null;
  /** Secuencia durable, usada como cursor `after` al reconectar. */
  seq: number | null;
};

/** Tope de líneas en memoria por sesión para que el buffer no crezca sin fin. */
export const SESSION_LOG_LIMIT = 500;

/** Nivel legible a partir del tipo de evento y de si trae error. */
export function sessionLogLevel(type: string, hasError = false): SessionLogLevel {
  if (type === "session.retry.scheduled" || type.endsWith(".interrupted")) return "warn";
  if (hasError || type.endsWith(".failed") || type.includes(".error")) return "error";
  if (type === "log.synced" || type === "session.viewed") return "debug";
  return "info";
}

/** Añade una línea al final y conserva solo las `limit` más recientes. */
export function appendSessionLog(
  lines: readonly SessionLogLine[],
  line: SessionLogLine,
  limit = SESSION_LOG_LIMIT,
): SessionLogLine[] {
  const max = Math.max(0, Math.floor(limit));
  if (max === 0) return [];
  const next = [...lines, line];
  return next.length > max ? next.slice(next.length - max) : next;
}

/** Última secuencia conocida del buffer, para pedir `after` al reconectar. */
export function lastSessionLogSeq(lines: readonly SessionLogLine[]): number | null {
  for (let index = lines.length - 1; index >= 0; index--) {
    const seq = lines[index]?.seq ?? null;
    if (seq !== null) return seq;
  }
  return null;
}

/** Hora local HH:MM:SS para la línea; `--:--:--` si no hay tiempo válido. */
export function formatSessionLogTime(at: number | null): string {
  if (at === null || !Number.isFinite(at)) return "--:--:--";
  const date = new Date(at);
  if (Number.isNaN(date.getTime())) return "--:--:--";
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}
