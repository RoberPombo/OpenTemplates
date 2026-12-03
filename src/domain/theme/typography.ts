/**
 * Tipografía de la instalación: familias, escala de la interfaz, escala del
 * chat, grosor base y tamaños del terminal y del código. Es una preferencia
 * puramente visual; el dominio resuelve valores válidos y produce las custom
 * properties que aplica la capa de presentación.
 */

export type FontOption = {
  id: string;
  label: string;
  stack: string;
};

export const UI_FONTS: readonly FontOption[] = [
  {
    id: "inter",
    label: "Inter",
    stack: '"Inter", ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif',
  },
  {
    id: "system",
    label: "Sistema",
    stack: 'ui-sans-serif, system-ui, -apple-system, "Segoe UI", sans-serif',
  },
  {
    id: "roboto",
    label: "Roboto",
    stack: '"Roboto", "Inter", ui-sans-serif, system-ui, sans-serif',
  },
  {
    id: "noto",
    label: "Noto Sans",
    stack: '"Noto Sans", ui-sans-serif, system-ui, sans-serif',
  },
  {
    id: "dejavu",
    label: "DejaVu Sans",
    stack: '"DejaVu Sans", ui-sans-serif, system-ui, sans-serif',
  },
  {
    id: "ubuntu",
    label: "Ubuntu",
    stack: '"Ubuntu", ui-sans-serif, system-ui, sans-serif',
  },
];

export const CODE_FONTS: readonly FontOption[] = [
  {
    id: "system",
    label: "Monoespaciada del sistema",
    stack: 'ui-monospace, "SFMono-Regular", Menlo, monospace',
  },
  {
    id: "fira",
    label: "Fira Code",
    stack: '"Fira Code", ui-monospace, "SFMono-Regular", Menlo, monospace',
  },
  {
    id: "jetbrains",
    label: "JetBrains Mono",
    stack: '"JetBrains Mono", ui-monospace, "SFMono-Regular", Menlo, monospace',
  },
  {
    id: "cascadia",
    label: "Cascadia Code",
    stack: '"Cascadia Code", ui-monospace, "SFMono-Regular", Menlo, monospace',
  },
  {
    id: "source-code-pro",
    label: "Source Code Pro",
    stack: '"Source Code Pro", ui-monospace, "SFMono-Regular", Menlo, monospace',
  },
  {
    id: "dejavu-mono",
    label: "DejaVu Sans Mono",
    stack: '"DejaVu Sans Mono", ui-monospace, monospace',
  },
  {
    id: "menlo",
    label: "Menlo",
    stack: 'Menlo, ui-monospace, "SFMono-Regular", monospace',
  },
];

export type TypographyWeight = "normal" | "balanced" | "intense";

export type TypographySettings = {
  uiFont: string;
  codeFont: string;
  /** Escala de la interfaz en porcentaje (100 = tamaño actual). */
  uiScale: number;
  /** Escala extra del chat en porcentaje. */
  chatScale: number;
  uiWeight: TypographyWeight;
  /** Tamaño del terminal en píxeles. */
  terminalSize: number;
  /** Tamaño de bloques de código y diffs en píxeles. */
  codeSize: number;
};

export const DEFAULT_TYPOGRAPHY: TypographySettings = {
  uiFont: "inter",
  codeFont: "system",
  uiScale: 100,
  chatScale: 100,
  uiWeight: "normal",
  terminalSize: 12,
  codeSize: 12,
};

export const TYPOGRAPHY_LIMITS = {
  uiScale: { min: 85, max: 130, step: 5 },
  chatScale: { min: 85, max: 130, step: 5 },
  terminalSize: { min: 10, max: 24, step: 1 },
  codeSize: { min: 10, max: 20, step: 1 },
} as const;

export const TYPOGRAPHY_WEIGHTS: readonly {
  id: TypographyWeight;
  label: string;
  value: number;
}[] = [
  { id: "normal", label: "Normal", value: 400 },
  { id: "balanced", label: "Equilibrado", value: 450 },
  { id: "intense", label: "Intenso", value: 500 },
];

function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, Math.round(value)));
}

function fontById(options: readonly FontOption[], id: unknown, fallback: string): FontOption {
  return (
    options.find((option) => option.id === id) ??
    options.find((o) => o.id === fallback) ??
    options[0]
  );
}

/** Resuelve el JSON guardado, ignorando campos ausentes o inválidos. */
export function resolveTypography(raw: string | null | undefined): TypographySettings {
  let parsed: Partial<Record<keyof TypographySettings, unknown>> = {};
  if (raw) {
    try {
      const value: unknown = JSON.parse(raw);
      if (value && typeof value === "object") parsed = value as typeof parsed;
    } catch {
      // Preferencia corrupta: se usan los valores por defecto.
    }
  }

  const uiFont = fontById(UI_FONTS, parsed.uiFont, DEFAULT_TYPOGRAPHY.uiFont).id;
  const codeFont = fontById(CODE_FONTS, parsed.codeFont, DEFAULT_TYPOGRAPHY.codeFont).id;
  const uiWeight = TYPOGRAPHY_WEIGHTS.some((weight) => weight.id === parsed.uiWeight)
    ? (parsed.uiWeight as TypographyWeight)
    : DEFAULT_TYPOGRAPHY.uiWeight;
  const number = (value: unknown, limits: { min: number; max: number }, fallback: number) =>
    typeof value === "number" && Number.isFinite(value)
      ? clamp(value, limits.min, limits.max)
      : fallback;

  return {
    uiFont,
    codeFont,
    uiScale: number(parsed.uiScale, TYPOGRAPHY_LIMITS.uiScale, DEFAULT_TYPOGRAPHY.uiScale),
    chatScale: number(parsed.chatScale, TYPOGRAPHY_LIMITS.chatScale, DEFAULT_TYPOGRAPHY.chatScale),
    uiWeight,
    terminalSize: number(
      parsed.terminalSize,
      TYPOGRAPHY_LIMITS.terminalSize,
      DEFAULT_TYPOGRAPHY.terminalSize,
    ),
    codeSize: number(parsed.codeSize, TYPOGRAPHY_LIMITS.codeSize, DEFAULT_TYPOGRAPHY.codeSize),
  };
}

/** Custom properties que aplica `applyTypography`. */
export function typographyStyle(settings: TypographySettings): Record<string, string> {
  const uiFont = fontById(UI_FONTS, settings.uiFont, DEFAULT_TYPOGRAPHY.uiFont);
  const codeFont = fontById(CODE_FONTS, settings.codeFont, DEFAULT_TYPOGRAPHY.codeFont);
  const weight =
    TYPOGRAPHY_WEIGHTS.find((item) => item.id === settings.uiWeight) ?? TYPOGRAPHY_WEIGHTS[0];
  return {
    "--font-ui": uiFont.stack,
    "--font-code": codeFont.stack,
    "--ui-font-scale": String(settings.uiScale / 100),
    "--chat-font-scale": String(settings.chatScale / 100),
    "--ui-font-weight": String(weight.value),
    "--terminal-font-size": `${settings.terminalSize}px`,
    "--code-font-size": `${settings.codeSize}px`,
  };
}
