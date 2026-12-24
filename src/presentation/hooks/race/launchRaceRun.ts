/**
 * Lanzamiento de una corrida de carrera: prepara su worktree (si toca), crea
 * la sesión, la arranca y envía el prompt. Si la corrida se descarta a mitad,
 * libera la sesión/worktree huérfanos.
 */
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { errorText } from "../../../domain/shared";
import {
  failRun,
  prepareRun,
  startRun,
  worktreeRunName,
  type Race,
  type RaceRun,
} from "../../../domain/race/races";

type Deps = {
  client: ChatServer;
  baseDirectory: string;
  raceRef: { current: Race | null };
  update: (change: (current: Race) => Race) => void;
};

function runIsActive(deps: Deps, runId: string): boolean {
  const current = deps.raceRef.current?.runs.find((item) => item.id === runId);
  return (
    current?.status === "preparing" ||
    current?.status === "running" ||
    current?.status === "waiting"
  );
}

async function releaseOrphan(
  client: ChatServer,
  projectID: string | null,
  sessionID: string | null,
  directory: string | null,
) {
  if (sessionID) {
    await client.session.remove({ sessionID }).catch(() => undefined);
  }
  if (directory && projectID) {
    await client.worktree.remove({ projectID, directory, force: true }).catch(() => undefined);
  }
}

export async function launchRaceRun(
  deps: Deps,
  created: Race,
  run: RaceRun,
  index: number,
  baseBranch: string | null,
  projectID: string | null,
  parent: string | null,
  agent: string | null,
) {
  const { client, update } = deps;
  let directory = deps.baseDirectory;
  let worktree: string | null = null;
  let sessionID: string | null = null;
  try {
    if (created.useWorktrees && projectID && parent) {
      const result = await client.worktree.create({
        projectID,
        ...(baseBranch ? { branch: baseBranch } : {}),
        directory: parent,
        name: worktreeRunName(created.id, index),
      });
      directory = result.directory;
      worktree = result.directory;
      // La corrida pudo descartarse mientras se creaba el worktree.
      if (!runIsActive(deps, run.id)) {
        await releaseOrphan(client, projectID, null, worktree);
        return;
      }
    }
    update((current) => prepareRun(current, run.id, { directory, worktree }));
    if (!runIsActive(deps, run.id)) {
      await releaseOrphan(client, projectID, null, worktree);
      return;
    }
    const session = await client.session.create({
      location: { directory },
      title: `Arena · ${run.model.name}`,
      agent,
      model: { id: run.model.id, providerID: run.model.providerID },
    });
    sessionID = session.id;
    if (!runIsActive(deps, run.id)) {
      await releaseOrphan(client, projectID, sessionID, worktree);
      return;
    }
    update((current) => startRun(current, run.id, session.id, Date.now()));
    if (!runIsActive(deps, run.id)) {
      await releaseOrphan(client, projectID, sessionID, worktree);
      return;
    }
    await client.session.prompt({ sessionID: session.id, text: created.prompt });
  } catch (err) {
    if (runIsActive(deps, run.id)) {
      update((current) => failRun(current, run.id, errorText(err), Date.now()));
    } else {
      await releaseOrphan(client, projectID, sessionID, worktree);
    }
  }
}
