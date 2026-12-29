import { act, renderHook, waitFor } from "@testing-library/react";
import { describe, expect, test, vi } from "vitest";
import { useChatDelegations, type DelegateRequest } from "../useChatDelegations";
import { prefKeys } from "../../../domain/repositories/Preferences";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { AgentOption, ModelOption } from "../../../domain/chat/selection";
import { createGoal } from "../../../domain/chat/goals";
import {
  createDelegation,
  parseDelegations,
  serializeDelegations,
  type Delegation,
} from "../../../domain/delegation/delegation";
import {
  makeFakeClient,
  makePreferences,
  makeWorkspace,
  type FakeClientOptions,
} from "../../../tests/fakes";

const MODELS: ModelOption[] = [
  { key: "anthropic/claude", providerID: "anthropic", id: "claude", name: "Claude", variants: [] },
  { key: "openai/gpt", providerID: "openai", id: "gpt", name: "GPT", variants: [] },
];
const AGENTS: AgentOption[] = [
  { id: "build", name: "Build" },
  { id: "plan", name: "Plan" },
];

type HookProps = Parameters<typeof useChatDelegations>[0];

function setup(
  clientOptions: FakeClientOptions = {},
  initialProps: Partial<HookProps> = {},
  stored: Record<string, string> = {},
) {
  const { client, hub, createdSessions } = makeFakeClient({
    messagesBySession: {
      s1: [
        {
          type: "assistant",
          id: "a1",
          content: [
            { type: "reasoning", text: "piensa" },
            { type: "text", text: "Implementado y probado." },
          ],
        },
      ],
    },
    runInfo: { s1: { cost: 0.2, outcome: "succeeded" } },
    ...clientOptions,
  });
  const { preferences, store } = makePreferences(stored);
  const refreshSessions = vi.fn(async () => undefined);
  const base: HookProps = {
    client: client as unknown as ChatServer,
    workspace: makeWorkspace(),
    sessionId: "parent",
    profile: { id: "p1", name: "Perfil", model: "anthropic/claude" },
    modelPolicy: { agents: { plan: "openai/gpt" } },
    goal: createGoal({ text: "Objetivo padre", now: 1 }),
    models: MODELS,
    agents: AGENTS,
    sessions: [],
    busy: false,
    revertMessageID: null,
    inbox: [],
    preferences,
    refreshSessions,
    ...initialProps,
  };
  const view = renderHook((props: HookProps) => useChatDelegations(props), {
    initialProps: base,
  });
  return { client, hub, createdSessions, preferences, store, refreshSessions, ...view };
}

function draft(overrides: Partial<DelegateRequest> = {}) {
  return {
    task: "Añade tests de delegación",
    context: "Dominio puro",
    acceptance: "Tests en verde",
    agentId: "plan",
    modelKey: "openai/gpt",
    budgetUsd: 0.5,
    ...overrides,
  };
}

function makeChildDelegation(overrides: Partial<Delegation> = {}): Delegation {
  const result = createDelegation({
    id: "del-seed",
    parentSessionId: "parent",
    task: "Tarea semilla",
    acceptance: "Aceptación",
    parentDepth: 0,
    now: 100,
  });
  if ("error" in result) throw new Error(result.error);
  return {
    ...result.delegation,
    childSessionId: "child-seed",
    ...overrides,
  };
}

async function waitActive(hub: ReturnType<typeof setup>["hub"]) {
  await waitFor(() => expect(hub.active).toBeGreaterThan(0));
}

describe("useChatDelegations — creación", () => {
  test("crea la sesión hija con parentID, metadata, modelo/agente y prompt estructurado", async () => {
    const { client, hub, result, refreshSessions, preferences } = setup();
    await act(async () => {
      await result.current.delegate(draft());
    });

    const createInput = vi.mocked(client.session.create).mock.calls.at(-1)?.[0];
    expect(createInput).toMatchObject({
      location: { directory: "/tmp/demo" },
      parentID: "parent",
      agent: "plan",
      model: { id: "gpt", providerID: "openai" },
      metadata: {
        "opentemplates.delegation": {
          id: expect.any(String),
          parentSessionId: "parent",
          depth: 1,
          maxDepth: 2,
          budgetUsd: 0.5,
        },
        "opentemplates.profile": { id: "p1", name: "Perfil", model: "anthropic/claude" },
      },
    });
    expect(createInput?.title).toMatch(/^Delegación · Añade tests de delegación$/);
    expect(client.session.prompt).toHaveBeenCalledWith(
      expect.objectContaining({ sessionID: "s1" }),
    );
    const prompt = vi.mocked(client.session.prompt).mock.calls[0]?.[0] as { text: string };
    expect(prompt.text).toContain("## Tarea\nAñade tests de delegación");
    expect(prompt.text).toContain("## Contexto\nDominio puro");
    expect(prompt.text).toContain("## Criterio de aceptación\nTests en verde");
    expect(prompt.text).toContain("## Límites");
    expect(prompt.text).toContain("mismo worktree");
    expect(prompt.text).toContain("No hagas commit ni push");
    expect(prompt.text).toContain("## Objetivo de la sesión padre\nObjetivo padre");
    expect(prompt.text).toContain("Presupuesto máximo: 0.5 USD");
    expect(refreshSessions).toHaveBeenCalled();
    expect(result.current.delegations).toHaveLength(1);
    expect(result.current.delegations[0]).toMatchObject({
      childSessionId: "s1",
      parentSessionId: "parent",
      agentId: "plan",
      model: { providerID: "openai", id: "gpt", name: "GPT" },
      status: "running",
      depth: 1,
      budgetUsd: 0.5,
    });
    expect(result.current.canDelegate).toBe(true);
    const stored = preferences.get(prefKeys.delegations("w1"));
    expect(stored).not.toBeNull();
    expect(parseDelegations(stored)).toHaveLength(1);
    await waitActive(hub);
  });

  test("si falla el prompt borra la sesión hija, quita la delegación y propaga el error", async () => {
    const { client, result } = setup();
    vi.mocked(client.session.prompt).mockRejectedValueOnce(new Error("sin cupo"));
    await act(async () => {
      await expect(result.current.delegate(draft())).rejects.toThrow("sin cupo");
    });
    expect(client.session.remove).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(result.current.delegations).toHaveLength(0);
    expect(result.current.delegationError).toBe("sin cupo");
  });

  test("usa el modelo de política del agente si no se indica modelo", async () => {
    const { client, result } = setup();
    await act(async () => {
      await result.current.delegate(draft({ agentId: "plan", modelKey: null }));
    });
    expect(client.session.create).toHaveBeenCalledWith(
      expect.objectContaining({ model: { id: "gpt", providerID: "openai" } }),
    );
  });

  test("propaga errores de validación del dominio", async () => {
    const { result } = setup();
    await act(async () => {
      await expect(result.current.delegate(draft({ task: "  " }))).rejects.toThrow(
        "La tarea es obligatoria.",
      );
    });
    expect(result.current.delegationError).toBe("La tarea es obligatoria.");
  });
});

describe("useChatDelegations — límites", () => {
  test("bloquea la delegación al alcanzar la profundidad máxima", async () => {
    const root = makeChildDelegation({
      id: "del-1",
      childSessionId: "child",
      depth: 1,
    });
    const grand = makeChildDelegation({
      id: "del-2",
      parentSessionId: "child",
      childSessionId: "grand",
      depth: 2,
    });
    const stored = {
      [prefKeys.delegations("w1")]: serializeDelegations([root, grand]),
    };
    const { result } = setup({}, { sessionId: "grand" }, stored);
    expect(result.current.delegationDepth).toBe(2);
    expect(result.current.canDelegate).toBe(false);
    expect(result.current.delegateBlockReason).toContain("profundidad máxima");
    await act(async () => {
      await expect(result.current.delegate(draft())).rejects.toThrow(
        "La profundidad máxima de delegación es 2.",
      );
    });
  });

  test("permite delegar desde una hija de nivel 1", () => {
    const root = makeChildDelegation({ id: "del-1", childSessionId: "child", depth: 1 });
    const stored = {
      [prefKeys.delegations("w1")]: serializeDelegations([root]),
    };
    const { result } = setup({}, { sessionId: "child" }, stored);
    expect(result.current.delegationDepth).toBe(1);
    expect(result.current.canDelegate).toBe(true);
  });

  test("limita las delegaciones activas del workspace", async () => {
    const { result } = setup();
    for (let index = 0; index < 3; index += 1) {
      await act(async () => {
        await result.current.delegate(draft({ task: `Tarea ${index}`, budgetUsd: null }));
      });
    }
    expect(result.current.canDelegate).toBe(false);
    expect(result.current.delegateBlockReason).toContain("delegaciones activas");
    await act(async () => {
      await expect(result.current.delegate(draft())).rejects.toThrow(
        "Ya hay 3 delegaciones activas en este workspace.",
      );
    });
  });

  test("canDelegate explica busy, revert e inbox pendiente", () => {
    const busy = setup({}, { busy: true });
    expect(busy.result.current.canDelegate).toBe(false);
    expect(busy.result.current.delegateBlockReason).toContain("turno");
    busy.unmount();

    const reverted = setup({}, { revertMessageID: "m1" });
    expect(reverted.result.current.canDelegate).toBe(false);
    expect(reverted.result.current.delegateBlockReason).toContain("rebobinada");
    reverted.unmount();

    const pending = setup({}, { inbox: [{ id: "i1", text: "x", delivery: "steer" }] });
    expect(pending.result.current.canDelegate).toBe(false);
    expect(pending.result.current.delegateBlockReason).toContain("pendientes");
    pending.unmount();

    const noSession = setup({}, { sessionId: null });
    expect(noSession.result.current.canDelegate).toBe(false);
    expect(noSession.result.current.delegateBlockReason).toContain("Abre una sesión");
  });
});

describe("useChatDelegations — seguimiento SSE", () => {
  test("al terminar con éxito entrega el resultado al padre una sola vez", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("succeeded"));
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(client.session.get).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(client.message.list).toHaveBeenCalledWith({
      sessionID: "s1",
      limit: 10,
      order: "desc",
    });
    expect(result.current.delegations[0]).toMatchObject({
      summary: "Implementado y probado.",
      cost: 0.2,
      error: null,
      resultDelivered: true,
    });
    const resultPrompt = vi.mocked(client.session.prompt).mock.calls[0]?.[0] as {
      sessionID: string;
      text: string;
      delivery: string;
    };
    expect(resultPrompt).toMatchObject({ sessionID: "parent", delivery: "queue" });
    expect(resultPrompt.text).toContain("# Resultado de delegación");
    expect(resultPrompt.text).toContain("Implementado y probado.");
    expect(resultPrompt.text).toContain("Coste: 0.200 USD");
    expect(resultPrompt.text).toContain("Sesión hija: s1");
    expect(resultPrompt.text).toContain("continúa con el objetivo");

    await act(async () => {
      hub.push({ type: "session.execution.succeeded", data: { sessionID: "s1" } });
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.session.prompt).toHaveBeenCalledTimes(1);
  });

  test("usa un resumen de reserva si la hija no dejó texto", async () => {
    const { hub, result } = setup({
      messagesBySession: { s1: [{ type: "user", id: "u1", text: "encargo" }] },
      runInfo: { s1: { cost: 0.1, outcome: "succeeded" } },
    });
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("succeeded"));
    expect(result.current.delegations[0]?.summary).toBe(
      "La sesión hija terminó sin texto de resumen.",
    );
  });

  test("recorta el resumen final a 4000 caracteres", async () => {
    const long = "x".repeat(5000);
    const { hub, result, client } = setup({
      messagesBySession: {
        s1: [{ type: "assistant", id: "a1", content: [{ type: "text", text: long }] }],
      },
      runInfo: { s1: { cost: 0.1, outcome: "succeeded" } },
    });
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("succeeded"));
    const summary = result.current.delegations[0]?.summary ?? "";
    expect(summary.length).toBe(4000);
    expect(summary.endsWith("…")).toBe(true);
    const resultPrompt = vi.mocked(client.session.prompt).mock.calls.at(-1)?.[0] as {
      sessionID: string;
    };
    expect(resultPrompt.sessionID).toBe("parent");
  });

  test("al fallar marca failed con el error del evento y avisa al padre", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();

    await act(async () => {
      hub.push({
        type: "session.execution.failed",
        data: { sessionID: "s1", error: { message: "sin cuota" } },
      });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("failed"));
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(result.current.delegations[0]?.error).toBe("sin cuota");
    const resultPrompt = vi.mocked(client.session.prompt).mock.calls[0]?.[0] as { text: string };
    expect(resultPrompt.text).toContain("estado «failed»");
    expect(resultPrompt.text).toContain("## Error\nsin cuota");
  });

  test("interrumpe la hija al superar el presupuesto y no duplica el aviso", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft({ budgetUsd: 0.1 }));
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();

    await act(async () => {
      hub.push({
        type: "session.usage.updated",
        data: { sessionID: "s1", cost: 0.05, tokens: { input: 1, output: 1 } },
      });
    });
    await waitFor(() => expect(result.current.delegations[0]?.cost).toBe(0.05));
    expect(client.session.interrupt).not.toHaveBeenCalled();
    expect(result.current.delegations[0]?.status).toBe("running");

    await act(async () => {
      hub.push({
        type: "session.usage.updated",
        data: { sessionID: "s1", cost: 0.5, tokens: { input: 2, output: 1 } },
      });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("failed"));
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(client.session.interrupt).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(result.current.delegations[0]).toMatchObject({
      error: "Presupuesto de delegación superado",
      cost: 0.5,
    });
    expect(client.session.prompt).toHaveBeenCalledTimes(1);

    await act(async () => {
      hub.push({ type: "session.execution.interrupted", data: { sessionID: "s1" } });
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.session.prompt).toHaveBeenCalledTimes(1);
    expect(result.current.delegations[0]?.error).toBe("Presupuesto de delegación superado");
  });

  test("si falla el envío al padre no marca entregado ni reintenta solo; retryDelivery lo entrega", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();
    vi.mocked(client.session.prompt).mockRejectedValueOnce(new Error("sin red"));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("succeeded"));
    await waitFor(() => expect(result.current.delegations[0]?.deliveryError).toContain("sin red"));
    expect(result.current.delegations[0]?.error).toBeNull();
    expect(result.current.delegations[0]?.resultDelivered).toBe(false);
    expect(client.session.prompt).toHaveBeenCalledTimes(1);

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.session.prompt).toHaveBeenCalledTimes(1);

    const id = result.current.delegations[0]?.id as string;
    await act(async () => {
      await result.current.retryDelivery(id);
    });
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(result.current.delegations[0]?.error).toBeNull();
    expect(result.current.delegations[0]?.deliveryError).toBeNull();
    expect(client.session.prompt).toHaveBeenCalledTimes(2);
  });

  test("no duplica el aviso si evento y reintento coinciden en vuelo", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();
    let resolvePrompt: (() => void) | null = null;
    const pending = new Promise<null>((resolve) => {
      resolvePrompt = () => resolve(null);
    });
    vi.mocked(client.session.prompt).mockImplementationOnce(() => pending);

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(client.session.prompt).toHaveBeenCalledTimes(1));
    const id = result.current.delegations[0]?.id as string;
    await act(async () => {
      await result.current.retryDelivery(id);
      hub.push({ type: "session.execution.succeeded", data: { sessionID: "s1" } });
    });
    expect(client.session.prompt).toHaveBeenCalledTimes(1);
    await act(async () => {
      resolvePrompt?.();
      await pending;
    });
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(client.session.prompt).toHaveBeenCalledTimes(1);
  });

  test("conserva el error primario si falla el aviso de una delegación fallida", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft({ budgetUsd: 0.1 }));
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();
    vi.mocked(client.session.prompt).mockRejectedValueOnce(new Error("sin red"));

    await act(async () => {
      hub.push({
        type: "session.usage.updated",
        data: { sessionID: "s1", cost: 0.5, tokens: { input: 1, output: 1 } },
      });
    });
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("failed"));
    await waitFor(() => expect(result.current.delegations[0]?.deliveryError).toContain("sin red"));
    expect(result.current.delegations[0]).toMatchObject({
      error: "Presupuesto de delegación superado",
      resultDelivered: false,
    });

    const id = result.current.delegations[0]?.id as string;
    await act(async () => {
      await result.current.retryDelivery(id);
    });
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(result.current.delegations[0]).toMatchObject({
      error: "Presupuesto de delegación superado",
      deliveryError: null,
    });
  });

  test("cancelar interrumpe la hija, marca cancelled y no entrega resultado", async () => {
    const { client, hub, result } = setup();
    await act(async () => {
      await result.current.delegate(draft());
    });
    await waitActive(hub);
    vi.mocked(client.session.prompt).mockClear();

    const id = result.current.delegations[0]?.id as string;
    await act(async () => {
      await result.current.cancelDelegation(id);
    });
    expect(client.session.interrupt).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(result.current.delegations[0]?.status).toBe("cancelled");
    expect(result.current.delegations[0]?.resultDelivered).toBe(false);
    expect(client.session.prompt).not.toHaveBeenCalled();
    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.session.prompt).not.toHaveBeenCalled();
    expect(result.current.delegations[0]?.status).toBe("cancelled");
  });
});

describe("useChatDelegations — persistencia", () => {
  test("persiste y recupera las delegaciones al volver a montar", async () => {
    const first = setup();
    await act(async () => {
      await first.result.current.delegate(draft({ task: "Persistir esto" }));
    });
    const stored = first.preferences.get(prefKeys.delegations("w1"));
    expect(parseDelegations(stored)[0]?.task).toBe("Persistir esto");

    first.unmount();
    const second = setup(
      {
        runInfo: { s1: { cost: 0.2, outcome: null, idle: false } },
        messagesBySession: { s1: [] },
      },
      {},
      stored ? { [prefKeys.delegations("w1")]: stored } : {},
    );
    expect(second.result.current.delegations).toHaveLength(1);
    expect(second.result.current.delegations[0]).toMatchObject({
      task: "Persistir esto",
      childSessionId: "s1",
      status: "running",
    });
  });

  test("tolera preferencias corruptas al montar", () => {
    const { result } = setup({}, {}, { [prefKeys.delegations("w1")]: "{roto" });
    expect(result.current.delegations).toEqual([]);
  });
});

describe("useChatDelegations — reconciliación al montar", () => {
  function storedActive(id: string, childSessionId: string): Record<string, string> {
    const delegation = makeChildDelegation({
      id,
      parentSessionId: "parent",
      childSessionId,
      status: "running",
      resultDelivered: false,
    });
    return { [prefKeys.delegations("w1")]: serializeDelegations([delegation]) };
  }

  test("una hija ya idle se marca succeeded y avisa al padre una vez", async () => {
    const { client, result } = setup(
      {
        runInfo: { "child-old": { cost: 0.4, idle: true } },
        messagesBySession: {
          "child-old": [
            {
              type: "assistant",
              id: "a1",
              content: [{ type: "text", text: "Terminó antes de cerrar la app." }],
            },
          ],
        },
      },
      {},
      storedActive("del-old", "child-old"),
    );
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("succeeded"));
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(client.session.get).toHaveBeenCalledWith({ sessionID: "child-old" });
    expect(client.message.list).toHaveBeenCalledWith({
      sessionID: "child-old",
      limit: 10,
      order: "desc",
    });
    expect(result.current.delegations[0]).toMatchObject({
      summary: "Terminó antes de cerrar la app.",
      cost: 0.4,
      error: null,
      deliveryError: null,
    });
    expect(client.session.prompt).toHaveBeenCalledTimes(1);
    expect(client.session.prompt).toHaveBeenCalledWith(
      expect.objectContaining({ sessionID: "parent", delivery: "queue" }),
    );
    const text = vi.mocked(client.session.prompt).mock.calls[0]?.[0].text ?? "";
    expect(text).toContain("Terminó antes de cerrar la app.");
  });

  test("una hija con outcome failed se marca failed con error y avisa al padre", async () => {
    const { client, result } = setup(
      {
        runInfo: { "child-fail": { cost: 0.2, outcome: "failed", idle: false } },
        messagesBySession: { "child-fail": [] },
      },
      {},
      storedActive("del-fail", "child-fail"),
    );
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("failed"));
    await waitFor(() => expect(result.current.delegations[0]?.resultDelivered).toBe(true));
    expect(result.current.delegations[0]?.error).toBe("La ejecución falló");
    expect(client.session.prompt).toHaveBeenCalledTimes(1);
    const text = vi.mocked(client.session.prompt).mock.calls[0]?.[0].text ?? "";
    expect(text).toContain("estado «failed»");
    expect(text).toContain("## Error\nLa ejecución falló");
  });

  test("un outcome cerrado distinto de failed/interrupted también se marca failed", async () => {
    const { result } = setup(
      {
        runInfo: { "child-cancelled": { cost: 0.1, outcome: "cancelled", idle: false } },
        messagesBySession: { "child-cancelled": [] },
      },
      {},
      storedActive("del-cancelled", "child-cancelled"),
    );
    await waitFor(() => expect(result.current.delegations[0]?.status).toBe("failed"));
    expect(result.current.delegations[0]?.error).toBe(
      "La ejecución terminó con estado «cancelled».",
    );
  });

  test("una hija que sigue corriendo permanece activa y sin aviso", async () => {
    const { client, result } = setup(
      {
        runInfo: { "child-run": { cost: 0.1, outcome: null, idle: false } },
        messagesBySession: { "child-run": [] },
      },
      {},
      storedActive("del-run", "child-run"),
    );
    await waitFor(() =>
      expect(client.session.get).toHaveBeenCalledWith({ sessionID: "child-run" }),
    );
    await act(async () => {
      await Promise.resolve();
    });
    expect(result.current.delegations[0]?.status).toBe("running");
    expect(result.current.delegations[0]?.resultDelivered).toBe(false);
    expect(result.current.delegations[0]?.error).toBeNull();
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("no reconcilia delegaciones recién creadas en esta montada", async () => {
    const { client, result } = setup({
      runInfo: { s1: { cost: 0, outcome: "succeeded", idle: true } },
      messagesBySession: { s1: [] },
    });
    await act(async () => {
      await result.current.delegate(draft());
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.session.get).not.toHaveBeenCalled();
    expect(result.current.delegations[0]?.status).toBe("running");
    expect(result.current.delegations[0]?.resultDelivered).toBe(false);
  });
});
