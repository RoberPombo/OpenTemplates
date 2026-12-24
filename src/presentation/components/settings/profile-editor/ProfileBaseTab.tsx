/** Pestaña Base del editor de perfiles: nombre, descripción, revisión y Code Mode. */
import type { Dispatch, SetStateAction } from "react";
import type { ProfileManifest } from "../../../../types";

export function ProfileBaseTab({
  draft,
  setDraft,
  codeMode,
  onToggleCodeMode,
}: {
  draft: ProfileManifest;
  setDraft: Dispatch<SetStateAction<ProfileManifest>>;
  codeMode: boolean;
  onToggleCodeMode: (enabled: boolean) => void;
}) {
  return (
    <>
      <div className="form-grid two">
        <label className="field" htmlFor="profile-name">
          <span>Nombre</span>
          <input
            id="profile-name"
            className="text-input"
            autoFocus
            value={draft.name}
            onChange={(event) => setDraft((prev) => ({ ...prev, name: event.target.value }))}
          />
        </label>
        <label className="field" htmlFor="profile-description">
          <span>Descripción</span>
          <input
            id="profile-description"
            className="text-input"
            value={draft.description}
            onChange={(event) => setDraft((prev) => ({ ...prev, description: event.target.value }))}
          />
        </label>
      </div>

      <div className="profile-revision-line">
        <span className="muted">Revisión</span>
        <output className="profile-revision" aria-label="Revisión">
          v{draft.version}
        </output>
        <span className="muted small-text">
          Se calcula al guardar: cada creación o edición ajusta la revisión.
        </span>
      </div>

      <section className="profile-code-mode">
        <div className="section-head">
          <h3>Code Mode</h3>
          <span className="muted">{codeMode ? "activo" : "desactivado"}</span>
        </div>
        <label className={`check ${codeMode ? "on" : ""}`}>
          <input
            type="checkbox"
            checked={codeMode}
            aria-label="Code Mode (execute)"
            onChange={(event) => onToggleCodeMode(event.target.checked)}
          />
          <span className="check-main">
            <span className="check-title">Permitir la herramienta execute</span>
            <span className="check-sub">
              Un paso del modelo encadena y filtra llamadas en JavaScript. Al apagarlo, las tools de
              los MCPs se listan directamente y cada request gasta más tokens.
            </span>
          </span>
        </label>
      </section>
    </>
  );
}
