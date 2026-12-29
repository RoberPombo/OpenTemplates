import { describe, expect, test } from "vitest";
import { buildHandoffPrompt } from "../chat/handoff";

describe("handoff — prompt de traspaso", () => {
  test("incluye destino, objetivo y nota como secciones legibles", () => {
    const prompt = buildHandoffPrompt({
      targetModel: "GPT",
      targetAgent: "Plan",
      goal: "deja los tests en verde",
      note: "  Decisiones: reutiliza el gateway.\nPendiente: revisar el lint.  ",
    });
    expect(prompt).toContain("# Handoff de sesión");
    expect(prompt).toContain("modelo «GPT»");
    expect(prompt).toContain("agente «Plan»");
    expect(prompt).toContain("traspasa");
    expect(prompt).toContain("estado actual");
    expect(prompt).toContain("## Objetivo de la sesión\ndeja los tests en verde");
    expect(prompt).toContain(
      "## Nota de handoff\nDecisiones: reutiliza el gateway.\nPendiente: revisar el lint.",
    );
  });

  test("sin objetivo ni nota sigue siendo un traspaso útil", () => {
    const prompt = buildHandoffPrompt({
      targetModel: "Claude",
      targetAgent: "Build",
      goal: null,
      note: "   ",
    });
    expect(prompt).toContain("modelo «Claude»");
    expect(prompt).toContain("agente «Build»");
    expect(prompt).not.toContain("## Objetivo de la sesión");
    expect(prompt).toContain("## Nota de handoff");
    expect(prompt).toContain("Sin nota adicional");
    expect(prompt).toContain("Continúa la tarea desde el estado actual");
  });
});
