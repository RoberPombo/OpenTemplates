/**
 * Stream de logs de la sesión activa (`experimental.session.log`).
 *
 * Abre el stream con `follow`, lo cancela con `AbortController` al pausar,
 * cambiar de sesión o desmontar, y guarda las líneas en un ring buffer con
 * tope. Ante un error o un cierre natural no reintenta en bucle: la UI ofrece
 * reconectar de forma explícita.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import { appendSessionLog, SESSION_LOG_LIMIT, type SessionLogLine } from "../../domain/chat/logs";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { errorText } from "../../domain/shared";

export type SessionLogsStatus = "idle" | "connecting" | "streaming" | "ended" | "paused" | "error";

type Args = {
  client: ChatServer;
  sessionId: string | null;
  limit?: number;
};

export function useSessionLogs({ client, sessionId, limit = SESSION_LOG_LIMIT }: Args) {
  const [lines, setLines] = useState<SessionLogLine[]>([]);
  const [status, setStatus] = useState<SessionLogsStatus>(sessionId ? "connecting" : "idle");
  const [error, setError] = useState<string | null>(null);
  const [paused, setPaused] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const lastSeqRef = useRef<number | null>(null);
  const controllerRef = useRef<AbortController | null>(null);

  useEffect(() => {
    // Al cambiar de sesión se descarta el buffer anterior; el stream vivo lo
    // aborta el cleanup del efecto siguiente.
    lastSeqRef.current = null;
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de sesión
    setLines([]);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de sesión
    setError(null);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de sesión
    setPaused(false);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar de sesión
    setStatus(sessionId ? "connecting" : "idle");
  }, [sessionId]);

  useEffect(() => {
    if (!sessionId || paused) return;
    const controller = new AbortController();
    controllerRef.current = controller;
    let active = true;

    const run = async () => {
      try {
        for await (const line of client.session.log({
          sessionID: sessionId,
          follow: true,
          signal: controller.signal,
          ...(lastSeqRef.current !== null ? { after: lastSeqRef.current } : {}),
        })) {
          if (!active || controller.signal.aborted) break;
          if (line.seq !== null) lastSeqRef.current = line.seq;
          setLines((previous) => appendSessionLog(previous, line, limit));
          setStatus("streaming");
        }
        if (active && !controller.signal.aborted) setStatus("ended");
      } catch (err) {
        if (!active || controller.signal.aborted) return;
        setError(errorText(err));
        setStatus("error");
      }
    };
    void run();

    return () => {
      active = false;
      controller.abort();
      if (controllerRef.current === controller) controllerRef.current = null;
    };
    // `attempt` no se lee: solo fuerza una reconexión manual al incrementarse.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- attempt fuerza reconexión manual
  }, [attempt, client, limit, paused, sessionId]);

  /** Reabre el stream (reintento manual o tras pausa) desde la última secuencia. */
  const follow = useCallback(() => {
    if (!sessionId) return;
    setError(null);
    setPaused(false);
    setStatus("connecting");
    setAttempt((value) => value + 1);
  }, [sessionId]);

  const pause = useCallback(() => {
    controllerRef.current?.abort();
    setPaused(true);
    setStatus("paused");
  }, []);

  return {
    lines,
    status,
    paused,
    error,
    follow,
    pause,
  };
}
