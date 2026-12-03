import { describe, expect, test } from "vitest";
import {
  KEYBINDINGS,
  captureShortcut,
  effectiveKeybindings,
  effectiveShortcut,
  formatShortcut,
  parseShortcutOverrides,
  reservedShortcutReason,
  resolveShortcut,
  serializeShortcutOverrides,
  shortcutConflict,
  shortcutFor,
  shortcutsEqual,
  shortcutMatches,
  validateShortcut,
} from "../palette/keybindings";

const K = { key: "k", ctrlKey: true };
const escape = { key: "Escape" };

describe("resolución de atajos", () => {
  test("la paleta responde a Ctrl+K y Cmd+K", () => {
    expect(resolveShortcut(K)).toBe("palette.open");
    expect(resolveShortcut({ key: "k", metaKey: true })).toBe("palette.open");
  });

  test("las teclas sueltas no disparan atajos", () => {
    expect(resolveShortcut({ key: "k" })).toBeNull();
    expect(resolveShortcut({ key: "d", shiftKey: true })).toBeNull();
  });

  test("funciona con el foco en el composer sin tocar Enter", () => {
    expect(resolveShortcut(K, { inComposer: true, inEditable: true })).toBe("palette.open");
    expect(resolveShortcut({ key: "Enter" }, { inComposer: true })).toBeNull();
    expect(resolveShortcut({ key: "Enter", shiftKey: true }, { inComposer: true })).toBeNull();
    expect(resolveShortcut({ key: "ArrowLeft" }, { inComposer: true })).toBeNull();
  });

  test("Escape cierra el dock activo aunque se esté escribiendo", () => {
    expect(resolveShortcut(escape, { inComposer: true, inEditable: true })).toBe("panel.close");
    expect(resolveShortcut(escape)).toBe("panel.close");
  });

  test("respeta defaultPrevented y los campos editables", () => {
    expect(resolveShortcut({ ...K, defaultPrevented: true })).toBeNull();
    expect(resolveShortcut(escape, { paletteOpen: true })).toBeNull();
  });

  test("cambia de workspace y abre terminal y diff", () => {
    expect(resolveShortcut({ key: "ArrowRight", ctrlKey: true, altKey: true })).toBe(
      "workspace.next",
    );
    expect(resolveShortcut({ key: "ArrowLeft", metaKey: true, altKey: true })).toBe(
      "workspace.previous",
    );
    expect(resolveShortcut({ key: "`", ctrlKey: true })).toBe("panel.terminal");
    // Teclado español: la tecla física Backquote produce `º`; debe valer igual.
    expect(resolveShortcut({ key: "º", code: "Backquote", ctrlKey: true })).toBe("panel.terminal");
    expect(resolveShortcut({ key: "º", code: "Backquote" })).toBeNull();
    expect(
      resolveShortcut({ key: "º", code: "Backquote", ctrlKey: true, shiftKey: true }),
    ).toBeNull();
    expect(resolveShortcut({ key: "d", ctrlKey: true, shiftKey: true })).toBe("panel.diff");
    expect(resolveShortcut({ key: "v", ctrlKey: true, shiftKey: true })).toBe("panel.preview");
  });

  test("parar el turno usa Ctrl+.", () => {
    expect(resolveShortcut({ key: ".", ctrlKey: true })).toBe("session.stop");
    expect(resolveShortcut({ key: ".", ctrlKey: true, shiftKey: true })).toBeNull();
  });

  test("un atajo exige exactamente sus modificadores", () => {
    expect(shortcutMatches({ key: "n", ctrlKey: true }, shortcutFor("session.new")!)).toBe(true);
    expect(
      shortcutMatches({ key: "n", ctrlKey: true, shiftKey: true }, shortcutFor("session.new")!),
    ).toBe(false);
  });

  test("el listado no repite ids", () => {
    const ids = KEYBINDINGS.map((binding) => binding.id);
    expect(new Set(ids).size).toBe(ids.length);
  });
});

describe("etiquetas de atajos", () => {
  test("formatea para Linux y macOS", () => {
    expect(formatShortcut({ key: "k", mod: true }, "Linux")).toBe("Ctrl+K");
    expect(formatShortcut({ key: "k", mod: true }, "MacIntel")).toBe("⌘K");
    expect(formatShortcut({ key: "ArrowRight", mod: true, alt: true }, "Linux")).toBe("Ctrl+Alt+→");
    expect(formatShortcut({ key: "Escape" }, "Linux")).toBe("Esc");
  });

  test("etiqueta teclas especiales y normaliza el espacio", () => {
    expect(formatShortcut({ key: " ", mod: true }, "Linux")).toBe("Ctrl+Espacio");
    expect(formatShortcut({ key: "Space", mod: true }, "Linux")).toBe("Ctrl+Espacio");
    expect(formatShortcut({ key: "Enter", mod: true }, "Linux")).toBe("Ctrl+Enter");
  });
});

describe("overrides de atajos", () => {
  const overrides = {
    "session.new": { key: "j", mod: true },
    "panel.close": null,
  };

  test("aplica combinaciones y desasigna acciones", () => {
    const bindings = effectiveKeybindings(overrides);

    expect(bindings.find((binding) => binding.id === "session.new")?.shortcut).toEqual({
      key: "j",
      mod: true,
    });
    expect(bindings.find((binding) => binding.id === "panel.close")).toBeUndefined();
    expect(effectiveShortcut("palette.open", overrides)).toEqual({ key: "k", mod: true });
    expect(effectiveShortcut("panel.close", overrides)).toBeUndefined();
    expect(shortcutsEqual({ key: "J", mod: true }, { key: "j", mod: true })).toBe(true);
  });

  test("el teclado resuelve la combinación efectiva", () => {
    const bindings = effectiveKeybindings(overrides);

    expect(resolveShortcut({ key: "j", ctrlKey: true }, {}, bindings)).toBe("session.new");
    expect(resolveShortcut({ key: "n", ctrlKey: true }, {}, bindings)).toBeNull();
    expect(resolveShortcut({ key: "Escape" }, {}, bindings)).toBeNull();
  });

  test("ignora ids desconocidos y conserva el orden del catálogo", () => {
    const bindings = effectiveKeybindings({ "no.existe": { key: "x", mod: true } });
    const assigned = KEYBINDINGS.filter((binding) => binding.shortcut !== undefined);

    expect(bindings).toHaveLength(assigned.length);
    expect(bindings.map((binding) => binding.id)).toEqual(assigned.map((binding) => binding.id));
  });
});

describe("conflictos de atajos", () => {
  test("detecta la acción que ya usa la combinación", () => {
    expect(shortcutConflict({ key: "n", mod: true }, "palette.open")?.id).toBe("session.new");
    expect(shortcutConflict({ key: "k", mod: true }, "palette.open")).toBeNull();
    expect(shortcutConflict({ key: "k", mod: true, shift: true }, "session.new")).toBeNull();
  });

  test("respeta las acciones que se quedaron sin atajo", () => {
    expect(
      shortcutConflict({ key: "k", mod: true }, "session.new", { "palette.open": null }),
    ).toBeNull();
  });
});

describe("captura y validación", () => {
  test("los modificadores solos no forman una combinación", () => {
    expect(captureShortcut({ key: "Control", ctrlKey: true })).toBeNull();
    expect(captureShortcut({ key: "Shift", shiftKey: true })).toBeNull();
    expect(captureShortcut({ key: "Meta", metaKey: true })).toBeNull();
  });

  test("normaliza la tecla capturada", () => {
    expect(captureShortcut({ key: "K", ctrlKey: true, shiftKey: true })).toEqual({
      key: "k",
      mod: true,
      shift: true,
    });
    expect(captureShortcut({ key: " " })).toEqual({ key: "Space" });
    expect(captureShortcut({ key: "Esc" })).toEqual({ key: "Escape" });
  });

  test("rechaza lo que rompería la escritura", () => {
    expect(validateShortcut({ key: "j" })).toMatch(/Ctrl/);
    expect(validateShortcut({ key: "J", shift: true })).not.toBeNull();
    expect(validateShortcut({ key: "Control", mod: true })).not.toBeNull();
    expect(validateShortcut({ key: "Escape" })).toBeNull();
    expect(validateShortcut({ key: "k", mod: true })).toBeNull();
    expect(validateShortcut({ key: "k", alt: true })).toBeNull();
  });

  test("avisa de los atajos que gestiona el sistema", () => {
    expect(reservedShortcutReason({ key: "w", mod: true })).toMatch(/ventana/);
    expect(reservedShortcutReason({ key: "c", mod: true })).toMatch(/copia/);
    expect(reservedShortcutReason({ key: "k", mod: true })).toBeNull();
    expect(reservedShortcutReason({ key: "Escape" })).toBeNull();
  });
});

describe("persistencia de overrides", () => {
  test("serializa y parsea sin perder información", () => {
    const overrides = {
      "session.new": { key: "j", mod: true },
      "panel.close": null,
      "panel.preview": { key: "p", mod: true, shift: true },
    };

    expect(parseShortcutOverrides(serializeShortcutOverrides(overrides))).toEqual(overrides);
  });

  test("serializa en el orden del catálogo y omite lo desconocido", () => {
    const raw = serializeShortcutOverrides({
      "panel.preview": { key: "p", mod: true },
      "palette.open": null,
      "no.existe": { key: "x", mod: true },
    });

    expect(Object.keys(JSON.parse(raw))).toEqual(["palette.open", "panel.preview"]);
  });

  test("degrada a los valores por defecto con datos corruptos", () => {
    expect(parseShortcutOverrides(null)).toEqual({});
    expect(parseShortcutOverrides("{")).toEqual({});
    expect(parseShortcutOverrides("[]")).toEqual({});
    expect(parseShortcutOverrides('{"no.existe":{"key":"x","mod":true}}')).toEqual({});
    expect(parseShortcutOverrides('{"session.new":{"key":"j"}}')).toEqual({});
    expect(parseShortcutOverrides('{"session.new":{"key":"j","mod":"si"}}')).toEqual({});
    expect(parseShortcutOverrides('{"session.new":{"key":"Control","mod":true}}')).toEqual({});
  });

  test("conserva las acciones sin atajo", () => {
    expect(parseShortcutOverrides('{"panel.close":null}')).toEqual({ "panel.close": null });
  });
});
