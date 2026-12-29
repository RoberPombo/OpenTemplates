// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  isValidModelKey,
  normalizeModelPolicy,
  resolveAgentPolicyModel,
  resolveEscalationModel,
  resolveStepModel,
} from "../models/policy";

describe("normalizeModelPolicy", () => {
  test("recorta claves y descarta entradas vacías o inválidas", () => {
    expect(
      normalizeModelPolicy({
        agents: {
          " planner ": " openai/gpt ",
          "": "anthropic/claude",
          "../malo": "openai/gpt",
          "con espacio": "openai/gpt",
          roto: "sin-proveedor",
          vacio: "   ",
        },
        steps: {
          " implement ": "anthropic/claude",
          desconocido: "openai/gpt",
          plan: "no-valido",
          verify: "",
        },
        escalation: " openai/gpt ",
      }),
    ).toEqual({
      agents: { planner: "openai/gpt" },
      steps: { implement: "anthropic/claude" },
      escalation: "openai/gpt",
    });
  });

  test("política ausente o vacía se normaliza a undefined", () => {
    expect(normalizeModelPolicy(null)).toBeUndefined();
    expect(normalizeModelPolicy(undefined)).toBeUndefined();
    expect(normalizeModelPolicy({})).toBeUndefined();
    expect(normalizeModelPolicy({ agents: {}, steps: {}, escalation: "   " })).toBeUndefined();
    expect(normalizeModelPolicy({ agents: { a: "roto" }, steps: { recon: "x" } })).toBeUndefined();
  });

  test("isValidModelKey exige provider/model", () => {
    expect(isValidModelKey("openai/gpt")).toBe(true);
    expect(isValidModelKey("openrouter/anthropic/claude")).toBe(true);
    expect(isValidModelKey("sin-slash")).toBe(false);
    expect(isValidModelKey("/gpt")).toBe(false);
    expect(isValidModelKey("openai/")).toBe(false);
    expect(isValidModelKey(null)).toBe(false);
  });
});

describe("resolveStepModel", () => {
  const policy = {
    agents: { implementer: "anthropic/claude" },
    steps: { implement: "openai/gpt" },
  };

  test("el paso gana al agente y al fallback", () => {
    expect(
      resolveStepModel({
        policy,
        stepType: "implement",
        agentId: "implementer",
        fallback: "provider/default",
      }),
    ).toBe("openai/gpt");
  });

  test("el agente gana al fallback cuando no hay regla del paso", () => {
    expect(
      resolveStepModel({
        policy,
        stepType: "verify",
        agentId: "implementer",
        fallback: "provider/default",
      }),
    ).toBe("anthropic/claude");
  });

  test("sin reglas válidas devuelve el fallback", () => {
    expect(
      resolveStepModel({
        policy: { steps: { implement: "invalido" }, agents: { implementer: "" } },
        stepType: "implement",
        agentId: "implementer",
        fallback: "provider/default",
      }),
    ).toBe("provider/default");
    expect(
      resolveStepModel({
        policy: undefined,
        stepType: "recon",
        agentId: null,
        fallback: null,
      }),
    ).toBeNull();
  });

  test("ignora tipos de paso desconocidos en la política", () => {
    expect(
      resolveStepModel({
        policy: { steps: { inventado: "openai/gpt" } },
        stepType: "inventado",
        fallback: "provider/default",
      }),
    ).toBe("provider/default");
  });
});

describe("resolveAgentPolicyModel", () => {
  test("devuelve el modelo válido del agente o null", () => {
    const policy = { agents: { planner: "openai/gpt", roto: "sin-proveedor" } };
    expect(resolveAgentPolicyModel(policy, "planner")).toBe("openai/gpt");
    expect(resolveAgentPolicyModel(policy, " roto ")).toBeNull();
    expect(resolveAgentPolicyModel(policy, "ausente")).toBeNull();
    expect(resolveAgentPolicyModel(policy, null)).toBeNull();
    expect(resolveAgentPolicyModel(undefined, "planner")).toBeNull();
  });
});

describe("resolveEscalationModel", () => {
  test("devuelve la escalada si es válida y distinta del modelo actual", () => {
    const policy = { escalation: "openai/gpt" };
    expect(resolveEscalationModel(policy, "anthropic/claude")).toBe("openai/gpt");
    expect(resolveEscalationModel(policy, "openai/gpt")).toBeNull();
    expect(resolveEscalationModel(policy, null)).toBe("openai/gpt");
  });

  test("ignora escaladas inválidas o ausentes", () => {
    expect(resolveEscalationModel({ escalation: "roto" }, "anthropic/claude")).toBeNull();
    expect(resolveEscalationModel({ escalation: null }, "anthropic/claude")).toBeNull();
    expect(resolveEscalationModel(undefined, "anthropic/claude")).toBeNull();
  });
});
