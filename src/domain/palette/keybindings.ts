/**
 * Atajos de teclado de la app: definición declarativa y resolución pura.
 *
 * `mod` significa Ctrl en Linux/Windows y Cmd en macOS; el formato de la
 * etiqueta recibe la plataforma para no depender de `navigator` en el dominio.
 * Las teclas sin modificador (Escape) nunca se resuelven mientras se escribe,
 * salvo el propio Escape, para no romper el composer ni Enter/Shift+Enter.
 *
 * Los overrides del usuario se guardan por id de acción. Un `null` significa
 * que esa acción se quedó sin atajo (por ejemplo al sustituir un conflicto).
 */

export type Shortcut = {
  key: string;
  mod?: boolean;
  shift?: boolean;
  alt?: boolean;
};

export type Keybinding = {
  id: string;
  label: string;
  /** Sin atajo por defecto: se puede asignar desde Ajustes → Atajos. */
  shortcut?: Shortcut;
};

/** Combinaciones personalizadas por el usuario, indexadas por id de acción. */
export type ShortcutOverrides = Record<string, Shortcut | null>;

export type ShortcutEvent = {
  key: string;
  /** Código físico (KeyboardEvent.code); desambigua teclas según la distribución. */
  code?: string;
  ctrlKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
  altKey?: boolean;
  defaultPrevented?: boolean;
};

export type ShortcutContext = {
  /** La paleta abierta gestiona sus propias teclas. */
  paletteOpen?: boolean;
  /** El foco está en el textarea del composer. */
  inComposer?: boolean;
  /** El foco está en cualquier campo editable. */
  inEditable?: boolean;
};

/** Set mínimo y coherente con la UI; el orden es el de la página de atajos. */
export const KEYBINDINGS: readonly Keybinding[] = [
  { id: "palette.open", label: "Abrir la paleta de comandos", shortcut: { key: "k", mod: true } },
  { id: "session.new", label: "Nueva sesión en el workspace", shortcut: { key: "n", mod: true } },
  { id: "session.stop", label: "Parar el turno en curso", shortcut: { key: ".", mod: true } },
  { id: "panel.close", label: "Cerrar el panel o dock activo", shortcut: { key: "Escape" } },
  {
    id: "workspace.next",
    label: "Ir al workspace siguiente",
    shortcut: { key: "ArrowRight", mod: true, alt: true },
  },
  {
    id: "workspace.previous",
    label: "Ir al workspace anterior",
    shortcut: { key: "ArrowLeft", mod: true, alt: true },
  },
  { id: "workspace.stop", label: "Parar el workspace activo" },
  { id: "workspace.delete", label: "Eliminar el workspace activo" },
  { id: "panel.terminal", label: "Abrir o cerrar el terminal", shortcut: { key: "`", mod: true } },
  {
    id: "panel.diff",
    label: "Abrir el panel de diff y cambios",
    shortcut: { key: "d", mod: true, shift: true },
  },
  {
    id: "panel.preview",
    label: "Abrir o cerrar la vista previa de la app",
    shortcut: { key: "v", mod: true, shift: true },
  },
] as const;

const KEYBINDING_IDS = new Set(KEYBINDINGS.map((binding) => binding.id));

/** Teclas que por sí solas no forman una combinación. */
const MODIFIER_KEYS = new Set([
  "Control",
  "Shift",
  "Alt",
  "Meta",
  "AltGraph",
  "CapsLock",
  "NumLock",
  "ScrollLock",
  "Dead",
  "Unidentified",
  "Process",
  "Fn",
]);

/** Atajos que gestiona el sistema o la ventana antes de llegar a la página. */
const RESERVED_SHORTCUTS: readonly { shortcut: Shortcut; reason: string }[] = [
  { shortcut: { key: "q", mod: true }, reason: "cierra la aplicación" },
  { shortcut: { key: "w", mod: true }, reason: "cierra la ventana" },
  { shortcut: { key: "r", mod: true }, reason: "recarga la ventana" },
  { shortcut: { key: "c", mod: true }, reason: "copia en los campos de texto" },
  { shortcut: { key: "v", mod: true }, reason: "pega en los campos de texto" },
  { shortcut: { key: "x", mod: true }, reason: "corta en los campos de texto" },
  { shortcut: { key: "a", mod: true }, reason: "selecciona todo en los campos de texto" },
  { shortcut: { key: "z", mod: true }, reason: "deshace en los campos de texto" },
  { shortcut: { key: "F5" }, reason: "recarga la ventana" },
  { shortcut: { key: "F11" }, reason: "pone la ventana en pantalla completa" },
  { shortcut: { key: "F12" }, reason: "abre las herramientas de desarrollo" },
  { shortcut: { key: "i", mod: true, shift: true }, reason: "abre las herramientas de desarrollo" },
  { shortcut: { key: "F4", alt: true }, reason: "cierra la ventana" },
];

export function shortcutFor(id: string): Shortcut | undefined {
  return KEYBINDINGS.find((binding) => binding.id === id)?.shortcut;
}

function normalizeKey(key: string): string {
  if (key === " ") return "Space";
  if (key.length === 1) return key.toLowerCase();
  if (key === "Esc") return "Escape";
  return key;
}

export function shortcutsEqual(a: Shortcut, b: Shortcut): boolean {
  return (
    normalizeKey(a.key) === normalizeKey(b.key) &&
    Boolean(a.mod) === Boolean(b.mod) &&
    Boolean(a.shift) === Boolean(b.shift) &&
    Boolean(a.alt) === Boolean(b.alt)
  );
}

/**
 * Convierte la pulsación en un atajo, o `null` si solo se pulsaron
 * modificadores. No valida el resultado: `validateShortcut` decide si sirve.
 */
export function captureShortcut(event: ShortcutEvent): Shortcut | null {
  const key = normalizeKey(event.key);
  if (!key || MODIFIER_KEYS.has(key)) return null;
  const shortcut: Shortcut = { key };
  if (event.ctrlKey || event.metaKey) shortcut.mod = true;
  if (event.shiftKey) shortcut.shift = true;
  if (event.altKey) shortcut.alt = true;
  return shortcut;
}

/**
 * Motivo por el que un atajo no sirve, o `null` si es válido.
 * Las teclas sueltas romperían la escritura; Escape es la única excepción.
 */
export function validateShortcut(shortcut: Shortcut): string | null {
  if (MODIFIER_KEYS.has(normalizeKey(shortcut.key))) {
    return "Pulsa una tecla además de los modificadores.";
  }
  if (!shortcut.mod && !shortcut.alt && normalizeKey(shortcut.key) !== "Escape") {
    return "Necesita Ctrl/Cmd o Alt: una tecla suelta rompería la escritura.";
  }
  return null;
}

/** Motivo si el atajo lo gestiona el sistema antes de llegar a la app. */
export function reservedShortcutReason(shortcut: Shortcut): string | null {
  return (
    RESERVED_SHORTCUTS.find((entry) => shortcutsEqual(entry.shortcut, shortcut))?.reason ?? null
  );
}

/** Catálogo con los overrides aplicados y sin las acciones que quedaron sin atajo. */
export function effectiveKeybindings(overrides: ShortcutOverrides = {}): Keybinding[] {
  const bindings: Keybinding[] = [];
  for (const binding of KEYBINDINGS) {
    const override = overrides[binding.id];
    if (override === null) continue;
    const shortcut = override ?? binding.shortcut;
    if (!shortcut) continue;
    bindings.push({ ...binding, shortcut });
  }
  return bindings;
}

/** Atajo efectivo de una acción, o `undefined` si se quedó sin atajo. */
export function effectiveShortcut(
  id: string,
  overrides: ShortcutOverrides = {},
): Shortcut | undefined {
  const override = overrides[id];
  if (override === null) return undefined;
  if (override) return override;
  return shortcutFor(id);
}

/** Acción que ya usa esa combinación, ignorando la que se está editando. */
export function shortcutConflict(
  shortcut: Shortcut,
  id: string,
  overrides: ShortcutOverrides = {},
): Keybinding | null {
  return (
    effectiveKeybindings(overrides).find(
      (binding) =>
        binding.id !== id &&
        binding.shortcut !== undefined &&
        shortcutsEqual(binding.shortcut, shortcut),
    ) ?? null
  );
}

/**
 * ¿La tecla de este evento activa este atajo en este contexto?
 * Los atajos con modificador funcionan con el foco en el composer; las teclas
 * sueltas solo fuera de campos editables (Escape es la excepción).
 */
export function shortcutMatches(
  event: ShortcutEvent,
  shortcut: Shortcut,
  context: ShortcutContext = {},
): boolean {
  if (event.defaultPrevented || context.paletteOpen) return false;
  const mod = Boolean(event.ctrlKey || event.metaKey);
  if (Boolean(shortcut.mod) !== mod) return false;
  if (Boolean(shortcut.shift) !== Boolean(event.shiftKey)) return false;
  if (Boolean(shortcut.alt) !== Boolean(event.altKey)) return false;
  // La tecla de la tilde inversa cambia de carácter según la distribución (en
  // español produce `º`). El atajo se define por la tecla física `Backquote`.
  const keyMatches =
    normalizeKey(event.key) === normalizeKey(shortcut.key) ||
    (shortcut.key === "`" && event.code === "Backquote");
  if (!keyMatches) return false;

  const hasModifier = mod || Boolean(event.altKey) || Boolean(event.shiftKey);
  if (!hasModifier && normalizeKey(event.key) !== "Escape") {
    if (context.inComposer || context.inEditable) return false;
  }
  return true;
}

/** Primer atajo que casa con el evento, o `null`. */
export function resolveShortcut(
  event: ShortcutEvent,
  context: ShortcutContext = {},
  bindings: readonly Keybinding[] = KEYBINDINGS,
): string | null {
  for (const binding of bindings) {
    if (!binding.shortcut) continue;
    if (shortcutMatches(event, binding.shortcut, context)) return binding.id;
  }
  return null;
}

function isMac(platform: string): boolean {
  return /mac|iphone|ipad|darwin/i.test(platform);
}

const KEY_LABELS: Record<string, string> = {
  ArrowRight: "→",
  ArrowLeft: "←",
  ArrowUp: "↑",
  ArrowDown: "↓",
  Escape: "Esc",
  Space: "Espacio",
  Enter: "Enter",
  Tab: "Tab",
  Backspace: "Retroceso",
  Delete: "Supr",
  Home: "Inicio",
  End: "Fin",
  PageUp: "RePág",
  PageDown: "AvPág",
};

/** Etiqueta legible, p. ej. `Cmd+K` en macOS y `Ctrl+K` en el resto. */
export function formatShortcut(shortcut: Shortcut, platform = "linux"): string {
  const mac = isMac(platform);
  const parts: string[] = [];
  if (shortcut.mod) parts.push(mac ? "⌘" : "Ctrl");
  if (shortcut.alt) parts.push(mac ? "⌥" : "Alt");
  if (shortcut.shift) parts.push(mac ? "⇧" : "Shift");
  const key = normalizeKey(shortcut.key);
  parts.push(KEY_LABELS[key] ?? (key.length === 1 ? key.toUpperCase() : key));
  return mac ? parts.join("") : parts.join("+");
}

function parseShortcutValue(value: unknown): Shortcut | null {
  if (!value || typeof value !== "object" || Array.isArray(value)) return null;
  const record = value as Record<string, unknown>;
  if (typeof record.key !== "string" || record.key.length === 0) return null;
  for (const flag of ["mod", "shift", "alt"] as const) {
    if (record[flag] !== undefined && typeof record[flag] !== "boolean") return null;
  }
  const shortcut: Shortcut = { key: normalizeKey(record.key) };
  if (record.mod === true) shortcut.mod = true;
  if (record.shift === true) shortcut.shift = true;
  if (record.alt === true) shortcut.alt = true;
  if (validateShortcut(shortcut)) return null;
  return shortcut;
}

/**
 * Lee la preferencia guardada. Cualquier dato corrupto, id desconocido o
 * combinación prohibida se descarta para volver a los valores por defecto.
 */
export function parseShortcutOverrides(raw: string | null): ShortcutOverrides {
  if (!raw) return {};
  let parsed: unknown;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return {};
  }
  if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
  const overrides: ShortcutOverrides = {};
  for (const [id, value] of Object.entries(parsed as Record<string, unknown>)) {
    if (!KEYBINDING_IDS.has(id)) continue;
    if (value === null) {
      overrides[id] = null;
      continue;
    }
    const shortcut = parseShortcutValue(value);
    if (shortcut) overrides[id] = shortcut;
  }
  return overrides;
}

/** Serializa solo las acciones conocidas y válidas, en el orden del catálogo. */
export function serializeShortcutOverrides(overrides: ShortcutOverrides): string {
  const ordered: ShortcutOverrides = {};
  for (const binding of KEYBINDINGS) {
    if (!Object.prototype.hasOwnProperty.call(overrides, binding.id)) continue;
    const value = overrides[binding.id];
    if (value === null) {
      ordered[binding.id] = null;
      continue;
    }
    const shortcut = parseShortcutValue(value);
    if (shortcut) ordered[binding.id] = shortcut;
  }
  return JSON.stringify(ordered);
}
