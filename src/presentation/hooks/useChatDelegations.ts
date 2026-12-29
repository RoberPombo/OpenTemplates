/**
 * Delegación acotada entre sesiones del mismo workspace: crea la sesión hija
 * con `parentID`, sigue su ejecución por SSE, hace cumplir profundidad y
 * presupuesto, y devuelve el resultado resumido al padre una sola vez.
 *
 * La lista de delegaciones se persiste por workspace en preferencias. El
 * límite de activas y el de profundidad viven en el dominio.
 */
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { prefKeys, type Preferences } from "../../domain/repositories/Preferences";
import type { ModelPolicy, Workspace } from "../../types";
import type { Goal } from "../../domain/chat/goals";
import type { ModelOption, AgentOption } from "../../domain/chat/selection";
import {
  profileMetadata,
  type SessionProfile,
  type SessionSummary,
} from "../../domain/chat/sessions";
import { runSummaryFromMessages } from "../../domain/chat/summary";
import { resolveAgentPolicyModel } from "../../domain/models/policy";
import { errorTextOr } from "../../domain/shared";
import {
  activeDelegationsOf,
  applyDelegationEvent,
  buildDelegationPrompt,
  buildDelegationResultPrompt,
  createDelegation,
  DELEGATION_METADATA_KEY,
  delegationDepthForSession,
  delegationsForSessionTree,
  finishDelegation,
  isDelegationActive,
  MAX_ACTIVE_DELEGATIONS,
  MAX_DELEGATION_DEPTH,
  parseDelegations,
  parseUsageEvent,
  serializeDelegations,
  setDelegationDelivery,
  updateDelegationCost,
  type Delegation,
} from "../../domain/delegation/delegation";

const RESULT_SUMMARY_LIMIT = 4000;
const TERMINAL_EVENTS = new Set([
  "session.idle",
  "session.execution.succeeded",
  "session.execution.failed",
  "session.execution.interrupted",
]);

export type DelegateRequest = {
  task: string;
  context?: string | null;
  acceptance: string;
  agentId?: string | null;
  modelKey?: string | null;
  budgetUsd?: number | null;
};

type UseChatDelegationsInput = {
  client: ChatServer;
  workspace: Workspace;
  sessionId: string | null;
  profile?: SessionProfile | null;
  modelPolicy?: ModelPolicy | null;
  /** Objetivo vigente de la sesión padre; se incluye en el prompt de la hija. */
  goal?: Goal | null;
  models: ModelOption[];
  agents: AgentOption[];
  sessions?: SessionSummary[];
  busy: boolean;
  revertMessageID: string | null;
  inbox: unknown[];
  preferences: Preferences;
  refreshSessions: () => Promise<void> | void;
};

function newDelegationId(): string {
  return `del-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 6)}`;
}

export function useChatDelegations({
  client,
  workspace,
  sessionId,
  profile,
  modelPolicy,
  goal,
  models,
  agents,
  sessions,
  busy,
  revertMessageID,
  inbox,
  preferences,
  refreshSessions,
}: UseChatDelegationsInput) {
  const storageKey = prefKeys.delegations(workspace.id);
  const [delegations, setDelegations] = useState<Delegation[]>(() =>
    parseDelegations(preferences.get(storageKey)),
  );
  const [delegationError, setDelegationError] = useState<string | null>(null);
  const delegationsRef = useRef<Delegation[]>(delegations);
  const finalizingRef = useRef<Set<string>>(new Set());
  const deliveringRef = useRef<Set<string>>(new Set());
  const initialReconcileIdsRef = useRef<Set<string> | null>(null);
  if (initialReconcileIdsRef.current === null) {
    initialReconcileIdsRef.current = new Set(
      delegations
        .filter((item) => isDelegationActive(item) && item.childSessionId)
        .map((item) => item.id),
    );
  }
  const reconciledRef = useRef<Set<string>>(new Set());

  const commit = useCallback((change: (current: Delegation[]) => Delegation[]) => {
    const current = delegationsRef.current;
    const next = change(current);
    if (next === current) return current;
    delegationsRef.current = next;
    setDelegations(next);
    return next;
  }, []);

  useEffect(() => {
    if (delegations.length > 0) {
      preferences.set(storageKey, serializeDelegations(delegations));
    } else {
      preferences.remove(storageKey);
    }
  }, [delegations, preferences, storageKey]);

  const deliverResult = useCallback(
    async (delegation: Delegation) => {
      const id = delegation.id;
      if (deliveringRef.current.has(id)) return;
      const current = delegationsRef.current.find((item) => item.id === id);
      if (!current || current.resultDelivered) return;
      deliveringRef.current.add(id);
      try {
        await client.session.prompt({
          sessionID: current.parentSessionId,
          text: buildDelegationResultPrompt(current),
          delivery: "queue",
        });
        commit((list) => setDelegationDelivery(list, id, { delivered: true, at: Date.now() }));
      } catch (err) {
        commit((list) =>
          setDelegationDelivery(list, id, {
            delivered: false,
            error: `No se pudo avisar al padre: ${errorTextOr(err)}`,
            at: Date.now(),
          }),
        );
      } finally {
        deliveringRef.current.delete(id);
      }
    },
    [client, commit],
  );

  const completeDelegation = useCallback(
    async (
      id: string,
      result: { failed: boolean; error?: string | null; summary: string | null; cost: number },
    ) => {
      const latest = delegationsRef.current.find((item) => item.id === id);
      if (!latest || !isDelegationActive(latest)) return;
      const finalSummary = result.failed
        ? (result.summary ?? latest.summary)
        : (result.summary ?? "La sesión hija terminó sin texto de resumen.");
      const next = commit((current) =>
        finishDelegation(current, id, {
          status: result.failed ? "failed" : "succeeded",
          summary: finalSummary,
          error: result.failed ? (result.error ?? "La ejecución falló") : null,
          cost: result.cost,
          at: Date.now(),
        }),
      );
      const updated = next.find((item) => item.id === id);
      if (updated && !updated.resultDelivered) await deliverResult(updated);
    },
    [commit, deliverResult],
  );

  const exceedBudget = useCallback(
    async (delegation: Delegation, cost: number) => {
      const childId = delegation.childSessionId;
      if (!childId) return;
      const before = delegationsRef.current.find((item) => item.id === delegation.id);
      if (!before || !isDelegationActive(before)) return;
      const next = commit((current) =>
        finishDelegation(current, delegation.id, {
          status: "failed",
          error: "Presupuesto de delegación superado",
          cost,
          at: Date.now(),
        }),
      );
      const updated = next.find((item) => item.id === delegation.id);
      if (!updated || updated === before) return;
      try {
        await client.session.interrupt({ sessionID: childId });
      } catch {
        // El presupuesto ya quedó marcado como superado.
      }
      if (!updated.resultDelivered) await deliverResult(updated);
    },
    [client, commit, deliverResult],
  );

  const finalizeFromEvent = useCallback(
    async (delegation: Delegation, event: { type: string; data?: unknown }) => {
      const childId = delegation.childSessionId;
      if (!childId) return;
      if (finalizingRef.current.has(delegation.id)) return;
      const active = delegationsRef.current.find((item) => item.id === delegation.id);
      if (!active || !isDelegationActive(active)) return;
      finalizingRef.current.add(delegation.id);
      try {
        const [infoResult, messagesResult] = await Promise.allSettled([
          client.session.get({ sessionID: childId }),
          client.message.list({ sessionID: childId, limit: 10, order: "desc" }),
        ]);
        const info = infoResult.status === "fulfilled" ? infoResult.value : null;
        const summary =
          messagesResult.status === "fulfilled"
            ? runSummaryFromMessages(messagesResult.value.data, RESULT_SUMMARY_LIMIT)
            : null;
        const latest = delegationsRef.current.find((item) => item.id === delegation.id);
        if (!latest || !isDelegationActive(latest)) return;

        const failed =
          event.type === "session.execution.failed" ||
          event.type === "session.execution.interrupted";
        const data = (event.data ?? {}) as Record<string, unknown>;
        const eventError = data.error as { message?: string; name?: string } | undefined;
        const sessionOutcome =
          typeof info?.outcome === "string" && info.outcome && info.outcome !== "failed"
            ? `La ejecución terminó con estado «${info.outcome}».`
            : null;
        let error: string | null = null;
        if (event.type === "session.execution.failed") {
          error = eventError?.message ?? eventError?.name ?? sessionOutcome ?? "La ejecución falló";
        } else if (event.type === "session.execution.interrupted") {
          error = eventError?.message ?? "La ejecución se interrumpió";
        }
        const cost =
          typeof info?.cost === "number" && Number.isFinite(info.cost) ? info.cost : latest.cost;
        await completeDelegation(delegation.id, { failed, error, summary, cost });
      } finally {
        finalizingRef.current.delete(delegation.id);
      }
    },
    [client, completeDelegation],
  );

  /**
   * Reconciliación al montar: si una hija persistida ya terminó mientras la app
   * estaba cerrada (`idle` u `outcome` cerrado), se cierra y se avisa al padre.
   * Las delegaciones creadas en esta montada quedan fuera del conjunto inicial.
   */
  const reconcileDelegation = useCallback(
    async (delegation: Delegation) => {
      const childId = delegation.childSessionId;
      if (!childId) return;
      if (finalizingRef.current.has(delegation.id)) return;
      const active = delegationsRef.current.find((item) => item.id === delegation.id);
      if (!active || !isDelegationActive(active)) return;
      finalizingRef.current.add(delegation.id);
      try {
        const [infoResult, messagesResult] = await Promise.allSettled([
          client.session.get({ sessionID: childId }),
          client.message.list({ sessionID: childId, limit: 10, order: "desc" }),
        ]);
        const info = infoResult.status === "fulfilled" ? infoResult.value : null;
        const outcome =
          typeof info?.outcome === "string" && info.outcome.trim() ? info.outcome.trim() : null;
        const idle = info?.idle === true;
        const outcomeOpen = outcome === null || outcome === "running" || outcome === "pending";
        if (!idle && outcomeOpen) return;

        const successOutcome =
          outcome === "succeeded" ||
          outcome === "success" ||
          outcome === "completed" ||
          outcome === "done";
        let failed = false;
        let error: string | null = null;
        if (outcome === "interrupted") {
          failed = true;
          error = "La ejecución se interrumpió";
        } else if (outcome === "failed") {
          failed = true;
          error = "La ejecución falló";
        } else if (outcome !== null && !outcomeOpen && !successOutcome) {
          failed = true;
          error = `La ejecución terminó con estado «${outcome}».`;
        }

        const summary =
          messagesResult.status === "fulfilled"
            ? runSummaryFromMessages(messagesResult.value.data, RESULT_SUMMARY_LIMIT)
            : null;
        const latest = delegationsRef.current.find((item) => item.id === delegation.id);
        if (!latest || !isDelegationActive(latest)) return;
        const cost =
          typeof info?.cost === "number" && Number.isFinite(info.cost) ? info.cost : latest.cost;
        await completeDelegation(delegation.id, { failed, error, summary, cost });
      } finally {
        finalizingRef.current.delete(delegation.id);
      }
    },
    [client, completeDelegation],
  );

  useEffect(() => {
    const initialIds = initialReconcileIdsRef.current;
    if (!initialIds || initialIds.size === 0) return;
    const pending = delegationsRef.current.filter(
      (item) =>
        initialIds.has(item.id) &&
        !reconciledRef.current.has(item.id) &&
        isDelegationActive(item) &&
        Boolean(item.childSessionId),
    );
    for (const item of pending) {
      reconciledRef.current.add(item.id);
      void reconcileDelegation(item);
    }
  }, [reconcileDelegation]);

  const hasActive = delegations.some(isDelegationActive);

  useEffect(() => {
    if (!hasActive) return;
    const abort = new AbortController();
    let alive = true;
    (async () => {
      try {
        for await (const event of client.event.subscribe({ signal: abort.signal })) {
          if (!alive) break;
          const data = (event.data ?? {}) as Record<string, unknown>;
          const eventSessionId = typeof data.sessionID === "string" ? data.sessionID : null;
          if (!eventSessionId) continue;
          const delegation = delegationsRef.current.find(
            (item) => item.childSessionId === eventSessionId,
          );
          if (!delegation) continue;

          if (event.type === "session.usage.updated") {
            const usage = parseUsageEvent(event);
            if (!usage) continue;
            const at = Date.now();
            commit((current) => updateDelegationCost(current, usage.sessionID, usage.cost, at));
            const latest = delegationsRef.current.find((item) => item.id === delegation.id);
            if (
              latest &&
              isDelegationActive(latest) &&
              latest.budgetUsd !== null &&
              usage.cost > latest.budgetUsd
            ) {
              void exceedBudget(latest, usage.cost);
            }
            continue;
          }

          if (!isDelegationActive(delegation)) continue;
          if (TERMINAL_EVENTS.has(event.type)) {
            void finalizeFromEvent(delegation, event);
            continue;
          }
          const current = delegationsRef.current;
          const next = applyDelegationEvent(current, event, Date.now());
          if (next !== current) commit(() => next);
        }
      } catch (err) {
        if (alive && !abort.signal.aborted) {
          setDelegationError(errorTextOr(err));
        }
      }
    })();
    return () => {
      alive = false;
      abort.abort();
    };
    // Suscripción al stream de delegaciones: se reabre cuando cambia el cliente
    // o aparece/desaparece alguna activa. El analizador no ve las dependencias
    // dentro de la IIFE async.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- falso positivo con IIFE async
  }, [client, commit, exceedBudget, finalizeFromEvent, hasActive]);

  const canDelegateInfo = useMemo(() => {
    const currentDepth = sessionId ? delegationDepthForSession(delegations, sessionId) : 0;
    const activeCount = activeDelegationsOf(delegations).length;
    let reason: string | null = null;
    if (!sessionId) reason = "Abre una sesión para delegar";
    else if (busy) reason = "Espera a que termine el turno para delegar";
    else if (revertMessageID) reason = "Restaura la conversación rebobinada antes de delegar";
    else if (inbox.length > 0) reason = "Resuelve los mensajes pendientes antes de delegar";
    else if (currentDepth >= MAX_DELEGATION_DEPTH) {
      reason = `Se alcanzó la profundidad máxima de delegación (${MAX_DELEGATION_DEPTH})`;
    } else if (activeCount >= MAX_ACTIVE_DELEGATIONS) {
      reason = `Ya hay ${MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace`;
    }
    return { allowed: reason === null, reason, currentDepth };
  }, [busy, delegations, inbox.length, revertMessageID, sessionId]);

  const delegate = useCallback(
    async (input: DelegateRequest) => {
      setDelegationError(null);
      const fail = (message: string, cause?: unknown): never => {
        setDelegationError(message);
        throw cause === undefined ? new Error(message) : new Error(message, { cause });
      };
      if (!sessionId) return fail("No hay una sesión activa para delegar.");
      if (busy) return fail("Espera a que termine el turno actual.");
      if (revertMessageID) {
        return fail("Restaura la conversación rebobinada antes de delegar.");
      }
      if (inbox.length > 0) return fail("Resuelve los mensajes pendientes antes de delegar.");

      let agentId: string | null = null;
      if (input.agentId) {
        const agent = agents.find((item) => item.id === input.agentId);
        if (!agent) return fail("El agente destino no está disponible.");
        agentId = agent.id;
      }
      const requestedModelKey =
        input.modelKey?.trim() || (agentId ? resolveAgentPolicyModel(modelPolicy, agentId) : null);
      const model = requestedModelKey
        ? (models.find((item) => item.key === requestedModelKey) ?? null)
        : null;
      if (requestedModelKey && !model) return fail("El modelo destino no está disponible.");

      const existing = delegationsRef.current;
      const parentDepth = delegationDepthForSession(existing, sessionId);
      const id = newDelegationId();
      const created = createDelegation({
        id,
        parentSessionId: sessionId,
        task: input.task,
        context: input.context ?? null,
        acceptance: input.acceptance,
        agentId,
        model: model ? { providerID: model.providerID, id: model.id, name: model.name } : null,
        parentDepth,
        budgetUsd: input.budgetUsd ?? null,
        existing,
        now: Date.now(),
      });
      if ("error" in created) return fail(created.error);
      const delegation = created.delegation;

      const parentTitle = sessions?.find((item) => item.id === sessionId)?.title ?? null;
      const prompt = buildDelegationPrompt({
        task: delegation.task,
        context: delegation.context,
        acceptance: delegation.acceptance,
        goal: goal?.text,
        depth: delegation.depth,
        maxDepth: MAX_DELEGATION_DEPTH,
        budgetUsd: delegation.budgetUsd,
        parentTitle,
      });
      const metadata: Record<string, unknown> = {
        [DELEGATION_METADATA_KEY]: {
          id: delegation.id,
          parentSessionId: sessionId,
          depth: delegation.depth,
          maxDepth: MAX_DELEGATION_DEPTH,
          budgetUsd: delegation.budgetUsd,
        },
      };
      const profileMeta = profileMetadata(profile);
      if (profileMeta) Object.assign(metadata, profileMeta);

      let childSessionId: string;
      try {
        const session = await client.session.create({
          location: { directory: workspace.projectPath },
          title: delegation.title,
          parentID: sessionId,
          ...(agentId ? { agent: agentId } : {}),
          ...(model ? { model: { id: model.id, providerID: model.providerID } } : {}),
          metadata,
        });
        childSessionId = session.id;
      } catch (err) {
        return fail(errorTextOr(err), err);
      }

      const at = Date.now();
      commit((current) => [
        ...current,
        {
          ...delegation,
          childSessionId,
          updatedAt: at,
        },
      ]);
      try {
        await client.session.prompt({ sessionID: childSessionId, text: prompt });
      } catch (err) {
        await client.session.remove({ sessionID: childSessionId }).catch(() => undefined);
        commit((current) => current.filter((item) => item.id !== delegation.id));
        return fail(errorTextOr(err), err);
      }
      try {
        await refreshSessions();
      } catch {
        // La sesión hija ya existe; un fallo al refrescar la lista no la invalida.
      }
    },
    [
      agents,
      busy,
      client,
      commit,
      goal?.text,
      inbox.length,
      modelPolicy,
      models,
      profile,
      refreshSessions,
      revertMessageID,
      sessionId,
      sessions,
      workspace.projectPath,
    ],
  );

  const cancelDelegation = useCallback(
    async (id: string) => {
      const current = delegationsRef.current.find((item) => item.id === id);
      if (!current || !isDelegationActive(current)) return;
      const at = Date.now();
      commit((list) => finishDelegation(list, id, { status: "cancelled", at }));
      const updated = delegationsRef.current.find((item) => item.id === id);
      if (!updated?.childSessionId) return;
      try {
        await client.session.interrupt({ sessionID: updated.childSessionId });
      } catch (err) {
        const message = errorTextOr(err);
        setDelegationError(message);
        throw new Error(message, { cause: err });
      }
    },
    [client, commit],
  );

  const retryDelivery = useCallback(
    async (id: string) => {
      const current = delegationsRef.current.find((item) => item.id === id);
      if (!current || isDelegationActive(current) || current.resultDelivered) return;
      if (current.status === "cancelled") return;
      await deliverResult(current);
    },
    [deliverResult],
  );

  const sessionDelegations = useMemo(
    () => (sessionId ? delegationsForSessionTree(delegations, sessionId) : []),
    [delegations, sessionId],
  );
  const activeDelegations = useMemo(
    () => sessionDelegations.filter(isDelegationActive),
    [sessionDelegations],
  );

  return {
    delegations: sessionDelegations,
    activeDelegations,
    delegate,
    cancelDelegation,
    retryDelivery,
    canDelegate: canDelegateInfo.allowed,
    delegateBlockReason: canDelegateInfo.reason,
    delegationDepth: canDelegateInfo.currentDepth,
    delegationError,
  };
}
