/**
 * Tipografía de la instalación: familias de interfaz y código, escalas de la
 * interfaz y del chat, grosor base y tamaños del terminal y del código. Cada
 * control se aplica al momento y tiene su propio restablecimiento.
 */
import { useState, type ReactNode } from "react";
import {
  CODE_FONTS,
  TYPOGRAPHY_LIMITS,
  TYPOGRAPHY_WEIGHTS,
  UI_FONTS,
  type FontOption,
  type TypographySettings,
} from "../../domain/theme/typography";
import { useTypography } from "../hooks/useTypography";
import { Button, Select } from "./ui";

function ResetButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <Button
      variant="icon"
      className="typography-reset"
      aria-label={label}
      title={label}
      onClick={onClick}
    >
      <svg viewBox="0 0 16 16" fill="none" aria-hidden="true">
        <path
          d="M13 8a5 5 0 1 1-1.4-3.5M13 3v3h-3"
          stroke="currentColor"
          strokeWidth="1.4"
          strokeLinecap="round"
          strokeLinejoin="round"
        />
      </svg>
    </Button>
  );
}

function FormField({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="typography-field">
      <span className="typography-label">{label}</span>
      <div className="typography-control">{children}</div>
    </div>
  );
}

function FontPicker({
  label,
  value,
  options,
  onChange,
  onReset,
}: {
  label: string;
  value: string;
  options: readonly FontOption[];
  onChange: (value: string) => void;
  onReset: () => void;
}) {
  return (
    <FormField label={label}>
      <Select
        aria-label={label}
        value={value}
        options={options.map((option) => ({ value: option.id, label: option.label }))}
        placeholder={options[0]?.label ?? "Fuente"}
        onValueChange={onChange}
      />
      <ResetButton label={`Restaurar ${label.toLowerCase()}`} onClick={onReset} />
    </FormField>
  );
}

function Stepper({
  label,
  value,
  min,
  max,
  step,
  unit,
  onChange,
  onReset,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  unit: string;
  onChange: (value: number) => void;
  onReset: () => void;
}) {
  // `null` muestra el valor externo; mientras se escribe se conserva el borrador.
  const [draft, setDraft] = useState<string | null>(null);

  const commit = (raw: string) => {
    const parsed = Number(raw);
    onChange(Number.isFinite(parsed) ? Math.min(max, Math.max(min, Math.round(parsed))) : value);
    setDraft(null);
  };
  const move = (delta: number) => {
    setDraft(null);
    onChange(Math.min(max, Math.max(min, value + delta)));
  };

  return (
    <FormField label={label}>
      <div className="number-stepper">
        <Button
          variant="ghost"
          size="small"
          className="stepper-button"
          aria-label={`Bajar ${label.toLowerCase()}`}
          disabled={value <= min}
          onClick={() => move(-step)}
        >
          −
        </Button>
        <input
          className="stepper-input"
          type="number"
          inputMode="numeric"
          aria-label={label}
          min={min}
          max={max}
          step={step}
          value={draft ?? String(value)}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={(event) => commit(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") event.currentTarget.blur();
          }}
        />
        <Button
          variant="ghost"
          size="small"
          className="stepper-button"
          aria-label={`Subir ${label.toLowerCase()}`}
          disabled={value >= max}
          onClick={() => move(step)}
        >
          +
        </Button>
        <span className="stepper-unit">{unit}</span>
      </div>
      <ResetButton label={`Restaurar ${label.toLowerCase()}`} onClick={onReset} />
    </FormField>
  );
}

export function TypographySettings() {
  const { settings, update, reset } = useTypography();
  const set = <K extends keyof TypographySettings>(key: K, value: TypographySettings[K]) =>
    update({ [key]: value } as Partial<TypographySettings>);

  return (
    <section>
      <div className="section-head">
        <h3>Densidad y tipografía</h3>
        <span className="muted">se aplica al momento</span>
      </div>
      <p className="muted small-text">
        Las fuentes disponibles son las instaladas en el sistema; si no existe la elegida, se usa la
        siguiente de la lista. La escala de la interfaz afecta a todo el texto y el chat puede tener
        un tamaño propio.
      </p>

      <div className="typography-grid">
        <FontPicker
          label="Fuente de la interfaz"
          value={settings.uiFont}
          options={UI_FONTS}
          onChange={(value) => set("uiFont", value)}
          onReset={() => reset("uiFont")}
        />
        <FontPicker
          label="Fuente del código"
          value={settings.codeFont}
          options={CODE_FONTS}
          onChange={(value) => set("codeFont", value)}
          onReset={() => reset("codeFont")}
        />

        <Stepper
          label="Tamaño de fuente de la interfaz"
          value={settings.uiScale}
          {...TYPOGRAPHY_LIMITS.uiScale}
          unit="%"
          onChange={(value) => set("uiScale", value)}
          onReset={() => reset("uiScale")}
        />
        <Stepper
          label="Tamaño de fuente del chat"
          value={settings.chatScale}
          {...TYPOGRAPHY_LIMITS.chatScale}
          unit="%"
          onChange={(value) => set("chatScale", value)}
          onReset={() => reset("chatScale")}
        />

        <FormField label="Grosor de fuente de la interfaz">
          <div className="segmented" aria-label="Grosor de fuente de la interfaz">
            {TYPOGRAPHY_WEIGHTS.map((weight) => (
              <button
                key={weight.id}
                type="button"
                className={`segmented-button ${settings.uiWeight === weight.id ? "active" : ""}`}
                aria-pressed={settings.uiWeight === weight.id}
                onClick={() => set("uiWeight", weight.id)}
              >
                {weight.label}
              </button>
            ))}
          </div>
          <ResetButton
            label="Restaurar grosor de fuente de la interfaz"
            onClick={() => reset("uiWeight")}
          />
        </FormField>

        <Stepper
          label="Tamaño de fuente del terminal"
          value={settings.terminalSize}
          {...TYPOGRAPHY_LIMITS.terminalSize}
          unit="px"
          onChange={(value) => set("terminalSize", value)}
          onReset={() => reset("terminalSize")}
        />
        <Stepper
          label="Tamaño de fuente del código"
          value={settings.codeSize}
          {...TYPOGRAPHY_LIMITS.codeSize}
          unit="px"
          onChange={(value) => set("codeSize", value)}
          onReset={() => reset("codeSize")}
        />
      </div>
    </section>
  );
}
