/**
 * Lista de sesiones de un workspace: modelo de la UI y funciones puras de
 * orden, búsqueda y detección de eventos que la invalidan. Sin React ni HTTP.
 */

/** Clave de metadata con la instantánea del perfil que creó la sesión. */
export const SESSION_PROFILE_METADATA_KEY = "opentemplates.profile";

/** Perfil con el que se creó una sesión; `model` puede ser nulo. */
export type SessionProfile = {
  id: string;
  name: string;
  model: string | null;
};

/** Sesión tal como la consume el panel: título ya resuelto y uso acumulado. */
export type SessionSummary = {
  id: string;
  title: string;
  created: number;
  updated: number;
  cost: number;
  tokens: { input: number; output: number };
  /** Archivada en el servidor: solo aparece en el modo «Archivadas». */
  archived: boolean;
  /** Perfil que creó la sesión; `null` en sesiones antiguas o sin dato. */
  profile: SessionProfile | null;
};

/** Payload del servidor ya estrechado en la frontera (`data/opencodePayloads`). */
export type RawSessionSummary = {
  id: string;
  title?: string;
  cost?: number;
  tokens?: { input?: number; output?: number };
  time?: { created?: number; updated?: number; archived?: number };
  /** Algunos servidores marcan el archivado en nivel superior. */
  archived?: boolean;
  /** Metadata opaca de la sesión; el perfil se lee de aquí. */
  metadata?: unknown;
};

/** Instantánea del perfil para guardar en la metadata de la sesión. */
export function sessionProfile(profile: {
  id: string;
  name: string;
  model?: string | null;
}): SessionProfile | null {
  const id = profile.id.trim();
  const name = profile.name.trim();
  if (!id || !name) return null;
  const model =
    typeof profile.model === "string" && profile.model.trim() ? profile.model.trim() : null;
  return { id, name, model };
}

/** Metadata que se pasa a `session.create`; `undefined` si no hay perfil. */
export function profileMetadata(
  profile: SessionProfile | null | undefined,
): Record<string, unknown> | undefined {
  if (!profile) return undefined;
  return {
    [SESSION_PROFILE_METADATA_KEY]: {
      id: profile.id,
      name: profile.name,
      model: profile.model,
    },
  };
}

/** Lee la instantánea del perfil de la metadata opaca de una sesión. */
export function readSessionProfile(metadata: unknown): SessionProfile | null {
  if (!metadata || typeof metadata !== "object" || Array.isArray(metadata)) return null;
  const value = (metadata as Record<string, unknown>)[SESSION_PROFILE_METADATA_KEY];
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const record = value as Record<string, unknown>;
  const id = typeof record.id === "string" ? record.id.trim() : "";
  const name = typeof record.name === "string" ? record.name.trim() : "";
  if (!id || !name) return null;
  const model = typeof record.model === "string" ? record.model.trim() : "";
  return { id, name, model: model || null };
}

export const UNTITLED_SESSION = "Sesión sin título";

export function toSessionSummaries(raw: RawSessionSummary[]): SessionSummary[] {
  return raw.map((item) => ({
    id: item.id,
    title: item.title?.trim() || UNTITLED_SESSION,
    created: item.time?.created ?? 0,
    updated: item.time?.updated ?? item.time?.created ?? 0,
    cost: item.cost ?? 0,
    tokens: { input: item.tokens?.input ?? 0, output: item.tokens?.output ?? 0 },
    archived: item.archived === true || item.time?.archived !== undefined,
    profile: readSessionProfile(item.metadata),
  }));
}

/** Más reciente primero; las sesiones sin fecha quedan al final. */
export function sortSessionsByRecent(sessions: SessionSummary[]): SessionSummary[] {
  return [...sessions].sort((a, b) => b.updated - a.updated);
}

/** Filtro por título, sin distinguir mayúsculas ni espacios sobrantes. */
export function filterSessions(sessions: SessionSummary[], query: string): SessionSummary[] {
  const needle = query.trim().toLowerCase();
  if (!needle) return sessions;
  return sessions.filter((session) => session.title.toLowerCase().includes(needle));
}

/** Eventos del servidor que pueden cambiar la lista (alta, baja, título, archivado o uso). */
const SESSION_LIST_EVENTS = new Set([
  "session.created",
  "session.deleted",
  "session.renamed",
  "session.moved",
  "session.forked",
  "session.archived",
  "session.unarchived",
  "session.metadata.updated",
]);

/** Eventos de fin de turno: el coste de la sesión ya cambió. */
const SESSION_USAGE_EVENTS = new Set([
  "session.idle",
  "session.execution.succeeded",
  "session.execution.failed",
  "session.execution.interrupted",
]);

export function eventTouchesSessionList(event: { type: string }): boolean {
  return SESSION_LIST_EVENTS.has(event.type) || SESSION_USAGE_EVENTS.has(event.type);
}
