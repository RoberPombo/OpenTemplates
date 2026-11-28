/**
 * Alta rápida de perfil desde el selector de la cabecera: nombre, modelo y
 * opción de duplicar el perfil activo. El editor completo (agentes, skills,
 * MCPs, comandos, plugins e instrucciones) sigue en Ajustes → Perfiles.
 */
import { useState } from "react";
import type { ProfileManifest } from "../../types";
import { errorText } from "../../domain/shared";
import { quickProfileId } from "../../domain/workspace/wizard";
import { useDialogDismiss } from "../hooks/useDialogDismiss";
import { Button, TextInput } from "./ui";

export type NewProfileInput = {
  manifest: ProfileManifest;
  /** Perfil del que copiar assets e instrucciones; `null` para un alta vacía. */
  duplicateFrom: string | null;
};

type Props = {
  profiles: ProfileManifest[];
  /** Perfil activo, el único que se puede duplicar desde aquí. */
  sourceProfile: ProfileManifest | null;
  /** Sugerencias de modelo; el campo admite cualquier texto libre. */
  modelOptions: string[];
  onSave: (input: NewProfileInput) => Promise<void>;
  /** Abre el editor completo de Ajustes → Perfiles. */
  onOpenAdvanced?: () => void;
  onClose: () => void;
};

export function NewProfileDialog({
  profiles,
  sourceProfile,
  modelOptions,
  onSave,
  onOpenAdvanced,
  onClose,
}: Props) {
  const dismiss = useDialogDismiss(onClose);
  const [name, setName] = useState("");
  const [model, setModel] = useState("");
  const [duplicate, setDuplicate] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const duplicateAvailable = sourceProfile !== null;
  const suggestions = [...new Set(modelOptions.map((item) => item.trim()).filter(Boolean))];

  function toggleDuplicate(next: boolean) {
    setDuplicate(next);
    setError(null);
    if (next && sourceProfile?.model) setModel(sourceProfile.model);
  }

  async function submit() {
    if (busy) return;
    const result = quickProfileId(
      name,
      profiles.map((item) => item.id),
    );
    if ("error" in result) {
      setError(result.error);
      return;
    }
    const trimmedName = name.trim();
    const trimmedModel = model.trim();
    const now = Date.now();
    const base: ProfileManifest =
      duplicate && sourceProfile
        ? {
            ...sourceProfile,
            id: result.id,
            name: trimmedName,
            version: 1,
            createdAt: now,
            updatedAt: now,
          }
        : {
            id: result.id,
            name: trimmedName,
            description: "",
            version: 1,
            agents: [],
            skills: [],
            mcps: [],
            commands: [],
            plugins: [],
            models: [],
            model: null,
            permissions: [],
            createdAt: now,
            updatedAt: now,
          };
    const models = [...new Set([trimmedModel, ...base.models].filter(Boolean))];
    const selectedModel = trimmedModel || base.model || models[0] || null;
    const manifest: ProfileManifest = { ...base, models, model: selectedModel };

    setBusy(true);
    setError(null);
    try {
      await onSave({
        manifest,
        duplicateFrom: duplicate && sourceProfile ? sourceProfile.id : null,
      });
    } catch (err) {
      setError(errorText(err));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div
      className="modal-backdrop"
      role="presentation"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      <dialog
        open
        className="modal new-profile-dialog"
        aria-modal="true"
        aria-labelledby="new-profile-title"
        onKeyDown={dismiss}
      >
        <header className="modal-head">
          <div>
            <h2 id="new-profile-title">Nuevo perfil</h2>
            <p className="muted small-text">
              Elige nombre y modelo. Los agentes, skills y MCPs se ajustan en Ajustes → Perfiles.
            </p>
          </div>
          <button type="button" className="ghost" aria-label="Cerrar" onClick={onClose}>
            ×
          </button>
        </header>

        <div className="modal-body">
          <label className="field" htmlFor="new-profile-name">
            <span>Nombre</span>
            <TextInput
              id="new-profile-name"
              autoFocus
              value={name}
              placeholder="Backend, revisión, observabilidad…"
              onChange={(event) => setName(event.target.value)}
            />
          </label>

          <label className="field" htmlFor="new-profile-model">
            <span>Modelo (opcional)</span>
            <TextInput
              id="new-profile-model"
              list="new-profile-models"
              value={model}
              placeholder="anthropic/claude-sonnet-5-5"
              onChange={(event) => setModel(event.target.value)}
            />
          </label>
          <datalist id="new-profile-models">
            {suggestions.map((item) => (
              <option key={item} value={item}>
                {item}
              </option>
            ))}
          </datalist>

          <label className={`check ${duplicate ? "on" : ""}`} htmlFor="new-profile-duplicate">
            <input
              id="new-profile-duplicate"
              type="checkbox"
              aria-label="Duplicar el perfil actual"
              checked={duplicate}
              disabled={!duplicateAvailable}
              onChange={(event) => toggleDuplicate(event.target.checked)}
            />
            <span className="check-main">
              <span className="check-title" id="new-profile-duplicate-title">
                {sourceProfile ? `Duplicar «${sourceProfile.name}»` : "Duplicar el perfil actual"}
              </span>
              <span className="check-sub">
                {duplicateAvailable
                  ? "Copia agentes, skills, MCPs, comandos, plugins, modelos, permisos e instrucciones."
                  : "No hay un perfil activo que duplicar."}
              </span>
            </span>
          </label>

          {error && (
            <p className="inline-error" role="alert">
              {error}
            </p>
          )}
        </div>

        <footer className="modal-foot">
          {onOpenAdvanced && (
            <Button className="modal-advanced" onClick={onOpenAdvanced}>
              Más opciones en Ajustes
            </Button>
          )}
          <Button onClick={onClose}>Cancelar</Button>
          <Button variant="primary" disabled={busy || !name.trim()} onClick={() => void submit()}>
            {busy ? "Guardando…" : "Crear y usar"}
          </Button>
        </footer>
      </dialog>
    </div>
  );
}
