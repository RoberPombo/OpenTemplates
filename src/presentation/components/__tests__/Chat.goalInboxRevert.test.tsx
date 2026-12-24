import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { GoalDecisionResult } from "../../../domain/chat/goals";
import { makeFakeClient } from "../../../tests/fakes";
import { rawMessages, ready, renderChat } from "./chatTestHelper";

beforeEach(() => {
  localStorage.clear();
});

describe("Chat — objetivo de sesión", () => {
  async function createGoalViaDialog(
    user: ReturnType<typeof userEvent.setup>,
    client: ReturnType<typeof makeFakeClient>["client"],
  ) {
    await ready(client);
    await user.click(screen.getByRole("button", { name: "Definir un objetivo para la sesión" }));
    await user.type(screen.getByLabelText("Criterio de fin"), "deja los tests en verde");
    await user.click(screen.getByRole("button", { name: "Crear objetivo" }));
    await screen.findByText("deja los tests en verde");
  }

  test("al cerrar el turno evalúa con el modelo de decisión y continúa con el texto correcto", async () => {
    const user = userEvent.setup();
    const { client, hub } = renderChat({
      decisionResults: [
        {
          verdict: "continue",
          confidence: 0.9,
          cost: 0.001,
          tokens: { input: 10, output: 4 },
          error: null,
        },
      ],
    });
    await createGoalViaDialog(user, client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });

    await waitFor(() => expect(client.generate.decisions).toHaveBeenCalled());
    const request = vi.mocked(client.generate.decisions).mock.calls[0]?.[0];
    expect(request?.model).toEqual({ providerID: "opencode", id: "jev-1.13-free" });
    expect(request?.input[0]?.text).toContain("deja los tests en verde");
    expect(request?.questions[0]?.choices.map((choice) => choice.value)).toEqual([
      "continue",
      "done",
      "blocked",
    ]);

    await waitFor(() => expect(client.session.prompt).toHaveBeenCalled());
    const prompt = vi.mocked(client.session.prompt).mock.calls.at(-1)?.[0];
    expect(prompt).toMatchObject({ sessionID: "s1" });
    expect(prompt?.text).toContain("Continúa con el objetivo: «deja los tests en verde»");
    expect(prompt?.text).toContain("1 de 5 turnos");
  });

  test("no evalúa si hay un permiso pendiente", async () => {
    const user = userEvent.setup();
    const { client, hub } = renderChat({
      permissions: [{ id: "per_1", sessionID: "s1", action: "bash", resources: ["pnpm test"] }],
    });
    await createGoalViaDialog(user, client);
    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(client.permission.list).toHaveBeenCalled());
    expect(client.generate.decisions).not.toHaveBeenCalled();
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("cumplido: para el bucle y avisa", async () => {
    localStorage.setItem("opentemplates:notifications", "1");
    const decisions: GoalDecisionResult[] = [
      {
        verdict: "done",
        confidence: 0.97,
        cost: 0.001,
        tokens: { input: 8, output: 2 },
        error: null,
      },
    ];
    const user = userEvent.setup();
    const { client, hub, notifications } = renderChat({ decisionResults: decisions });
    await createGoalViaDialog(user, client);
    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(client.generate.decisions).toHaveBeenCalled());
    expect(screen.getByText("cumplido")).toBeInTheDocument();
    await waitFor(() =>
      expect(
        notifications.notify.mock.calls.some(([input]) =>
          input.title.includes("Objetivo cumplido"),
        ),
      ).toBe(true),
    );
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("parar el turno a mano pausa el objetivo y lo persiste", async () => {
    const user = userEvent.setup();
    const { client, hub } = renderChat({ sessions: [{ id: "s1", title: "Sesión", cost: 0 }] });
    await createGoalViaDialog(user, client);
    await act(async () => {
      hub.push({ type: "session.execution.started", data: { sessionID: "s1" } });
    });
    await user.click(screen.getByRole("button", { name: "Parar" }));
    await waitFor(() => {
      const stored = JSON.parse(localStorage.getItem("opentemplates:goal:w1:s1") ?? "{}");
      expect(stored.status).toBe("paused");
    });
    expect(screen.getByText("pausado")).toBeInTheDocument();
  });
});

describe("Chat — mensajes pendientes del inbox", () => {
  test("con el agente trabajando, enviar encola como steer y pinta el pendiente", async () => {
    const user = userEvent.setup();
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.execution.started", data: { sessionID: "s1" } });
    });
    await user.type(screen.getByPlaceholderText(/Planifica/), "sigue con los tests");
    await user.click(screen.getByRole("button", { name: "Enviar" }));

    await waitFor(() =>
      expect(client.session.prompt).toHaveBeenCalledWith({
        sessionID: "s1",
        text: "sigue con los tests",
        delivery: "steer",
      }),
    );
    expect(await screen.findByText("sigue con los tests")).toBeInTheDocument();
    expect(screen.getByText("Siguiente paso")).toBeInTheDocument();
  });

  test("el pendiente se puede pasar a cola, editar o quitar", async () => {
    const user = userEvent.setup();
    const pending = { id: "msg_p", text: "pendiente", delivery: "steer" as const };
    const { client, hub } = renderChat({ inbox: [pending] });
    await ready(client);
    await waitFor(() => expect(screen.getByText("Siguiente paso")).toBeInTheDocument());

    await user.click(screen.getByRole("button", { name: "Cambiar entrega de «pendiente»" }));
    await waitFor(() =>
      expect(client.inbox.update).toHaveBeenCalledWith({
        sessionID: "s1",
        inboxID: "msg_p",
        delivery: "queue",
      }),
    );
    expect(await screen.findByText("Tras la respuesta")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Editar mensaje pendiente «pendiente»" }));
    await waitFor(() =>
      expect(client.inbox.cancel).toHaveBeenCalledWith({ sessionID: "s1", inboxID: "msg_p" }),
    );
    expect(await screen.findByDisplayValue("pendiente")).toBeInTheDocument();
    expect(screen.queryByText("Tras la respuesta")).toBeNull();

    expect(hub.active).toBeGreaterThan(0);
  });

  test("los eventos enqueued/delivered/delivery.changed mantienen la tira al día", async () => {
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "session.inbox.enqueued",
        data: {
          sessionID: "s1",
          inboxID: "msg_e",
          item: { type: "user", delivery: "steer", payload: { text: "desde evento" } },
        },
      });
    });
    expect(await screen.findByText("desde evento")).toBeInTheDocument();

    await act(async () => {
      hub.push({
        type: "session.inbox.delivery.changed",
        data: { sessionID: "s1", inboxID: "msg_e", delivery: "queue" },
      });
    });
    expect(await screen.findByText("Tras la respuesta")).toBeInTheDocument();

    await act(async () => {
      hub.push({
        type: "session.inbox.delivered",
        data: { sessionID: "s1", inboxID: "msg_e" },
      });
    });
    await waitFor(() => expect(screen.queryByText("desde evento")).toBeNull());
    expect(client.message.list).toHaveBeenCalled();
  });

  test("un enqueued normal en reposo (queue) no se pinta como pendiente", async () => {
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "session.inbox.enqueued",
        data: {
          sessionID: "s1",
          inboxID: "msg_normal",
          item: { type: "user", delivery: "queue", payload: { text: "envío normal" } },
        },
      });
    });
    expect(screen.queryByText("envío normal")).toBeNull();
  });
});

describe("Chat — rebobinar conversación", () => {
  test("rebobinar oculta el mensaje y los siguientes y devuelve el texto al composer", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ messages: rawMessages });
    await ready(client);
    await screen.findByText("respuesta");

    await user.click(screen.getByRole("button", { name: "Rebobinar aquí" }));

    await waitFor(() =>
      expect(client.session.revert.stage).toHaveBeenCalledWith({
        sessionID: "s1",
        messageID: "u1",
        files: false,
      }),
    );
    expect(screen.queryByText("respuesta")).toBeNull();
    expect(screen.getByDisplayValue("hola")).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Conversación rebobinada" })).toBeInTheDocument();
    expect(screen.getByText(/2 mensajes ocultos/)).toBeInTheDocument();
  });

  test("restaurar llama a revert.clear y devuelve los mensajes a la vista", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ messages: rawMessages });
    await ready(client);
    await screen.findByText("respuesta");

    await user.click(screen.getByRole("button", { name: "Rebobinar aquí" }));
    await screen.findByRole("region", { name: "Conversación rebobinada" });

    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    await waitFor(() =>
      expect(client.session.revert.clear).toHaveBeenCalledWith({ sessionID: "s1" }),
    );
    expect(await screen.findByText("respuesta")).toBeInTheDocument();
    expect(screen.queryByRole("region", { name: "Conversación rebobinada" })).toBeNull();
  });

  test("enviar con un revert marcado lo confirma y limpia el tramo antes del prompt", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ messages: rawMessages });
    await ready(client);
    await screen.findByText("respuesta");

    await user.click(screen.getByRole("button", { name: "Rebobinar aquí" }));
    await screen.findByRole("region", { name: "Conversación rebobinada" });

    const textarea = screen.getByPlaceholderText(/Planifica/);
    await user.clear(textarea);
    await user.type(textarea, "nuevo prompt");
    await user.click(screen.getByRole("button", { name: "Enviar" }));

    await waitFor(() =>
      expect(client.session.revert.commit).toHaveBeenCalledWith({ sessionID: "s1" }),
    );
    expect(client.session.prompt).toHaveBeenCalledWith({
      sessionID: "s1",
      text: "nuevo prompt",
    });
    expect(screen.queryByRole("region", { name: "Conversación rebobinada" })).toBeNull();
    expect(screen.queryByText("respuesta")).toBeNull();
    expect(screen.getByText("nuevo prompt")).toBeInTheDocument();
  });

  test("los eventos staged/cleared mantienen el corte al día", async () => {
    const { client, hub } = renderChat({ messages: rawMessages });
    await ready(client);
    await screen.findByText("respuesta");
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "session.revert.staged",
        data: { sessionID: "s1", revert: { messageID: "u1" } },
      });
    });
    expect(
      await screen.findByRole("region", { name: "Conversación rebobinada" }),
    ).toBeInTheDocument();
    expect(screen.queryByText("respuesta")).toBeNull();

    await act(async () => {
      hub.push({ type: "session.revert.cleared", data: { sessionID: "s1" } });
    });
    expect(await screen.findByText("respuesta")).toBeInTheDocument();
  });

  test("el evento committed limpia el corte y recarga el historial", async () => {
    const { client, hub } = renderChat({ messages: rawMessages });
    await ready(client);
    await screen.findByText("respuesta");
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "session.revert.staged",
        data: { sessionID: "s1", revert: { messageID: "u1" } },
      });
    });
    await screen.findByRole("region", { name: "Conversación rebobinada" });
    const calls = client.message.list.mock.calls.length;

    await act(async () => {
      hub.push({ type: "session.revert.committed", data: { sessionID: "s1", to: "u1" } });
    });
    await waitFor(() => expect(client.message.list.mock.calls.length).toBeGreaterThan(calls));
    expect(screen.queryByRole("region", { name: "Conversación rebobinada" })).toBeNull();
  });

  test("un corte ya marcado en el servidor se oculta al abrir la sesión", async () => {
    localStorage.setItem("opentemplates:session:w1", "previa");
    const { client } = renderChat({ messages: rawMessages, revertMessageID: "u1" });
    await waitFor(() => expect(client.session.get).toHaveBeenCalled());
    expect(
      await screen.findByRole("region", { name: "Conversación rebobinada" }),
    ).toBeInTheDocument();
    expect(screen.queryByText("respuesta")).toBeNull();
  });
});
