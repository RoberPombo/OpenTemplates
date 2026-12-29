/**
 * Política de modelos por agente y por fase (step). Dominio puro: normaliza,
 * resuelve el modelo de un paso y el de un agente, y propone la escalada.
 * Precedencia del modelo de un paso: step > agente > fallback.
 */
import type { ModelPolicy } from "../../types";
import { parseModelRef } from "../chat/selection";
import { STEP_TYPES, type StepType } from "../features/model";

const STEP_KEYS = new Set<string>(STEP_TYPES);

function cleanModel(raw: unknown): string | null {
  if (typeof raw !== "string") return null;
  const value = raw.trim();
  return parseModelRef(value) ? value : null;
}

function cleanAgentId(raw: string): string | null {
  const id = raw.trim();
  if (
    !id ||
    id === "." ||
    id === ".." ||
    id.includes("/") ||
    id.includes("\\") ||
    id.includes("..") ||
    /\s/.test(id)
  ) {
    return null;
  }
  return id;
}

/**
 * Limpia una política: recorta claves, descarta agentes/pasos inválidos y
 * modelos que no tienen forma `provider/model`. Devuelve `undefined` si no
 * queda ninguna regla para omitirla al guardar.
 */
export function normalizeModelPolicy(raw: ModelPolicy | null | undefined): ModelPolicy | undefined {
  if (!raw) return undefined;
  const agents: Record<string, string> = {};
  for (const [rawId, rawModel] of Object.entries(raw.agents ?? {})) {
    const id = cleanAgentId(rawId);
    const model = cleanModel(rawModel);
    if (id && model) agents[id] = model;
  }
  const steps: Record<string, string> = {};
  for (const [rawStep, rawModel] of Object.entries(raw.steps ?? {})) {
    const step = rawStep.trim();
    const model = cleanModel(rawModel);
    if (STEP_KEYS.has(step) && model) steps[step] = model;
  }
  const escalation = cleanModel(raw.escalation);
  if (Object.keys(agents).length === 0 && Object.keys(steps).length === 0 && !escalation) {
    return undefined;
  }
  const policy: ModelPolicy = {};
  if (Object.keys(agents).length > 0) policy.agents = agents;
  if (Object.keys(steps).length > 0) policy.steps = steps;
  if (escalation) policy.escalation = escalation;
  return policy;
}

/** Clave de modelo `provider/model` válida o `null`. */
export function isValidModelKey(raw: string | null | undefined): raw is string {
  return cleanModel(raw) !== null;
}

/** Modelo de un paso: `steps[tipo]` > `agents[agente]` > fallback. */
export function resolveStepModel(input: {
  policy: ModelPolicy | null | undefined;
  stepType: StepType | string;
  agentId?: string | null;
  fallback?: string | null;
}): string | null {
  const policy = normalizeModelPolicy(input.policy);
  if (STEP_KEYS.has(input.stepType)) {
    const fromStep = policy?.steps?.[input.stepType];
    if (fromStep) return fromStep;
  }
  const agentId = input.agentId?.trim();
  if (agentId) {
    const fromAgent = policy?.agents?.[agentId];
    if (fromAgent) return fromAgent;
  }
  return cleanModel(input.fallback) ?? input.fallback?.trim() ?? null;
}

/** Modelo configurado para un agente de la política, si es válido. */
export function resolveAgentPolicyModel(
  policy: ModelPolicy | null | undefined,
  agentId: string | null | undefined,
): string | null {
  const id = agentId?.trim();
  if (!id) return null;
  return normalizeModelPolicy(policy)?.agents?.[id] ?? null;
}

/** Modelo de escalada si es válido y distinto del modelo actual. */
export function resolveEscalationModel(
  policy: ModelPolicy | null | undefined,
  currentModel: string | null | undefined,
): string | null {
  const escalation = normalizeModelPolicy(policy)?.escalation;
  if (!escalation) return null;
  const current = currentModel?.trim() || null;
  return escalation === current ? null : escalation;
}
