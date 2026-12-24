import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { makeWorkspace } from "../../../tests/fakes";
import { rawMessages, ready, renderChat } from "./chatTestHelper";

beforeEach(() => {
  localStorage.clear();
});

describe("Chat — sesión y carga", () => {
  test("crea sesión al montar, persiste el id y carga los mensajes", async () => {
    const { client } = renderChat({ messages: rawMessages });
    await waitFor(() =>
      expect(client.session.create).toHaveBeenCalledWith({
        location: { directory: "/tmp/demo" },
        title: "Chat · Demo",
      }),
    );
    expect(await screen.findByText("hola")).toBeInTheDocument();
    expect(screen.getByText("respuesta")).toBeInTheDocument();
    await waitFor(() => expect(localStorage.getItem("opentemplates:session:w1")).toBe("s1"));
  });

  test("pasa el modelo del perfil al crear la sesión", async () => {
    const { client } = renderChat(
      { messages: rawMessages },
      makeWorkspace({ model: "anthropic/claude" }),
    );
    await waitFor(() =>
      expect(client.session.create).toHaveBeenCalledWith({
        location: { directory: "/tmp/demo" },
        title: "Chat · Demo",
        model: { id: "claude", providerID: "anthropic" },
      }),
    );
  });

  test("reutiliza la sesión guardada en localStorage", async () => {
    localStorage.setItem("opentemplates:session:w1", "previa");
    const { client } = renderChat({ messages: rawMessages });
    await screen.findByText("hola");
    expect(client.session.create).not.toHaveBeenCalled();
    expect(client.message.list).toHaveBeenCalledWith(
      expect.objectContaining({ sessionID: "previa" }),
    );
  });

  test("abre una sesión externa (corrida) como cualquier otra", async () => {
    localStorage.setItem("opentemplates:session:w1", "previa");
    const onSessionOpened = vi.fn();
    const { client } = renderChat(
      {
        messagesBySession: {
          "ses-carrera": [{ type: "user", id: "u9", text: "desde la carrera" }],
        },
      },
      makeWorkspace(),
      { openSessionId: "ses-carrera", onSessionOpened },
    );
    expect(await screen.findByText("desde la carrera")).toBeInTheDocument();
    expect(client.message.list).toHaveBeenCalledWith(
      expect.objectContaining({ sessionID: "ses-carrera" }),
    );
    expect(localStorage.getItem("opentemplates:session:w1")).toBe("ses-carrera");
    expect(onSessionOpened).toHaveBeenCalled();
  });
});

describe("Chat — envío", () => {
  test("envía el prompt con modelo y agente seleccionados y pinta el mensaje local", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await ready(client);

    await user.type(screen.getByPlaceholderText(/Planifica/), "construye algo");
    await user.click(screen.getByRole("button", { name: "Enviar" }));

    await waitFor(() =>
      expect(client.session.prompt).toHaveBeenCalledWith({
        sessionID: "s1",
        text: "construye algo",
      }),
    );
    expect(client.session.switchModel).toHaveBeenCalledWith({
      sessionID: "s1",
      model: { id: "claude", providerID: "anthropic" },
    });
    expect(client.session.switchAgent).toHaveBeenCalledWith({ sessionID: "s1", agent: "build" });
    expect(screen.getByText("construye algo")).toBeInTheDocument();
  });

  test("el modelo guardado gana al del workspace", async () => {
    localStorage.setItem("opentemplates:model:w1", "openai/gpt");
    renderChat({}, makeWorkspace({ model: "anthropic/claude" }));
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("GPT"),
    );
  });
});

describe("Chat — comandos y skills", () => {
  const commands = [
    { name: "review", description: "Revisa cambios" },
    { name: "init", description: "Prepara AGENTS.md" },
  ];

  test("abre el menú con «/», filtra, navega con flechas y elige con Enter", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ commands });
    await ready(client);
    await waitFor(() => expect(client.command.list).toHaveBeenCalled());
    const textarea = screen.getByPlaceholderText(/Planifica/);

    await user.type(textarea, "/");
    expect(await screen.findByRole("listbox", { name: "Comandos y skills" })).toBeInTheDocument();
    expect(screen.getAllByRole("option").map((option) => option.textContent)).toEqual([
      "/initcomandoPrepara AGENTS.md",
      "/reviewcomandoRevisa cambios",
    ]);
    expect(textarea).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByRole("status")).toHaveTextContent("2 resultados");

    await user.type(textarea, "review");
    await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(1));
    expect(screen.getByRole("status")).toHaveTextContent("1 resultado para «review»");

    await user.keyboard("{ArrowDown}{Enter}");
    expect(await screen.findByLabelText("Quitar comando /review")).toBeInTheDocument();
    expect(screen.queryByRole("listbox")).toBeNull();

    await user.type(textarea, "rama main");
    await user.click(screen.getByRole("button", { name: "Enviar" }));
    await waitFor(() =>
      expect(client.session.command).toHaveBeenCalledWith({
        sessionID: "s1",
        name: "review",
        text: "rama main",
      }),
    );
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("un comando escrito a mano se envía con session.command", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ commands });
    await ready(client);
    await waitFor(() => expect(client.command.list).toHaveBeenCalled());

    await user.type(screen.getByPlaceholderText(/Planifica/), "/review rama main");
    await user.click(screen.getByRole("button", { name: "Enviar" }));
    await waitFor(() =>
      expect(client.session.command).toHaveBeenCalledWith({
        sessionID: "s1",
        name: "review",
        text: "rama main",
      }),
    );
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("Escape cierra el menú sin enviar", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ commands });
    await ready(client);
    await waitFor(() => expect(client.command.list).toHaveBeenCalled());

    await user.type(screen.getByPlaceholderText(/Planifica/), "/");
    expect(await screen.findByRole("listbox")).toBeInTheDocument();
    await user.keyboard("{Escape}");
    await waitFor(() => expect(screen.queryByRole("listbox")).toBeNull());
    expect(client.session.prompt).not.toHaveBeenCalled();
    expect(client.session.command).not.toHaveBeenCalled();
  });

  test("ofrece las skills permitidas y las envía como adjuntas al comando", async () => {
    const user = userEvent.setup();
    const workspace = makeWorkspace({
      skills: [
        { id: "testing", path: "/skills/testing" },
        { id: "prohibida", path: "/skills/prohibida" },
      ],
      disabledSkills: ["prohibida"],
    });
    const { client } = renderChat(
      {
        commands,
        skillsCatalog: [
          { id: "testing", name: "Testing", description: "Diseña pruebas" },
          { id: "prohibida", name: "Prohibida", description: "No disponible" },
        ],
      },
      workspace,
    );
    await ready(client);
    await waitFor(() => expect(client.skill.list).toHaveBeenCalled());

    const textarea = screen.getByPlaceholderText(/Planifica/);
    await user.type(textarea, "/");
    const listbox = await screen.findByRole("listbox");
    expect(listbox).toHaveTextContent("Skills");
    expect(screen.getByRole("option", { name: /Testing/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /Prohibida/ })).toBeNull();

    await user.click(screen.getByRole("option", { name: /review/i }));
    await user.type(textarea, "/test");
    await user.click(await screen.findByRole("option", { name: /Testing/ }));
    expect(await screen.findByLabelText("Quitar skill Testing")).toBeInTheDocument();

    await user.type(textarea, "revisa esto");
    await user.click(screen.getByRole("button", { name: "Enviar" }));
    await waitFor(() =>
      expect(client.session.command).toHaveBeenCalledWith({
        sessionID: "s1",
        name: "review",
        text: "revisa esto",
        skills: [{ id: "testing" }],
      }),
    );
  });

  test("una skill sin comando se envía con session.prompt y skills", async () => {
    const user = userEvent.setup();
    const workspace = makeWorkspace({ skills: [{ id: "testing", path: "/skills/testing" }] });
    const { client } = renderChat(
      { skillsCatalog: [{ id: "testing", name: "Testing", description: "Diseña pruebas" }] },
      workspace,
    );
    await ready(client);
    await waitFor(() => expect(client.skill.list).toHaveBeenCalled());

    const textarea = screen.getByPlaceholderText(/Planifica/);
    await user.type(textarea, "/testing");
    await user.click(await screen.findByRole("option", { name: /Testing/ }));
    await user.type(textarea, "prueba esto");
    await user.click(screen.getByRole("button", { name: "Enviar" }));

    await waitFor(() =>
      expect(client.session.prompt).toHaveBeenCalledWith({
        sessionID: "s1",
        text: "prueba esto",
        skills: [{ id: "testing" }],
      }),
    );
    expect(client.session.command).not.toHaveBeenCalled();
  });
});

describe("Chat — streaming", () => {
  test("execution.started muestra Pensando, los deltas se acumulan y idle recarga", async () => {
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.execution.started", data: { sessionID: "s1" } });
    });
    expect(await screen.findByText("Pensando…")).toBeInTheDocument();

    await act(async () => {
      hub.push({
        type: "session.text.started",
        data: { sessionID: "s1", assistantMessageID: "m1" },
      });
      hub.push({
        type: "session.text.delta",
        data: { sessionID: "s1", assistantMessageID: "m1", delta: "Hola " },
      });
      hub.push({
        type: "session.text.delta",
        data: { sessionID: "s1", assistantMessageID: "m1", delta: "mundo" },
      });
    });
    expect(await screen.findByText("Hola mundo")).toBeInTheDocument();
    expect(screen.getByText("escribiendo…")).toBeInTheDocument();

    client.message.list.mockResolvedValue({
      data: [
        {
          type: "assistant",
          id: "a2",
          content: [{ type: "text", text: "Respuesta final" }],
          time: { created: 3 },
        },
      ],
    });
    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });
    expect(await screen.findByText("Respuesta final")).toBeInTheDocument();
    await waitFor(() => expect(screen.queryByText("Hola mundo")).toBeNull());
    expect(screen.getByRole("button", { name: "Enviar" })).toBeInTheDocument();
  });

  test("execution.failed muestra el mensaje de error", async () => {
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "session.execution.failed",
        data: { sessionID: "s1", error: { message: "boom" } },
      });
    });
    expect(await screen.findByText("boom")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Enviar" })).toBeInTheDocument();
  });

  test("Parar interrumpe la sesión y limpia el estado busy", async () => {
    const user = userEvent.setup();
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.execution.started", data: { sessionID: "s1" } });
    });
    await user.click(await screen.findByRole("button", { name: "Parar" }));
    await waitFor(() => expect(client.session.interrupt).toHaveBeenCalledWith({ sessionID: "s1" }));
    expect(screen.getByRole("button", { name: "Enviar" })).toBeInTheDocument();
  });

  test("la rama git se muestra y se actualiza por evento", async () => {
    const { client, hub } = renderChat({ branch: "feature-x" });
    await ready(client);
    expect(await screen.findByText("feature-x")).toBeInTheDocument();

    await act(async () => {
      hub.push({ type: "vcs.branch.updated", data: { branch: "feature-y" } });
    });
    expect(await screen.findByText("feature-y")).toBeInTheDocument();
  });
});

describe("Chat — bifurcar desde un mensaje", () => {
  test("continuar desde un mensaje bifurca con `before`", async () => {
    const user = userEvent.setup();
    localStorage.setItem("opentemplates:session:w1", "previa");
    const { client } = renderChat({ messages: rawMessages });
    await screen.findByText("hola");

    await user.click(
      screen.getAllByRole("button", { name: "Continuar desde aquí" })[0] as HTMLElement,
    );

    await waitFor(() =>
      expect(client.session.fork).toHaveBeenCalledWith({
        sessionID: "previa",
        before: "u1",
      }),
    );
  });

  test("no deja continuar desde un mensaje con el turno en curso", async () => {
    localStorage.setItem("opentemplates:session:w1", "previa");
    const { hub } = renderChat({ messages: rawMessages });
    await screen.findByText("hola");
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.execution.started", data: { sessionID: "previa" } });
    });
    await screen.findByText("Pensando…");

    for (const button of screen.getAllByRole("button", { name: "Continuar desde aquí" })) {
      expect(button).toBeDisabled();
    }
  });
});

describe("Chat — nueva conversación", () => {
  test("limpia la sesión guardada y crea una nueva", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ messages: rawMessages });
    await ready(client);
    await screen.findByText("hola");

    client.message.list.mockResolvedValue({ data: [] });
    await user.click(screen.getByRole("button", { name: "Nueva conversación" }));
    await waitFor(() => expect(client.session.create).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(localStorage.getItem("opentemplates:session:w1")).toBe("s2"));
    await waitFor(() => expect(screen.queryByText("hola")).toBeNull());
    expect(client.message.list).toHaveBeenCalledWith(expect.objectContaining({ sessionID: "s2" }));
  });
});
