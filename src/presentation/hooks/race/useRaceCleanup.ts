/**
 * Limpieza y fusión de corridas de una carrera: cerrar sesiones/worktrees
 * perdedores, intentar fusionar la ganadora, reintentar y descartar corridas.
 */
import { useCallback } from "react";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { GitGateway } from "../../../domain/repositories/GitGateway";
import { errorText } from "../../../domain/shared";
import {
  chooseWinner,
  discardRun,
  markCleaned,
  mergeableWinner,
  raceIsLive,
  recordMerge,
  runsNeedingCleanup,
  type Race,
  type RaceRun,
} from "../../../domain/race/races";

type Options = {
  client: ChatServer;
  git: GitGateway;
  workspace: { projectPath: string };
  projectID: string | null;
  raceRef: { current: Race | null };
  update: (change: (current: Race) => Race) => void;
  commit: (next: Race | null) => void;
  setMerging: (value: boolean) => void;
  setMergeError: (message: string | null) => void;
  setLaunchError: (message: string | null) => void;
};

function missingSession(error: unknown): boolean {
  return /session not found|sesi[oó]n no encontrada/i.test(errorText(error));
}

export function useRaceCleanup({
  client,
  git,
  workspace,
  projectID,
  raceRef,
  update,
  commit,
  setMerging,
  setMergeError,
  setLaunchError,
}: Options) {
  const cleanupRun = useCallback(
    async (run: RaceRun, interrupt: boolean) => {
      const errors: string[] = [];
      if (interrupt && (run.status === "running" || run.status === "waiting") && run.sessionId) {
        await client.session.interrupt({ sessionID: run.sessionId }).catch((err: unknown) => {
          if (!missingSession(err)) errors.push(`interrumpir: ${errorText(err)}`);
        });
      }
      if (run.sessionId) {
        await client.session.remove({ sessionID: run.sessionId }).catch((err: unknown) => {
          // Una sesión que ya no existe (contexto reiniciado) es limpieza
          // idempotente, no un fallo que deba quedar en la tarjeta.
          if (!missingSession(err)) errors.push(`cerrar sesión: ${errorText(err)}`);
        });
      }
      if (run.worktree && projectID) {
        await client.worktree
          .remove({ projectID, directory: run.worktree, force: true })
          .catch((err: unknown) => {
            errors.push(`worktree: ${errorText(err)}`);
          });
      }
      update((current) =>
        markCleaned(current, run.id, errors.length > 0 ? errors.join(" · ") : null, Date.now()),
      );
    },
    [client, projectID, update],
  );

  const attemptMerge = useCallback(
    async (current: Race, run: RaceRun): Promise<Race | null> => {
      if (!run.worktree) return current;
      setMerging(true);
      setMergeError(null);
      try {
        const result = await git.mergeWorktree(workspace.projectPath, run.worktree, run.branch);
        const merged = recordMerge(raceRef.current ?? current, result, Date.now());
        update(() => merged);
        return merged;
      } catch (err) {
        const message = errorText(err);
        const failed = recordMerge(
          raceRef.current ?? current,
          {
            status: "failed",
            files: 0,
            additions: 0,
            deletions: 0,
            conflicts: [],
            message,
          },
          Date.now(),
        );
        update(() => failed);
        setMergeError(message);
        return failed;
      } finally {
        setMerging(false);
      }
    },
    [git, raceRef, setMergeError, setMerging, update, workspace.projectPath],
  );

  const cleanLosers = useCallback(
    async (next: Race) => {
      await Promise.all(runsNeedingCleanup(next).map((run) => cleanupRun(run, true)));
    },
    [cleanupRun],
  );

  const keepWinner = useCallback(
    async (runId: string) => {
      const current = raceRef.current;
      if (!current) return;
      const next = chooseWinner(current, runId, Date.now());
      if (next === current) return;
      update(() => next);
      let settled = next;
      const winner = mergeableWinner(next);
      if (winner) {
        const merged = await attemptMerge(next, winner);
        if (!merged || merged.merge?.status === "conflict" || merged.merge?.status === "failed") {
          return;
        }
        settled = merged;
      }
      await cleanLosers(settled);
    },
    [attemptMerge, cleanLosers, raceRef, update],
  );

  const retryMerge = useCallback(async () => {
    const current = raceRef.current;
    if (!current) return;
    const winner = mergeableWinner(current);
    if (!winner) return;
    const merged = await attemptMerge(current, winner);
    if (!merged || merged.merge?.status === "conflict" || merged.merge?.status === "failed") {
      return;
    }
    await cleanLosers(merged);
  }, [attemptMerge, cleanLosers, raceRef]);

  const discard = useCallback(
    async (runId: string) => {
      const current = raceRef.current;
      if (!current) return;
      const next = discardRun(current, runId, Date.now());
      if (next === current) return;
      update(() => next);
      const run = next.runs.find((item) => item.id === runId);
      if (run) await cleanupRun(run, true);
    },
    [cleanupRun, raceRef, update],
  );

  const clearRace = useCallback(async () => {
    const current = raceRef.current;
    if (!current) return;
    if (raceIsLive(current)) return;
    // Una carrera terminada puede dejar sesiones/worktrees sin limpiar (p. ej.
    // corridas fallidas o recuperadas tras cerrar la app): se liberan antes de
    // olvidarla, salvo la ganadora.
    await Promise.all(runsNeedingCleanup(current).map((run) => cleanupRun(run, false)));
    commit(null);
    setLaunchError(null);
    setMergeError(null);
  }, [cleanupRun, commit, raceRef, setLaunchError, setMergeError]);

  return { keepWinner, retryMerge, discard, clearRace };
}
