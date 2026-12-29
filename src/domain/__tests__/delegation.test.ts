import { describe, expect, test } from "vitest";
import {
  attachDelegationChild,
  applyDelegationEvent,
  buildDelegationPrompt,
  buildDelegationResultPrompt,
  createDelegation,
  delegationDepthForSession,
  delegationsForChild,
  delegationsForParent,
  delegationsForSessionTree,
  finishDelegation,
  MAX_ACTIVE_DELEGATIONS,
  MAX_DELEGATION_DEPTH,
  parseDelegations,
  parseUsageEvent,
  serializeDelegations,
  setDelegationDelivery,
  updateDelegationCost,
  type CreateDelegationInput,
  type Delegation,
} from "../delegation/delegation";

function input(overrides: Partial<CreateDelegationInput> = {}): CreateDelegationInput {
  return {
    id: "del-1",
    parentSessionId: "parent",
    task: "Añade validación al formulario",
    context: "Solo los campos de alta",
    acceptance: "Validación cubierta por tests",
    agentId: "build",
    model: { providerID: "openai", id: "gpt", name: "GPT" },
    parentDepth: 0,
    budgetUsd: 0.5,
    now: 1000,
    ...overrides,
  };
}

function makeDelegation(overrides: Partial<CreateDelegationInput> = {}): Delegation {
  const result = createDelegation(input(overrides));
  if ("error" in result) throw new Error(result.error);
  return result.delegation;
}

function withChild(id = "del-1", child = "child"): Delegation {
  return {
    ...makeDelegation({ id }),
    childSessionId: child,
  };
}

describe("delegación — creación y validaciones", () => {
  test("crea una delegación con contrato explícito y valores por defecto", () => {
    const delegation = makeDelegation({ context: "   ", budgetUsd: undefined, agentId: "  " });
    expect(delegation).toMatchObject({
      id: "del-1",
      parentSessionId: "parent",
      childSessionId: null,
      title: "Delegación · Añade validación al formulario",
      task: "Añade validación al formulario",
      context: null,
      acceptance: "Validación cubierta por tests",
      agentId: null,
      model: { providerID: "openai", id: "gpt", name: "GPT" },
      depth: 1,
      budgetUsd: null,
      cost: 0,
      status: "running",
      summary: null,
      error: null,
      deliveryError: null,
      resultDelivered: false,
      createdAt: 1000,
      updatedAt: 1000,
      completedAt: null,
    });
  });

  test("exige tarea, aceptación y sesión padre", () => {
    expect(createDelegation(input({ task: "   " }))).toEqual({
      error: "La tarea es obligatoria.",
    });
    expect(createDelegation(input({ acceptance: "" }))).toEqual({
      error: "El criterio de aceptación es obligatorio.",
    });
    expect(createDelegation(input({ parentSessionId: "" }))).toEqual({
      error: "La delegación necesita una sesión padre.",
    });
    expect(createDelegation(input({ id: " " }))).toEqual({
      error: "Falta el identificador de la delegación.",
    });
  });

  test("valida el presupuesto y el modelo destino", () => {
    expect(createDelegation(input({ budgetUsd: 0 }))).toEqual({
      error: "El presupuesto debe ser un número mayor que 0.",
    });
    expect(createDelegation(input({ budgetUsd: -1 }))).toEqual({
      error: "El presupuesto debe ser un número mayor que 0.",
    });
    expect(createDelegation(input({ budgetUsd: Number.NaN }))).toEqual({
      error: "El presupuesto debe ser un número mayor que 0.",
    });
    expect(createDelegation(input({ model: { providerID: "openai", id: "", name: "X" } }))).toEqual(
      {
        error: "El modelo destino no es válido.",
      },
    );
    expect(makeDelegation({ model: { providerID: "sin", id: "slash", name: "X" } }).model).toEqual({
      providerID: "sin",
      id: "slash",
      name: "X",
    });
  });

  test("calcula depth = parentDepth + 1 y respeta MAX_DELEGATION_DEPTH", () => {
    expect(makeDelegation({ parentDepth: 1 }).depth).toBe(MAX_DELEGATION_DEPTH);
    expect(createDelegation(input({ parentDepth: MAX_DELEGATION_DEPTH }))).toEqual({
      error: `La profundidad máxima de delegación es ${MAX_DELEGATION_DEPTH}.`,
    });
    expect(createDelegation(input({ parentDepth: -1 }))).toEqual({
      error: "La profundidad de la sesión padre no es válida.",
    });
  });

  test("limita las delegaciones activas por workspace a MAX_ACTIVE_DELEGATIONS", () => {
    const active: Delegation[] = Array.from({ length: MAX_ACTIVE_DELEGATIONS }, (_, index) =>
      makeDelegation({ id: `del-${index}`, parentSessionId: `otro-${index}` }),
    );
    expect(createDelegation(input({ existing: active }))).toEqual({
      error: `Ya hay ${MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace.`,
    });
    const finished = active.map((item, index) =>
      index === 0 ? { ...item, status: "succeeded" as const } : item,
    );
    expect(createDelegation(input({ existing: finished }))).toHaveProperty("delegation");
    const waiting = { ...active[0], status: "waiting" as const };
    expect(createDelegation(input({ existing: [waiting, ...active.slice(1)] }))).toEqual({
      error: `Ya hay ${MAX_ACTIVE_DELEGATIONS} delegaciones activas en este workspace.`,
    });
  });

  test("recorta el título de la tarea", () => {
    const delegation = makeDelegation({ task: "x".repeat(120) });
    expect(delegation.title.length).toBeLessThan(90);
    expect(delegation.title.endsWith("…")).toBe(true);
  });
});

describe("delegación — prompts", () => {
  test("el prompt de la hija incluye secciones, límites y cierre con resumen", () => {
    const prompt = buildDelegationPrompt({
      task: "Añade tests de delegación",
      context: "Módulo de dominio puro",
      acceptance: "Tests en verde sin romper los existentes",
      goal: "MVP de delegación",
      depth: 1,
      maxDepth: 2,
      budgetUsd: 1.5,
      parentTitle: "Sesión principal",
    });
    expect(prompt).toContain("## Tarea\nAñade tests de delegación");
    expect(prompt).toContain("## Contexto\nMódulo de dominio puro");
    expect(prompt).toContain("## Criterio de aceptación\nTests en verde sin romper los existentes");
    expect(prompt).toContain("## Límites");
    expect(prompt).toContain("mismo worktree y contexto");
    expect(prompt).toContain("No hagas commit ni push");
    expect(prompt).toContain("Profundidad de esta delegación: 1 de 2");
    expect(prompt).toContain("Presupuesto máximo: 1.5 USD");
    expect(prompt).toContain("## Objetivo de la sesión padre\nMVP de delegación");
    expect(prompt).toContain("Sesión padre: «Sesión principal»");
    expect(prompt).toContain(
      "resumen breve de los cambios realizados, las pruebas ejecutadas y los bloqueos",
    );
  });

  test("sin contexto ni presupuesto sigue siendo un encargo claro", () => {
    const prompt = buildDelegationPrompt({
      task: "Revisa el diff",
      context: null,
      acceptance: "Sin hallazgos pendientes",
      depth: 2,
      maxDepth: 2,
    });
    expect(prompt).toContain("Sin contexto adicional");
    expect(prompt).not.toContain("Presupuesto máximo");
    expect(prompt).not.toContain("## Objetivo de la sesión padre");
    expect(prompt).toContain("Profundidad de esta delegación: 2 de 2");
  });

  test("el resultado al padre incluye estado, agente/modelo, coste, sesión y resumen", () => {
    const delegation: Delegation = {
      ...withChild("del-1", "child-1"),
      status: "succeeded",
      summary: "Implementado y probado.",
      cost: 0.1234,
    };
    const prompt = buildDelegationResultPrompt(delegation);
    expect(prompt).toContain("# Resultado de delegación");
    expect(prompt).toContain("estado «succeeded»");
    expect(prompt).toContain("Agente: build · Modelo: GPT (openai/gpt)");
    expect(prompt).toContain("Coste: 0.123 USD");
    expect(prompt).toContain("Sesión hija: child-1");
    expect(prompt).toContain("## Resumen\nImplementado y probado.");
    expect(prompt).toContain("continúa con el objetivo");
    expect(prompt).toContain("integra los cambios");
  });

  test("el resultado fallido indica el error", () => {
    const delegation: Delegation = {
      ...withChild("del-2", "child-2"),
      status: "failed",
      error: "La ejecución falló",
      model: null,
      agentId: null,
    };
    const prompt = buildDelegationResultPrompt(delegation);
    expect(prompt).toContain("estado «failed»");
    expect(prompt).toContain("## Error\nLa ejecución falló");
    expect(prompt).toContain("Agente: sin agente especificado · Modelo: sin modelo especificado");
  });
});

describe("delegación — transiciones y filtros", () => {
  test("applyDelegationEvent mueve running/waiting/terminal y ignora terminales", () => {
    let list = [withChild("del-1", "child-1")];
    list = applyDelegationEvent(
      list,
      { type: "permission.asked", data: { sessionID: "child-1" } },
      2,
    );
    expect(list[0]).toMatchObject({ status: "waiting", updatedAt: 2 });
    list = applyDelegationEvent(list, { type: "form.replied", data: { sessionID: "child-1" } }, 3);
    expect(list[0]?.status).toBe("running");
    list = applyDelegationEvent(
      list,
      {
        type: "session.execution.failed",
        data: { sessionID: "child-1", error: { message: "boom" } },
      },
      4,
    );
    expect(list[0]).toMatchObject({ status: "failed", error: "boom", completedAt: 4 });
    const after = applyDelegationEvent(
      list,
      { type: "session.idle", data: { sessionID: "child-1" } },
      5,
    );
    expect(after).toBe(list);
  });

  test("applyDelegationEvent cierra en éxito o interrupción y tolera eventos ajenos", () => {
    const list = [withChild("del-1", "child-1"), withChild("del-2", "child-2")];
    const success = applyDelegationEvent(
      list,
      { type: "session.idle", data: { sessionID: "child-1" } },
      10,
    );
    expect(success[0]).toMatchObject({ status: "succeeded", error: null, completedAt: 10 });
    expect(success[1]?.status).toBe("running");
    const interrupted = applyDelegationEvent(
      list,
      { type: "session.execution.interrupted", data: { sessionID: "child-2" } },
      11,
    );
    expect(interrupted[1]).toMatchObject({
      status: "failed",
      error: "La ejecución se interrumpió",
    });
    expect(
      applyDelegationEvent(list, { type: "session.idle", data: { sessionID: "otra" } }, 12),
    ).toBe(list);
    expect(applyDelegationEvent(list, { type: "session.idle" }, 12)).toBe(list);
  });

  test("finishDelegation, entrega, coste y adjuntar hija", () => {
    const base = [makeDelegation()];
    const attached = attachDelegationChild(base, "del-1", "child-1", 2);
    expect(attached[0]?.childSessionId).toBe("child-1");

    let list = updateDelegationCost(attached, "child-1", 0.25, 3);
    expect(list[0]?.cost).toBe(0.25);
    expect(updateDelegationCost(list, "child-1", 0.25, 4)).toBe(list);

    list = finishDelegation(list, "del-1", {
      status: "succeeded",
      summary: "hecho",
      cost: 0.4,
      at: 5,
    });
    expect(list[0]).toMatchObject({
      status: "succeeded",
      summary: "hecho",
      cost: 0.4,
      completedAt: 5,
      error: null,
    });
    // no reabre ni pisa una terminal
    expect(finishDelegation(list, "del-1", { status: "cancelled", at: 6 })).toBe(list);

    const failedDelivery = setDelegationDelivery(list, "del-1", {
      delivered: false,
      error: "sin red",
      at: 7,
    });
    expect(failedDelivery[0]).toMatchObject({
      resultDelivered: false,
      error: null,
      deliveryError: "sin red",
    });
    const delivered = setDelegationDelivery(failedDelivery, "del-1", {
      delivered: true,
      at: 8,
    });
    expect(delivered[0]).toMatchObject({
      resultDelivered: true,
      error: null,
      deliveryError: null,
    });

    const failed = finishDelegation([makeDelegation({ id: "del-3" })], "del-3", {
      status: "failed",
      error: "fallo real",
      at: 9,
    });
    const failedDeliveryToo = setDelegationDelivery(failed, "del-3", {
      delivered: false,
      error: "No se pudo avisar al padre: sin red",
      at: 10,
    });
    expect(failedDeliveryToo[0]).toMatchObject({
      resultDelivered: false,
      error: "fallo real",
      deliveryError: "No se pudo avisar al padre: sin red",
    });
    const failedDelivered = setDelegationDelivery(failedDeliveryToo, "del-3", {
      delivered: true,
      at: 11,
    });
    expect(failedDelivered[0]).toMatchObject({
      resultDelivered: true,
      error: "fallo real",
      deliveryError: null,
    });
  });

  test("el coste se actualiza incluso si la delegación ya cerró", () => {
    const list = finishDelegation([{ ...makeDelegation(), childSessionId: "child-1" }], "del-1", {
      status: "failed",
      error: "presupuesto",
      at: 2,
    });
    expect(list[0]?.status).toBe("failed");
    const updated = updateDelegationCost(list, "child-1", 2, 3);
    expect(updated[0]?.cost).toBe(2);
  });

  test("filtros por padre, hija, árbol y profundidad", () => {
    const root = withChild("del-1", "child-1");
    const grand = {
      ...makeDelegation({ id: "del-2", parentSessionId: "child-1", parentDepth: 1 }),
      childSessionId: "grand-1",
      depth: 2,
    };
    const sibling = withChild("del-3", "child-2");
    const all = [root, grand, sibling];

    expect(delegationsForParent(all, "parent").map((d) => d.id)).toEqual(["del-1", "del-3"]);
    expect(delegationsForChild(all, "child-1").map((d) => d.id)).toEqual(["del-1"]);
    expect(delegationsForSessionTree(all, "parent").map((d) => d.id)).toEqual([
      "del-1",
      "del-2",
      "del-3",
    ]);
    expect(delegationsForSessionTree(all, "child-1").map((d) => d.id)).toEqual(["del-2"]);
    expect(delegationDepthForSession(all, "parent")).toBe(0);
    expect(delegationDepthForSession(all, "child-1")).toBe(1);
    expect(delegationDepthForSession(all, "grand-1")).toBe(2);
  });

  test("parseUsageEvent valida el payload de session.usage.updated", () => {
    expect(
      parseUsageEvent({
        type: "session.usage.updated",
        data: { sessionID: "child-1", cost: 0.3 },
      }),
    ).toEqual({ sessionID: "child-1", cost: 0.3 });
    expect(parseUsageEvent({ type: "session.idle", data: { sessionID: "child-1", cost: 1 } })).toBe(
      null,
    );
    expect(
      parseUsageEvent({ type: "session.usage.updated", data: { sessionID: "child-1", cost: "x" } }),
    ).toBeNull();
  });
});

describe("delegación — persistencia tolerante", () => {
  test("serializa y recupera la lista completa", () => {
    const list: Delegation[] = [
      finishDelegation([withChild("del-1", "child-1")], "del-1", {
        status: "succeeded",
        summary: "listo",
        cost: 0.2,
        at: 5,
      })[0] as Delegation,
      {
        ...withChild("del-2", "child-2"),
        status: "failed",
        error: "x",
        deliveryError: "aviso pendiente",
        resultDelivered: false,
      },
    ];
    expect(parseDelegations(serializeDelegations(list))).toEqual(list);
  });

  test("tolera JSON corrupto, versión desconocida y entradas inválidas", () => {
    expect(parseDelegations(null)).toEqual([]);
    expect(parseDelegations("nope")).toEqual([]);
    expect(parseDelegations(JSON.stringify({ version: 99, delegations: [] }))).toEqual([]);
    expect(parseDelegations(JSON.stringify({ version: 1, delegations: "x" }))).toEqual([]);
    const raw = JSON.stringify({
      version: 1,
      delegations: [
        null,
        { id: "roto" },
        {
          ...makeDelegation({ id: "ok", task: "Tarea válida" }),
          childSessionId: 123,
          model: { providerID: "openai", id: "" },
          budgetUsd: -3,
          cost: "mucho",
          depth: -1,
        },
      ],
    });
    const parsed = parseDelegations(raw);
    expect(parsed).toHaveLength(1);
    expect(parsed[0]).toMatchObject({
      id: "ok",
      childSessionId: null,
      model: null,
      budgetUsd: null,
      cost: 0,
      depth: 1,
      deliveryError: null,
    });
  });

  test("acepta también una lista directa sin envoltorio", () => {
    const list = [makeDelegation()];
    expect(parseDelegations(JSON.stringify(list))).toEqual(list);
  });
});
