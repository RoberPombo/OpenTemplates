// @vitest-environment node
import { describe, expect, test } from "vitest";
import { codeModeEnabled, withCodeMode } from "../profiles/codeMode";

describe("Code Mode del perfil", () => {
  test("sin reglas execute está activo", () => {
    expect(codeModeEnabled([])).toBe(true);
    expect(codeModeEnabled([{ action: "edit", resource: "*", effect: "deny" }])).toBe(true);
  });

  test("la regla execute * deny lo apaga", () => {
    expect(codeModeEnabled([{ action: "execute", resource: "*", effect: "deny" }])).toBe(false);
    expect(codeModeEnabled([{ action: "execute", resource: "/tmp/**", effect: "deny" }])).toBe(
      true,
    );
  });

  test("encender y apagar conserva el resto de reglas y no duplica", () => {
    const base = [{ action: "edit", resource: "*", effect: "deny" }];
    const off = withCodeMode(base, false);
    expect(off).toEqual([base[0], { action: "execute", resource: "*", effect: "deny" }]);
    expect(withCodeMode(off, false)).toHaveLength(2);
    expect(withCodeMode(off, true)).toEqual(base);
  });

  test("ignora reglas que no son objetos", () => {
    expect(codeModeEnabled([null, "execute", 42])).toBe(true);
    expect(withCodeMode([null, "execute"], true)).toEqual([null, "execute"]);
  });
});
