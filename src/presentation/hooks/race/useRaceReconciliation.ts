/**
 * Reconciliación de corridas de una carrera: al volver al workspace y como
 * respaldo del SSE (cada 5 s) consulta el estado real de las sesiones activas.
 */
import { useCallback, useEffect, useRef } from "react";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { failRun, finishRun, type Race, type RaceRun } from "../../../domain/race/races";

type Options = {
  client: ChatServer;
  hasRace: boolean;
  catalogReady: boolean;
  raceRef: { current: Race | null };
  update: (change: (current: Race) => Race) => void;
  loadRunDetails: (run: RaceRun) => Promise<void>;
};

function runIsActive(run: RaceRun): boolean {
  return run.status === "preparing" || run.status === "running" || run.status === "waiting";
}

export function useRaceReconciliation({
  client,
  hasRace,
  catalogReady,
  raceRef,
  update,
  loadRunDetails,
}: Options) {
  const reconcileRun = useCallback(
    async (run: RaceRun) => {
      if (!run.sessionId) return;
      const info = await client.session.get({ sessionID: run.sessionId }).catch(() => null);
      if (!info) return;
      if (info.outcome === "failed") {
        update((value) => failRun(value, run.id, "La ejecución falló", Date.now()));
        return;
      }
      if (info.outcome === "interrupted") {
        update((value) => failRun(value, run.id, "La ejecución se interrumpió", Date.now()));
        return;
      }
      if (info.outcome === "succeeded" || info.idle) {
        update((value) => finishRun(value, run.id, {}, Date.now()));
      }
      void loadRunDetails(run);
    },
    [client, loadRunDetails, update],
  );

  const reconciledRef = useRef(false);
  useEffect(() => {
    if (reconciledRef.current) return;
    const current = raceRef.current;
    if (!current || !catalogReady) return;
    reconciledRef.current = true;
    for (const run of current.runs) {
      if (run.sessionId && runIsActive(run)) void reconcileRun(run);
    }
  }, [catalogReady, raceRef, reconcileRun]);

  // Respaldo si el SSE se corta o no entrega el idle (p. ej. al crear los
  // worktrees de la carrera): reconcilia mientras haya corridas activas.
  useEffect(() => {
    if (!hasRace || !catalogReady) return;
    const timer = setInterval(() => {
      const current = raceRef.current;
      if (!current) return;
      for (const run of current.runs) {
        if (run.sessionId && runIsActive(run)) void reconcileRun(run);
      }
    }, 5_000);
    return () => clearInterval(timer);
  }, [catalogReady, hasRace, raceRef, reconcileRun]);
}
