/**
 * Suscripción SSE de la carrera: traduce eventos del servidor al estado de la
 * corrida y refresca los detalles cuando una sesión termina o queda inactiva.
 */
import { useEffect, type RefObject } from "react";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { errorText } from "../../../domain/shared";
import { applyRaceEvent, type Race, type RaceRun } from "../../../domain/race/races";

type Options = {
  client: ChatServer;
  hasRace: boolean;
  raceRef: RefObject<Race | null>;
  update: (change: (current: Race) => Race) => void;
  loadRunDetails: (run: RaceRun) => Promise<void>;
  setCatalogError: (message: string | null) => void;
};

export function useRaceStream({
  client,
  hasRace,
  raceRef,
  update,
  loadRunDetails,
  setCatalogError,
}: Options) {
  useEffect(() => {
    if (!hasRace) return;
    const abort = new AbortController();
    let alive = true;
    (async () => {
      try {
        for await (const event of client.event.subscribe({ signal: abort.signal })) {
          if (!alive) break;
          const current = raceRef.current;
          if (!current) continue;
          const data = (event.data ?? {}) as Record<string, unknown>;
          const eventSession = typeof data.sessionID === "string" ? data.sessionID : null;
          const run = eventSession
            ? current.runs.find((item) => item.sessionId === eventSession)
            : null;
          const next = applyRaceEvent(current, event, Date.now());
          if (next !== current) update(() => next);
          if (!run) continue;
          if (
            event.type === "session.idle" ||
            event.type === "session.execution.succeeded" ||
            event.type === "session.execution.failed" ||
            event.type === "session.execution.interrupted"
          ) {
            void loadRunDetails(run);
          }
        }
      } catch (err) {
        if (alive && !abort.signal.aborted) {
          setCatalogError(errorText(err));
        }
      }
    })();
    return () => {
      alive = false;
      abort.abort();
    };
    // Suscripción al stream de la carrera: se reabre cuando cambia el cliente o
    // el contexto de la corrida. El analizador no ve las dependencias dentro de
    // la IIFE async.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- falso positivo con IIFE async
  }, [client, hasRace, loadRunDetails, raceRef, setCatalogError, update]);
}
