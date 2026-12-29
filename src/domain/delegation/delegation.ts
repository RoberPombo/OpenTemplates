/**
 * Delegación acotada entre sesiones del mismo workspace: contrato explícito
 * (tarea, contexto y criterio de aceptación), límites de profundidad y
 * delegaciones activas, presupuesto opcional y transiciones de estado.
 *
 * Dominio puro: sin React, sin SDK y sin relojes globales (las fechas entran
 * como parámetros). La persistencia se serializa como lista versionada.
 */
import { isValidModelKey } from "../models/policy";

export const MAX_DELEGATION_DEPTH = 2;
/**
 * Límite de delegaciones activas (running/waiting) **por workspace**: la lista
 * persistida es por workspace y cuenta también las hijas de otras sesiones.
 */
export const MAX_ACTIVE_DELEGATIONS = 3;

/** Clave de metadata de la sesión hija que describe la delegación. */
export const DELEGATION_METADATA_KEY = "opentemplates.delegation";

export type DelegationStatus = "running" | "waiting" | "succeeded" | "failed" | "cancelled";

export type DelegationModel = {
  providerID: string;
  id: string;
  name: string;
};

export type Delegation = {
  id: string;
  parentSessionId: string;
  childSessionId: string | null;
  title: string;
  task: string;
  context: string | null;
  acceptance: string;
  agentId: string | null;
  model: DelegationModel | null;
  depth: number;
  budgetUsd: number | null;
  cost: number;
  status: DelegationStatus;
  summary: string | null;
  /** Error primario de la ejecución (p. ej. presupuesto superado). */
  error: string | null;
  /** Error del aviso al padre, separado del error primario. */
  deliveryError: string | null;
  resultDelivered: boolean;
  createdAt: number;
  updatedAt: number;
  completedAt: number | null;
};

export type CreateDelegationInput = {
  id: string;
  parentSessionId: string;
  task: string;
  context?: string | null;
  acceptance: string;
  agentId?: string | null;
  model?: DelegationModel | null;
  /** Profundidad de la sesión padre; la hija tendrá `parentDepth + 1`. */
  parentDepth: number;
  budgetUsd?: number | null;
  /** Delegaciones del workspace para comprobar el límite de activas. */
  existing?: Delegation[];
  now?: number;
};

export type CreateDelegationResult = { delegation: Delegation } | { error: string };

export const DELEGATION_STATUSES: readonly DelegationStatus[] = [
  "running",
  "waiting",
  "succeeded",
  "failed",
  "cancelled",
];

export function isDelegationStatus(value: unknown): value is DelegationStatus {
  return typeof value === "string" && (DELEGATION_STATUSES as readonly string[]).includes(value);
}

export function isDelegationActive(delegation: Delegation): boolean {
  return delegation.status === "running" || delegation.status === "waiting";
}

export function activeDelegationsOf(delegations: Delegation[]): Delegation[] {
  return delegations.filter(isDelegationActive);
}

function cleanText(value: string | null | undefined): string {
  return typeof value === "string" ? value.trim() : "";
}

/** Título corto de la sesión hija a partir de la tarea. */
export function delegationTitle(task: string, maxLength = 60): string {
  const normalized = cleanText(task).replace(/\s+/g, " ");
  const clipped =
    normalized.length > maxLength ? `${normalized.slice(0, maxLength - 1).trimEnd()}…` : normalized;
  return `Delegación · ${clipped}`;
}

function validModel(model: DelegationModel | null | undefined): DelegationModel | null | "invalid" {
  if (model === null || model === undefined) return null;
  if (typeof model !== "object") return "invalid";
  const providerID = cleanText(model.providerID);
  const id = cleanText(model.id);
  if (!providerID || !id || /\s/.test(providerID) || /\s/.test(id)) return "invalid";
  if (!isValidModelKey(`${providerID}/${id}`)) return "invalid";
  const name = cleanText(model.name) || id;
  return { providerID, id, name };
}

/**
 * Crea una delegación validada. La profundidad es `parentDepth + 1` y no puede
 * superar `MAX_DELEGATION_DEPTH`; el cupo de activas cuenta las delegaciones
 * activas del workspace (`existing`).
 */
export function createDelegation(input: CreateDelegationInput): CreateDelegationResult {
  const id = cleanText(input.id);
  if (!id) return { error: "Falta el identificador de la delegación." };
  const parentSessionId = cleanText(input.parentSessionId);
  if (!parentSessionId) return { error: "La delegación necesita una sesión padre." };
  const task = cleanText(input.task);
  if (!task) return { error: "La tarea es obligatoria." };
  const acceptance = cleanText(input.acceptance);
  if (!acceptance) return { error: "El criterio de aceptación es obligatorio." };
  const context = cleanText(input.context) || null;

  if (!Number.isInteger(input.parentDepth) || input.parentDepth < 0) {
    return { error: "La profundidad de la sesión padre no es válida." };
  }
  const depth = input.parentDepth + 1;
  if (depth > MAX_DELEGATION_DEPTH) {
    return {
      error: `La profundidad máxima de delegación es ${MAX_DELEGATION_DEPTH}.`,
    };
  }

  let budgetUsd: number | null = null;
  if (input.budgetUsd !== undefined && input.budgetUsd !== null) {
    if (
      typeof input.budgetUsd !== "number" ||
      !Number.isFinite(input.budgetUsd) ||
      input.budgetUsd <= 0
    ) {
      return { error: "El presupuesto debe ser un número mayor que 0." };
    }
    budgetUsd = input.budgetUsd;
  }

  const model = validModel(input.model);
  if (model === "invalid") return { error: "El modelo destino no es válido." };

  const existing = input.existing ?? [];
  if (activeDelegationsOf(existing).length >= MAX_ACTIVE_DELEGATIONS) {
    return {
      error: `Ya hay ${MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace.`,
    };
  }

  const now = input.now ?? Date.now();
  return {
    delegation: {
      id,
      parentSessionId,
      childSessionId: null,
      title: delegationTitle(task),
      task,
      context,
      acceptance,
      agentId: cleanText(input.agentId) || null,
      model,
      depth,
      budgetUsd,
      cost: 0,
      status: "running",
      summary: null,
      error: null,
      deliveryError: null,
      resultDelivered: false,
      createdAt: now,
      updatedAt: now,
      completedAt: null,
    },
  };
}

export type DelegationPromptInput = {
  task: string;
  context?: string | null;
  acceptance: string;
  goal?: string | null;
  depth: number;
  maxDepth?: number;
  budgetUsd?: number | null;
  parentTitle?: string | null;
};

/** Prompt estructurado que recibe la sesión hija. */
export function buildDelegationPrompt({
  task,
  context,
  acceptance,
  goal,
  depth,
  maxDepth = MAX_DELEGATION_DEPTH,
  budgetUsd,
  parentTitle,
}: DelegationPromptInput): string {
  const sections = [
    "# Delegación de tarea",
    "Trabajas como sesión hija delegada por otra sesión del mismo workspace. Completa el encargo de forma acotada y sin salirte de su alcance.",
  ];
  const parent = cleanText(parentTitle);
  if (parent) sections.push(`Sesión padre: «${parent}».`);
  const goalText = cleanText(goal);
  if (goalText) sections.push(`## Objetivo de la sesión padre\n${goalText}`);

  sections.push(`## Tarea\n${cleanText(task)}`);
  sections.push(
    `## Contexto\n${cleanText(context) || "Sin contexto adicional. Revisa el estado actual del worktree antes de actuar."}`,
  );
  sections.push(`## Criterio de aceptación\n${cleanText(acceptance)}`);

  const limits = [
    "- Trabaja en el mismo worktree y contexto que la sesión padre: los ficheros y cambios son compartidos.",
    "- No hagas commit ni push salvo que el encargo lo pida explícitamente.",
    `- Profundidad de esta delegación: ${depth} de ${maxDepth}. No superes ese límite.`,
  ];
  if (budgetUsd !== undefined && budgetUsd !== null) {
    limits.push(`- Presupuesto máximo: ${budgetUsd} USD. Si te acercas al límite, resume y para.`);
  }
  sections.push(`## Límites\n${limits.join("\n")}`);
  sections.push(
    "Al terminar, cierra con un resumen breve de los cambios realizados, las pruebas ejecutadas y los bloqueos encontrados.",
  );
  return sections.join("\n\n");
}

/** Mensaje que recibe la sesión padre cuando termina la hija. */
export function buildDelegationResultPrompt(delegation: Delegation): string {
  const model = delegation.model
    ? `${delegation.model.name} (${delegation.model.providerID}/${delegation.model.id})`
    : "sin modelo especificado";
  const agent = delegation.agentId ?? "sin agente especificado";
  const lines = [
    "# Resultado de delegación",
    `La sesión hija ha terminado con estado «${delegation.status}».`,
    `Tarea: ${delegation.task}`,
    `Agente: ${agent} · Modelo: ${model}`,
    `Coste: ${delegation.cost.toFixed(3)} USD`,
    `Sesión hija: ${delegation.childSessionId ?? "sin sesión"}`,
  ];
  if (delegation.summary) lines.push(`## Resumen\n${delegation.summary}`);
  if (delegation.error) lines.push(`## Error\n${delegation.error}`);
  lines.push(
    "Revisa el resultado, continúa con el objetivo si falta algo o integra los cambios si ya están listos. Recuerda que compartís worktree.",
  );
  return lines.join("\n\n");
}

function findById(delegations: Delegation[], id: string): Delegation | null {
  return delegations.find((item) => item.id === id) ?? null;
}

function replaceById(delegations: Delegation[], next: Delegation): Delegation[] {
  const index = delegations.findIndex((item) => item.id === next.id);
  if (index === -1) return delegations;
  const copy = delegations.slice();
  copy[index] = next;
  return copy;
}

/**
 * Aplica una transición de estado. Las delegaciones terminales no se mueven;
 * si el evento no afecta a ninguna hija devuelve la misma referencia.
 */
export function applyDelegationEvent(
  delegations: Delegation[],
  event: { type: string; data?: unknown },
  at: number,
): Delegation[] {
  const data = (event.data ?? {}) as Record<string, unknown>;
  const sessionID = typeof data.sessionID === "string" ? data.sessionID : null;
  if (!sessionID) return delegations;
  const index = delegations.findIndex((item) => item.childSessionId === sessionID);
  if (index === -1) return delegations;
  const current = delegations[index];
  if (!isDelegationActive(current)) return delegations;

  const update = (patch: Partial<Delegation>) => {
    const next: Delegation = { ...current, ...patch, updatedAt: at };
    if (!next.completedAt && !isDelegationActive(next)) next.completedAt = at;
    const copy = delegations.slice();
    copy[index] = next;
    return copy;
  };

  switch (event.type) {
    case "session.execution.started":
      return current.status === "running" ? delegations : update({ status: "running" });
    case "permission.asked":
    case "form.created":
      return current.status === "waiting" ? delegations : update({ status: "waiting" });
    case "permission.replied":
    case "form.replied":
    case "form.cancelled":
      return current.status === "running" ? delegations : update({ status: "running" });
    case "session.idle":
    case "session.execution.succeeded":
      return update({ status: "succeeded", error: null, completedAt: at });
    case "session.execution.failed": {
      const error = data.error as { message?: string; name?: string } | undefined;
      return update({
        status: "failed",
        error: error?.message ?? error?.name ?? "La ejecución falló",
        completedAt: at,
      });
    }
    case "session.execution.interrupted":
      return update({
        status: "failed",
        error: "La ejecución se interrumpió",
        completedAt: at,
      });
    default:
      return delegations;
  }
}

export type FinishDelegationInput = {
  status: "succeeded" | "failed" | "cancelled";
  summary?: string | null;
  error?: string | null;
  cost?: number;
  at: number;
};

/** Cierra una delegación activa con su resultado; no toca terminales. */
export function finishDelegation(
  delegations: Delegation[],
  id: string,
  input: FinishDelegationInput,
): Delegation[] {
  const current = findById(delegations, id);
  if (!current || !isDelegationActive(current)) return delegations;
  const cost =
    typeof input.cost === "number" && Number.isFinite(input.cost) && input.cost >= 0
      ? input.cost
      : current.cost;
  return replaceById(delegations, {
    ...current,
    status: input.status,
    summary: input.summary !== undefined ? input.summary : current.summary,
    error:
      input.error !== undefined ? input.error : input.status === "succeeded" ? null : current.error,
    cost,
    completedAt: input.at,
    updatedAt: input.at,
  });
}

/**
 * Registra el desenlace del aviso al padre. El error primario (`error`) nunca
 * se pisa: el fallo de entrega vive en `deliveryError`, que se limpia al
 * entregar correctamente.
 */
export function setDelegationDelivery(
  delegations: Delegation[],
  id: string,
  input: { delivered: boolean; error?: string | null; at: number },
): Delegation[] {
  const current = findById(delegations, id);
  if (!current) return delegations;
  const next: Delegation = {
    ...current,
    resultDelivered: input.delivered,
    deliveryError: input.delivered ? null : (input.error ?? current.deliveryError ?? null),
    updatedAt: input.at,
  };
  if (
    next.resultDelivered === current.resultDelivered &&
    next.deliveryError === current.deliveryError
  ) {
    return delegations;
  }
  return replaceById(delegations, next);
}

/** Actualiza el coste observado por `session.usage.updated` sin cerrar la hija. */
export function updateDelegationCost(
  delegations: Delegation[],
  childSessionId: string,
  cost: number,
  at: number,
): Delegation[] {
  if (!Number.isFinite(cost) || cost < 0) return delegations;
  const index = delegations.findIndex((item) => item.childSessionId === childSessionId);
  if (index === -1) return delegations;
  const current = delegations[index];
  if (current.cost === cost) return delegations;
  const copy = delegations.slice();
  copy[index] = { ...current, cost, updatedAt: at };
  return copy;
}

/** Adjunta la sesión hija recién creada a la delegación. */
export function attachDelegationChild(
  delegations: Delegation[],
  id: string,
  childSessionId: string,
  at: number,
): Delegation[] {
  const current = findById(delegations, id);
  if (!current) return delegations;
  return replaceById(delegations, { ...current, childSessionId, updatedAt: at });
}

/** Profundidad de una sesión: la de su delegación si es hija, o 0. */
export function delegationDepthForSession(delegations: Delegation[], sessionId: string): number {
  let depth = 0;
  for (const item of delegations) {
    if (item.childSessionId === sessionId && item.depth > depth) depth = item.depth;
  }
  return depth;
}

/** Delegaciones hijas directas de una sesión. */
export function delegationsForParent(delegations: Delegation[], sessionId: string): Delegation[] {
  return delegations.filter((item) => item.parentSessionId === sessionId);
}

/** Delegaciones cuya sesión hija es la indicada. */
export function delegationsForChild(delegations: Delegation[], sessionId: string): Delegation[] {
  return delegations.filter((item) => item.childSessionId === sessionId);
}

/** Hijas directas y descendientes de una sesión (sin duplicados). */
export function delegationsForSessionTree(
  delegations: Delegation[],
  sessionId: string,
): Delegation[] {
  const reachable = new Set<string>([sessionId]);
  const included = new Set<string>();
  let grew = true;
  while (grew) {
    grew = false;
    for (const item of delegations) {
      if (included.has(item.id) || !reachable.has(item.parentSessionId)) continue;
      included.add(item.id);
      reachable.add(item.id);
      if (item.childSessionId) reachable.add(item.childSessionId);
      grew = true;
    }
  }
  return delegations.filter((item) => included.has(item.id));
}

/** Evento de uso del servidor con el coste acumulado del hijo, si es válido. */
export function parseUsageEvent(event: {
  type: string;
  data?: unknown;
}): { sessionID: string; cost: number } | null {
  if (event.type !== "session.usage.updated") return null;
  const data = (event.data ?? {}) as Record<string, unknown>;
  if (typeof data.sessionID !== "string") return null;
  if (typeof data.cost !== "number" || !Number.isFinite(data.cost)) return null;
  return { sessionID: data.sessionID, cost: data.cost };
}

const SERIAL_VERSION = 1;

export function serializeDelegations(delegations: Delegation[]): string {
  return JSON.stringify({ version: SERIAL_VERSION, delegations });
}

function stringOrNull(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function numberOr(value: unknown, fallback: number): number {
  return typeof value === "number" && Number.isFinite(value) ? value : fallback;
}

function normalizeDelegation(value: unknown): Delegation | null {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const item = value as Record<string, unknown>;
  if (
    typeof item.id !== "string" ||
    typeof item.parentSessionId !== "string" ||
    typeof item.task !== "string" ||
    typeof item.acceptance !== "string" ||
    !isDelegationStatus(item.status)
  ) {
    return null;
  }
  const rawModel = item.model;
  let model: DelegationModel | null = null;
  if (rawModel && typeof rawModel === "object" && !Array.isArray(rawModel)) {
    const record = rawModel as Record<string, unknown>;
    const providerID = stringOrNull(record.providerID) ?? "";
    const id = stringOrNull(record.id) ?? "";
    if (providerID && id && isValidModelKey(`${providerID}/${id}`)) {
      model = {
        providerID,
        id,
        name: stringOrNull(record.name) ?? id,
      };
    }
  }
  const rawBudget = item.budgetUsd;
  const budgetUsd =
    typeof rawBudget === "number" && Number.isFinite(rawBudget) && rawBudget > 0 ? rawBudget : null;
  const rawCompleted = item.completedAt;
  const createdAt = numberOr(item.createdAt, 0);
  return {
    id: item.id,
    parentSessionId: item.parentSessionId,
    childSessionId: stringOrNull(item.childSessionId),
    title: stringOrNull(item.title) ?? delegationTitle(item.task),
    task: item.task,
    context: stringOrNull(item.context),
    acceptance: item.acceptance,
    agentId: stringOrNull(item.agentId),
    model,
    depth: Number.isInteger(item.depth) && (item.depth as number) >= 0 ? (item.depth as number) : 1,
    budgetUsd,
    cost: Math.max(0, numberOr(item.cost, 0)),
    status: item.status,
    summary: stringOrNull(item.summary),
    error: stringOrNull(item.error),
    deliveryError: stringOrNull(item.deliveryError),
    resultDelivered: item.resultDelivered === true,
    createdAt,
    updatedAt: numberOr(item.updatedAt, createdAt),
    completedAt:
      typeof rawCompleted === "number" && Number.isFinite(rawCompleted) ? rawCompleted : null,
  };
}

/** Lee la lista persistida; tolera JSON roto o entradas corruptas. */
export function parseDelegations(raw: string | null): Delegation[] {
  if (!raw) return [];
  let payload: unknown;
  try {
    payload = JSON.parse(raw);
  } catch {
    return [];
  }
  const list = Array.isArray(payload)
    ? payload
    : payload &&
        typeof payload === "object" &&
        (payload as Record<string, unknown>).version === SERIAL_VERSION &&
        Array.isArray((payload as Record<string, unknown>).delegations)
      ? ((payload as Record<string, unknown>).delegations as unknown[])
      : null;
  if (!list) return [];
  const result: Delegation[] = [];
  for (const item of list) {
    const normalized = normalizeDelegation(item);
    if (normalized) result.push(normalized);
  }
  return result;
}
