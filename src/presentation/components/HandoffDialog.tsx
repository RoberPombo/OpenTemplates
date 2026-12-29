/**
 * Diálogo de handoff manual: elige modelo y agente destino y recoge una nota
 * libre opcional. Confirmar solo está activo si cambia el destino o hay nota.
 */
import { useMemo, useState } from "react";
import type { ModelPolicy } from "../../types";
import {
  groupModelsByProvider,
  type AgentOption,
  type ModelOption,
} from "../../domain/chat/selection";
import { resolveEscalationModel } from "../../domain/models/policy";
import { errorTextOr } from "../../domain/shared";
import { ModelInfoCard } from "./ModelInfoCard";
import type { SelectOptionGroup } from "./ui/Select";
import { AsyncSearchableSelect, Button, Select } from "./ui";
import { Modal } from "./ui/Modal";

type Props = {
  models: ModelOption[];
  agents: AgentOption[];
  modelPolicy?: ModelPolicy | null;
  initialModelKey: string;
  initialAgentId: string;
  onConfirm: (input: { modelKey: string; agentId: string; note: string }) => Promise<void>;
  onClose: () => void;
};

const ESCALATION_NOTE = "Escalada tras fallo o bloqueo del intento anterior.";

export function HandoffDialog({
  models,
  agents,
  modelPolicy,
  initialModelKey,
  initialAgentId,
  onConfirm,
  onClose,
}: Props) {
  const [initial] = useState(() => ({ modelKey: initialModelKey, agentId: initialAgentId }));
  const [modelKey, setModelKey] = useState(initialModelKey);
  const [agentId, setAgentId] = useState(initialAgentId);
  const [note, setNote] = useState("");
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
  const escalationModel = useMemo(() => {
    const key = resolveEscalationModel(modelPolicy, initial.modelKey);
    return key ? (models.find((model) => model.key === key) ?? null) : null;
  }, [initial.modelKey, modelPolicy, models]);
  const changed =
    modelKey !== initial.modelKey || agentId !== initial.agentId || note.trim().length > 0;
  const valid = changed && models.some((model) => model.key === modelKey);

  async function submit() {
    if (!valid || busy) return;
    setBusy(true);
    setError(null);
    try {
      await onConfirm({ modelKey, agentId, note: note.trim() });
      onClose();
    } catch (err) {
      setError(errorTextOr(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <Modal
      title="Handoff de sesión"
      description="La conversación conserva su historial. El destino recibe una nota de traspaso y continúa desde el estado actual."
      titleId="handoff-title"
      className="handoff-dialog"
      bodyClassName="handoff-body"
      onClose={onClose}
      dismissible={!busy}
      closeDisabled={busy}
      footer={
        <>
          <span className="muted small-text">
            El prompt de handoff se enviará como mensaje de usuario.
          </span>
          <span className="row">
            <Button onClick={onClose} disabled={busy}>
              Cancelar
            </Button>
            <Button variant="primary" onClick={() => void submit()} disabled={!valid || busy}>
              Hacer handoff
            </Button>
          </span>
        </>
      }
    >
      <div className="handoff-fields">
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
        <div className="field">
          <span>Agente destino</span>
          <Select
            aria-label="Agente destino"
            value={agentId}
            options={agentOptions}
            placeholder="Cargando agentes…"
            disabled={agents.length === 0 || busy}
            onValueChange={setAgentId}
          />
        </div>
      </div>
      {escalationModel && (
        <div className="row">
          <Button
            size="small"
            disabled={busy}
            onClick={() => {
              setModelKey(escalationModel.key);
              setNote(ESCALATION_NOTE);
            }}
          >
            Escalar a {escalationModel.name}
          </Button>
          <span className="muted small-text">Usa el modelo de escalada del perfil activo.</span>
        </div>
      )}
      <label className="field" htmlFor="handoff-note">
        <span>Nota de handoff (opcional)</span>
        <textarea
          id="handoff-note"
          className="text-input handoff-note"
          rows={4}
          value={note}
          disabled={busy}
          placeholder="Decisiones tomadas, ficheros tocados, pruebas ejecutadas, pendientes…"
          onChange={(event) => setNote(event.target.value)}
        />
      </label>
      {error && (
        <p className="inline-error handoff-error" role="alert">
          {error}
        </p>
      )}
    </Modal>
  );
}
