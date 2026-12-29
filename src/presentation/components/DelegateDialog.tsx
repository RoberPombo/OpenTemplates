/**
 * Diálogo para delegar una tarea acotada a una sesión hija: agente y modelo
 * destino, tarea, contexto y criterio de aceptación obligatorios, y
 * presupuesto opcional. La hija comparte worktree y ficheros con la padre.
 */
import { useMemo, useState } from "react";
import type { ModelPolicy } from "../../types";
import {
  groupModelsByProvider,
  type AgentOption,
  type ModelOption,
} from "../../domain/chat/selection";
import { resolveAgentPolicyModel } from "../../domain/models/policy";
import { MAX_DELEGATION_DEPTH } from "../../domain/delegation/delegation";
import { errorTextOr } from "../../domain/shared";
import { ModelInfoCard } from "./ModelInfoCard";
import type { SelectOptionGroup } from "./ui/Select";
import { AsyncSearchableSelect, Button, Select } from "./ui";
import { Modal } from "./ui/Modal";

export type DelegationDraft = {
  task: string;
  context: string | null;
  acceptance: string;
  agentId: string | null;
  modelKey: string | null;
  budgetUsd: number | null;
};

type Props = {
  models: ModelOption[];
  agents: AgentOption[];
  modelPolicy?: ModelPolicy | null;
  initialModelKey: string;
  initialAgentId: string;
  /** Profundidad de la sesión actual; la hija tendrá `depth + 1`. */
  depth: number;
  maxDepth?: number;
  onConfirm: (draft: DelegationDraft) => Promise<void>;
  onClose: () => void;
};

export const DEFAULT_ACCEPTANCE =
  "Cambios implementados y verificados con pruebas; sin regresiones en los tests existentes.";

export function DelegateDialog({
  models,
  agents,
  modelPolicy,
  initialModelKey,
  initialAgentId,
  depth,
  maxDepth = MAX_DELEGATION_DEPTH,
  onConfirm,
  onClose,
}: Props) {
  const [modelKey, setModelKey] = useState(initialModelKey);
  const [agentId, setAgentId] = useState(initialAgentId);
  const [task, setTask] = useState("");
  const [context, setContext] = useState("");
  const [acceptance, setAcceptance] = useState(DEFAULT_ACCEPTANCE);
  const [budget, setBudget] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const modelOptions = useMemo<SelectOptionGroup[]>(
    () =>
      groupModelsByProvider(models).map(([provider, list]) => ({
        label: provider,
        options: list.map((model) => ({
          value: model.key,
          label: model.name,
          description: `${model.providerID} · ${model.id}`,
          searchText: `${model.providerID} ${model.id}`,
          tooltip: model.details ? <ModelInfoCard details={model.details} /> : undefined,
        })),
      })),
    [models],
  );
  const agentOptions = useMemo(
    () => agents.map((agent) => ({ value: agent.id, label: agent.name })),
    [agents],
  );
  const nextDepth = depth + 1;

  function chooseAgent(nextAgent: string) {
    setAgentId(nextAgent);
    const policyModel = resolveAgentPolicyModel(modelPolicy, nextAgent);
    if (policyModel && models.some((model) => model.key === policyModel)) {
      setModelKey(policyModel);
    }
  }

  async function submit() {
    if (busy) return;
    const trimmedTask = task.trim();
    const trimmedAcceptance = acceptance.trim();
    if (!trimmedTask) {
      setError("La tarea es obligatoria.");
      return;
    }
    if (!trimmedAcceptance) {
      setError("El criterio de aceptación es obligatorio.");
      return;
    }
    if (modelKey && !models.some((model) => model.key === modelKey)) {
      setError("El modelo destino no está disponible.");
      return;
    }
    if (!modelKey) {
      setError("Elige un modelo destino.");
      return;
    }
    if (agentId && !agents.some((agent) => agent.id === agentId)) {
      setError("El agente destino no está disponible.");
      return;
    }
    let budgetUsd: number | null = null;
    if (budget.trim()) {
      const parsed = Number(budget.trim());
      if (!Number.isFinite(parsed) || parsed <= 0) {
        setError("El presupuesto debe ser un número mayor que 0.");
        return;
      }
      budgetUsd = parsed;
    }
    setError(null);
    setBusy(true);
    try {
      await onConfirm({
        task: trimmedTask,
        context: context.trim() || null,
        acceptance: trimmedAcceptance,
        agentId: agentId || null,
        modelKey,
        budgetUsd,
      });
      onClose();
    } catch (err) {
      setError(errorTextOr(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title="Delegar tarea"
      description="La sesión hija trabaja en el mismo worktree y contexto, con un contrato explícito y límites de profundidad y presupuesto."
      titleId="delegate-title"
      className="delegate-dialog"
      bodyClassName="delegate-body"
      onClose={onClose}
      dismissible={!busy}
      closeDisabled={busy}
      footer={
        <>
          <span className="muted small-text">
            Nivel de delegación {nextDepth} de {maxDepth}. Comparte worktree y ficheros con esta
            sesión.
          </span>
          <span className="row">
            <Button onClick={onClose} disabled={busy}>
              Cancelar
            </Button>
            <Button variant="primary" onClick={() => void submit()} disabled={busy}>
              Delegar tarea
            </Button>
          </span>
        </>
      }
    >
      <div className="delegate-fields">
        <div className="field">
          <span>Agente destino</span>
          <Select
            aria-label="Agente destino"
            value={agentId}
            options={agentOptions}
            placeholder={agents.length === 0 ? "Cargando agentes…" : "Elige agente…"}
            disabled={agents.length === 0 || busy}
            onValueChange={chooseAgent}
          />
        </div>
        <div className="field">
          <span>Modelo destino</span>
          <AsyncSearchableSelect
            aria-label="Modelo destino"
            value={modelKey}
            options={modelOptions}
            placeholder={models.length === 0 ? "Cargando modelos…" : "Buscar modelo…"}
            disabled={models.length === 0 || busy}
            onValueChange={setModelKey}
          />
        </div>
      </div>
      <div className="callout delegate-warning">
        La sesión hija corre en el mismo worktree y contexto que esta sesión y comparte ficheros:
        los cambios que haga son visibles aquí y viceversa.
      </div>
      <label className="field" htmlFor="delegate-task">
        <span>Tarea</span>
        <textarea
          id="delegate-task"
          className="text-input delegate-textarea"
          rows={3}
          value={task}
          disabled={busy}
          placeholder="Por ejemplo: añade tests para el parser de delegaciones y corrige los casos límite"
          onChange={(event) => setTask(event.target.value)}
        />
      </label>
      <label className="field" htmlFor="delegate-context">
        <span>Contexto (opcional)</span>
        <textarea
          id="delegate-context"
          className="text-input delegate-textarea"
          rows={2}
          value={context}
          disabled={busy}
          placeholder="Ficheros, decisiones previas o restricciones que la hija debe conocer"
          onChange={(event) => setContext(event.target.value)}
        />
      </label>
      <label className="field" htmlFor="delegate-acceptance">
        <span>Criterio de aceptación</span>
        <textarea
          id="delegate-acceptance"
          className="text-input delegate-textarea"
          rows={2}
          value={acceptance}
          disabled={busy}
          onChange={(event) => setAcceptance(event.target.value)}
        />
      </label>
      <label className="field" htmlFor="delegate-budget">
        <span>Presupuesto (USD, opcional)</span>
        <input
          id="delegate-budget"
          type="number"
          min="0"
          step="0.01"
          className="text-input"
          value={budget}
          disabled={busy}
          placeholder="Sin límite"
          onChange={(event) => setBudget(event.target.value)}
        />
      </label>
      {error && (
        <p className="inline-error delegate-error" role="alert">
          {error}
        </p>
      )}
    </Modal>
  );
}
