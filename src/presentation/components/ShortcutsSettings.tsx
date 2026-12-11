/**
 * Página de atajos: lista el catálogo con la combinación efectiva y permite
 * capturar, resolver conflictos y restaurar. La persistencia vive en el hook
 * `useShortcuts`; aquí solo se pinta y se valida con el dominio.
 */
import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import {
  KEYBINDINGS,
  captureShortcut,
  effectiveShortcut,
  formatShortcut,
  reservedShortcutReason,
  shortcutConflict,
  validateShortcut,
  type Shortcut,
  type ShortcutOverrides,
} from "../../domain/palette/keybindings";

type Props = {
  overrides: ShortcutOverrides;
  onAssign: (id: string, shortcut: Shortcut, replacedId?: string) => void;
  onReset: (id: string) => void;
  onResetAll: () => void;
};

function platformName(): string {
  return typeof navigator === "undefined" ? "linux" : navigator.platform || "linux";
}

export function ShortcutsSettings({ overrides, onAssign, onReset, onResetAll }: Props) {
  const platform = platformName();
  const [capturingId, setCapturingId] = useState<string | null>(null);
  const [draft, setDraft] = useState<Shortcut | null>(null);
  const [error, setError] = useState<string | null>(null);
  const captureRef = useRef<HTMLButtonElement | null>(null);

  useEffect(() => {
    if (capturingId) captureRef.current?.focus();
  }, [capturingId]);

  const customized = useMemo(() => new Set(Object.keys(overrides)), [overrides]);
  const conflict = draft && capturingId ? shortcutConflict(draft, capturingId, overrides) : null;
  const reserved = draft ? reservedShortcutReason(draft) : null;

  function startCapture(id: string) {
    setCapturingId(id);
    setDraft(null);
    setError(null);
  }

  function cancelCapture() {
    setCapturingId(null);
    setDraft(null);
    setError(null);
  }

  function choose(shortcut: Shortcut) {
    const validation = validateShortcut(shortcut);
    if (validation) {
      setDraft(null);
      setError(validation);
      return;
    }
    setDraft(shortcut);
    setError(null);
  }

  function handleCaptureKey(event: KeyboardEvent<HTMLButtonElement>) {
    // Tab sigue moviendo el foco para poder llegar a los botones sin ratón.
    if (event.key === "Tab" && !event.ctrlKey && !event.metaKey && !event.altKey) return;
    if (
      event.key === "Escape" &&
      !event.ctrlKey &&
      !event.metaKey &&
      !event.altKey &&
      !event.shiftKey
    ) {
      event.preventDefault();
      event.stopPropagation();
      cancelCapture();
      return;
    }
    const captured = captureShortcut({
      key: event.key,
      ctrlKey: event.ctrlKey,
      metaKey: event.metaKey,
      shiftKey: event.shiftKey,
      altKey: event.altKey,
    });
    if (!captured) {
      event.preventDefault();
      return;
    }
    event.preventDefault();
    event.stopPropagation();
    choose(captured);
  }

  function save() {
    if (!capturingId || !draft) return;
    onAssign(capturingId, draft, conflict?.id);
    cancelCapture();
  }

  return (
    <section>
      <div className="section-head">
        <h3>Atajos de teclado</h3>
        <span className="muted">funcionan también en el composer</span>
      </div>
      <p className="muted small-text">
        Los atajos con modificador no interfieren con la escritura. Enter y Shift+Enter siguen
        enviando o saltando de línea en el composer. Las combinaciones necesitan Ctrl/Cmd o Alt;
        Escape es la única tecla que puede usarse sola.
      </p>
      <ul className="shortcut-list">
        {KEYBINDINGS.map((binding) => {
          const shortcut = effectiveShortcut(binding.id, overrides);
          const isCustom = customized.has(binding.id);
          const editing = capturingId === binding.id;
          return (
            <li key={binding.id}>
              <div className="shortcut-row">
                <span className="shortcut-row-main">
                  <span>{binding.label}</span>
                  {isCustom && <span className="shortcut-badge">Personalizado</span>}
                </span>
                <span className="shortcut-row-actions">
                  {shortcut ? (
                    <kbd>{formatShortcut(shortcut, platform)}</kbd>
                  ) : (
                    <span className="shortcut-empty">Sin atajo</span>
                  )}
                  <button type="button" className="ghost" onClick={() => startCapture(binding.id)}>
                    Cambiar
                  </button>
                  {isCustom && (
                    <button
                      type="button"
                      className="ghost"
                      onClick={() => {
                        if (editing) cancelCapture();
                        onReset(binding.id);
                      }}
                    >
                      Restaurar
                    </button>
                  )}
                </span>
              </div>
              {editing && (
                <div className="shortcut-editor">
                  <button
                    ref={captureRef}
                    type="button"
                    className="shortcut-capture"
                    aria-label={`Pulsa la combinación para ${binding.label}`}
                    onKeyDown={handleCaptureKey}
                  >
                    {draft ? formatShortcut(draft, platform) : "Pulsa la combinación…"}
                  </button>
                  <p className="muted small-text">
                    Esc cancela la captura. Los modificadores solos no cuentan.
                  </p>
                  {error && (
                    <div className="shortcut-message error" role="alert">
                      {error}
                    </div>
                  )}
                  {conflict && (
                    <div className="shortcut-message warning">
                      Ya lo usa «{conflict.label}». Si sustituyes, esa acción se queda sin atajo.
                    </div>
                  )}
                  {reserved && (
                    <div className="shortcut-message warning">
                      Reservado por el sistema: {reserved}. Puede que la app no lo reciba.
                    </div>
                  )}
                  <div className="shortcut-editor-actions">
                    <button
                      type="button"
                      className="ghost"
                      onClick={() => choose({ key: "Escape" })}
                    >
                      Asignar Esc
                    </button>
                    <button type="button" className="ghost" onClick={cancelCapture}>
                      Cancelar
                    </button>
                    <button type="button" className="primary" disabled={!draft} onClick={save}>
                      {conflict ? "Sustituir" : "Guardar"}
                    </button>
                  </div>
                </div>
              )}
            </li>
          );
        })}
      </ul>
      <div className="shortcut-footer">
        <p className="muted small-text">
          La preferencia es global para esta instalación y se aplica al momento.
        </p>
        {customized.size > 0 && (
          <button
            type="button"
            className="ghost"
            onClick={() => {
              cancelCapture();
              onResetAll();
            }}
          >
            Restaurar todos
          </button>
        )}
      </div>
    </section>
  );
}
