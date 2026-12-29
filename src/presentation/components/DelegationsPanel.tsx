/**
 * Panel de delegaciones de la sesión activa: estado, destino, coste y
 * resultado de cada hija, con acceso a ver la sesión, cancelar o reintentar el
 * aviso al padre si quedó sin entregar.
 */
import {
  isDelegationActive,
  type Delegation,
  type DelegationStatus,
} from "../../domain/delegation/delegation";
import { agentLabel, type AgentOption } from "../../domain/chat/selection";
import { formatCost } from "../../domain/chat/usage";
import { Button } from "./ui";

type Props = {
  delegations: Delegation[];
  agents: AgentOption[];
  onOpenSession: (sessionId: string) => void;
  onCancel: (delegationId: string) => void;
  onRetryDelivery?: (delegationId: string) => void;
};

const STATUS_LABELS: Record<DelegationStatus, string> = {
  running: "En curso",
  waiting: "Esperando",
  succeeded: "Completada",
  failed: "Fallida",
  cancelled: "Cancelada",
};

function clipTask(task: string, maxLength = 90): string {
  const normalized = task.replace(/\s+/g, " ").trim();
  if (normalized.length <= maxLength) return normalized;
  return `${normalized.slice(0, maxLength - 1).trimEnd()}…`;
}

export function DelegationsPanel({
  delegations,
  agents,
  onOpenSession,
  onCancel,
  onRetryDelivery,
}: Props) {
  if (delegations.length === 0) return null;
  return (
    <section className="delegations-panel" aria-label="Delegaciones">
      <div className="delegations-head">
        <span>Delegaciones</span>
        <span className="muted small-text">{delegations.length}</span>
      </div>
      <ul className="delegations-list">
        {delegations.map((delegation) => {
          const active = isDelegationActive(delegation);
          const destination = [
            agentLabel(agents, delegation.agentId ?? undefined) || "Agente del workspace",
            delegation.model?.name ?? "Modelo de la sesión",
          ].join(" · ");
          const budgetText =
            delegation.budgetUsd !== null ? ` / ${formatCost(delegation.budgetUsd)}` : "";
          const canRetry =
            Boolean(onRetryDelivery) &&
            !active &&
            !delegation.resultDelivered &&
            delegation.status !== "cancelled";
          return (
            <li key={delegation.id}>
              <article className={`delegation-card ${delegation.status}`}>
                <div className="delegation-card-head">
                  <div className="delegation-title" title={delegation.task}>
                    {clipTask(delegation.task)}
                  </div>
                  <span className={`race-run-status delegation-status ${delegation.status}`}>
                    {STATUS_LABELS[delegation.status]}
                  </span>
                </div>
                <div className="delegation-meta muted small-text">
                  <span>{destination}</span>
                  <span>Nivel {delegation.depth}</span>
                  <span>
                    Coste: {formatCost(delegation.cost)}
                    {budgetText}
                  </span>
                </div>
                {delegation.error && (
                  <p className="delegation-error" role="alert">
                    {delegation.error}
                  </p>
                )}
                {delegation.deliveryError && (
                  <p className="delegation-delivery-error" role="note">
                    {delegation.deliveryError}
                  </p>
                )}
                {delegation.summary && <p className="delegation-summary">{delegation.summary}</p>}
                <div className="delegation-actions">
                  {delegation.childSessionId && (
                    <Button
                      size="small"
                      onClick={() => {
                        if (delegation.childSessionId) onOpenSession(delegation.childSessionId);
                      }}
                    >
                      Ver sesión
                    </Button>
                  )}
                  {active && (
                    <Button size="small" onClick={() => onCancel(delegation.id)}>
                      Cancelar
                    </Button>
                  )}
                  {canRetry && onRetryDelivery && (
                    <Button size="small" onClick={() => onRetryDelivery(delegation.id)}>
                      Reintentar aviso
                    </Button>
                  )}
                </div>
              </article>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
