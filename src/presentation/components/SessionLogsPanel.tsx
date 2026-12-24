/**
 * Visor de logs de la sesión activa: sigue `experimental.session.log` con
 * `follow`, permite pausar/reanudar o reconectar de forma manual, y pinta cada
 * línea con hora, nivel y mensaje legible.
 */
import { useEffect, useRef } from "react";
import { formatSessionLogTime } from "../../domain/chat/logs";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { useSessionLogs, type SessionLogsStatus } from "../hooks/useSessionLogs";
import { Button } from "./ui";

type Props = {
  client: ChatServer;
  sessionId: string | null;
};

const STATUS_LABEL: Record<SessionLogsStatus, string> = {
  idle: "Sin sesión",
  connecting: "Conectando…",
  streaming: "Siguiendo",
  ended: "Stream cerrado",
  paused: "En pausa",
  error: "Error",
};

export function SessionLogsPanel({ client, sessionId }: Props) {
  const { lines, status, paused, error, follow, pause } = useSessionLogs({ client, sessionId });
  const listRef = useRef<HTMLOListElement>(null);
  const detached = status === "error" || status === "ended";

  useEffect(() => {
    if (status !== "streaming" || lines.length === 0) return;
    const list = listRef.current;
    if (list) list.scrollTop = list.scrollHeight;
  }, [lines, status]);

  function onToggle() {
    if (paused || detached) follow();
    else pause();
  }

  return (
    <section className="logs-panel" aria-label="Logs de la sesión">
      <header className="logs-toolbar">
        <span className={`logs-status ${status}`} aria-live="polite">
          {STATUS_LABEL[status]}
        </span>
        <Button size="small" onClick={onToggle} disabled={!sessionId}>
          {paused ? "Seguir" : detached ? "Reconectar" : "Pausar"}
        </Button>
      </header>

      {error && (
        <div className="inline-error logs-error" role="alert">
          {error}
        </div>
      )}

      {!sessionId ? (
        <p className="inspector-empty logs-empty">
          Sin sesión activa. Abre o crea una sesión para ver sus logs.
        </p>
      ) : lines.length === 0 ? (
        <p className="inspector-empty logs-empty">
          {status === "connecting"
            ? "Conectando al stream de logs…"
            : status === "error"
              ? "No se pudieron cargar los logs."
              : "Sin logs todavía."}
        </p>
      ) : (
        <ol className="logs-list" ref={listRef} aria-label="Líneas de log">
          {lines.map((line, index) => (
            <li key={`${line.id}-${index}`} className={`log-line log-${line.level}`}>
              <time className="log-time">{formatSessionLogTime(line.at)}</time>
              <span className="log-level">{line.level}</span>
              <span className="log-message" title={line.type}>
                {line.message}
              </span>
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
