import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Chat } from "../Chat";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { makeFakeClient, makeNotificationGateway, makeWorkspace } from "../../../tests/fakes";
import type { GoalDecisionResult } from "../../../domain/chat/goals";

// Caracterización del comportamiento interactivo de Chat con un cliente fake.
// Protege el cableado del reducer de streaming (fase 1) y del hook (fase 2).

const rawMessages = [
  { type: "user", id: "u1", text: "hola", time: { created: 1 } },
  {
    type: "assistant",
    id: "a1",
    content: [{ type: "text", text: "respuesta" }],
    time: { created: 2 },
  },
];

function renderChat(
  options: Parameters<typeof makeFakeClient>[0] = {},
  workspace = makeWorkspace(),
  props: {
    onWorkspaceActivity?: (workspaceId: string) => void;
    notifications?: ReturnType<typeof makeNotificationGateway>;
    openSessionId?: string | null;
    onSessionOpened?: () => void;
  } = {},
) {
  const { client, hub } = makeFakeClient(options);
  const notifications = props.notifications ?? makeNotificationGateway();
  const root = new CompositionRoot({
    notifications,
  });
  const view = render(
    <AppProvider root={root}>
      <Chat
        client={client as unknown as ChatServer}
        workspace={workspace}
        onWorkspaceActivity={props.onWorkspaceActivity}
        openSessionId={props.openSessionId}
        onSessionOpened={props.onSessionOpened}
      />
    </AppProvider>,
  );
  return { client, hub, view, notifications };
}

async function ready(client: ReturnType<typeof makeFakeClient>["client"]) {
  await screen.findByPlaceholderText(/Planifica/);
  await waitFor(() => expect(client.session.create).toHaveBeenCalled());
}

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

describe("Chat — permisos y preguntas del agente", () => {
  const pendingPermission = {
    id: "per_1",
    sessionID: "s1",
    action: "bash",
    resources: ["rm -rf dist"],
    message: "Necesito limpiar el build",
  };

  const pendingForm = {
    id: "frm_1",
    sessionID: "s1",
    title: "¿Qué entorno preparo?",
    fields: [{ key: "entorno", type: "string" as const, title: "Entorno", required: true }],
  };

  test("carga los pendientes al montar y responde un permiso", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ permissions: [pendingPermission] });
    await ready(client);

    expect(client.permission.list).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(client.form.list).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(await screen.findByText("Ejecutar un comando")).toBeInTheDocument();
    expect(screen.getByText("rm -rf dist")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Permitir una vez" }));
    await waitFor(() =>
      expect(client.permission.reply).toHaveBeenCalledWith({
        sessionID: "s1",
        requestID: "per_1",
        decision: "once",
      }),
    );
    await waitFor(() => expect(screen.queryByText("Ejecutar un comando")).toBeNull());
  });

  test("un evento permission.asked abre el dock y replied lo cierra", async () => {
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "permission.asked",
        data: {
          id: "per_2",
          sessionID: "s1",
          action: "read",
          resources: ["config.env"],
        },
      });
    });
    expect(await screen.findByText("Leer un archivo")).toBeInTheDocument();

    await act(async () => {
      hub.push({
        type: "permission.replied",
        data: { sessionID: "s1", requestID: "per_2", reply: "reject" },
      });
    });
    await waitFor(() => expect(screen.queryByText("Leer un archivo")).toBeNull());
  });

  test("un formulario pendiente se responde y desaparece del dock", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ forms: [pendingForm] });
    await ready(client);

    expect(await screen.findByText("¿Qué entorno preparo?")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Responder" })).toBeDisabled();

    await user.type(screen.getByLabelText(/Entorno/), "dev");
    await user.click(screen.getByRole("button", { name: "Responder" }));

    await waitFor(() =>
      expect(client.form.reply).toHaveBeenCalledWith({
        sessionID: "s1",
        formID: "frm_1",
        answer: { entorno: "dev" },
      }),
    );
    await waitFor(() => expect(screen.queryByText("¿Qué entorno preparo?")).toBeNull());
  });

  test("un evento form.created abre la pregunta y form.cancelled la cierra", async () => {
    const { client, hub } = renderChat();
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({
        type: "form.created",
        data: {
          form: {
            id: "frm_2",
            sessionID: "s1",
            title: "Elige un nombre",
            fields: [{ key: "nombre", type: "string", title: "Nombre", required: true }],
          },
        },
      });
    });
    expect(await screen.findByText("Elige un nombre")).toBeInTheDocument();

    await act(async () => {
      hub.push({ type: "form.cancelled", data: { id: "frm_2", sessionID: "s1" } });
    });
    await waitFor(() => expect(screen.queryByText("Elige un nombre")).toBeNull());
  });
});

describe("Chat — notificaciones nativas", () => {
  const sessions = [
    { id: "s1", title: "Diseño de API", time: { created: 1, updated: 2 }, cost: 0 },
  ];

  function focusOn(focused: boolean) {
    return vi.spyOn(document, "hasFocus").mockReturnValue(focused);
  }

  beforeEach(() => {
    localStorage.setItem("opentemplates:notifications", "1");
    focusOn(false);
  });

  afterEach(() => {
    vi.restoreAllMocks();
  });

  test("avisa del turno terminado con workspace y sesión si no hay foco", async () => {
    const onWorkspaceActivity = vi.fn();
    const { client, hub, notifications } = renderChat({ sessions }, makeWorkspace(), {
      onWorkspaceActivity,
    });
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });

    await waitFor(() =>
      expect(notifications.notify).toHaveBeenCalledWith({
        title: "Demo · Diseño de API",
        body: "Turno terminado",
        workspaceId: "w1",
      }),
    );
    expect(onWorkspaceActivity).toHaveBeenCalledWith("w1");
  });

  test("con la ventana enfocada no avisa ni marca el workspace", async () => {
    focusOn(true);
    const onWorkspaceActivity = vi.fn();
    const { client, hub, notifications } = renderChat({ sessions }, makeWorkspace(), {
      onWorkspaceActivity,
    });
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });

    expect(notifications.notify).not.toHaveBeenCalled();
    expect(onWorkspaceActivity).not.toHaveBeenCalled();
  });

  test("con la preferencia desactivada no avisa", async () => {
    localStorage.setItem("opentemplates:notifications", "0");
    const { client, hub, notifications } = renderChat({ sessions });
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });

    expect(notifications.notify).not.toHaveBeenCalled();
  });

  test("un permiso pendiente avisa una sola vez aunque se reenvíe", async () => {
    const { client, hub, notifications } = renderChat({ sessions });
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    const asked = {
      type: "permission.asked",
      data: { id: "per_9", sessionID: "s1", action: "bash", resources: ["pnpm test"] },
    };
    await act(async () => {
      hub.push(asked);
      hub.push(asked);
    });

    await waitFor(() => expect(notifications.notify).toHaveBeenCalledTimes(1));
    expect(notifications.notify).toHaveBeenCalledWith({
      title: "Demo · Diseño de API",
      body: "Esperando tu aprobación",
      workspaceId: "w1",
    });
  });

  test("throttling: dos turnos seguidos generan un solo aviso", async () => {
    const { client, hub, notifications } = renderChat({ sessions });
    await ready(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
      hub.push({ type: "session.idle", data: { sessionID: "s1" } });
    });

    await waitFor(() => expect(notifications.notify).toHaveBeenCalledTimes(1));
  });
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

describe("Chat — todos del agente", () => {
  const messagesWithTodos = [
    { type: "user", id: "u1", text: "hazlo", time: { created: 1 } },
    {
      type: "assistant",
      id: "a1",
      content: [
        { type: "text", text: "voy" },
        {
          type: "tool",
          id: "todo-1",
          name: "todowrite",
          state: {
            status: "completed",
            input: {
              todos: [
                { content: "Leer", status: "completed" },
                { content: "Escribir", status: "in_progress" },
              ],
            },
          },
        },
      ],
      time: { created: 2 },
    },
  ];

  test("con el flag apagado no pinta el pill aunque haya todowrite en el historial", async () => {
    const { client } = renderChat({ messages: messagesWithTodos });
    await ready(client);
    await screen.findByText("voy");
    expect(screen.queryByRole("button", { name: /Todos/ })).not.toBeInTheDocument();
  });

  test("con el flag activo pinta el progreso y la lista expandible", async () => {
    const user = userEvent.setup();
    renderChat({ messages: messagesWithTodos }, makeWorkspace({ experimentalTodo: true }));
    await screen.findByText("voy");

    const pill = await screen.findByRole("button", { name: /Todos/ });
    expect(pill).toHaveTextContent("1/2");
    await user.click(pill);
    expect(screen.getByText("Leer")).toBeInTheDocument();
    expect(screen.getByText("Escribir")).toBeInTheDocument();
  });
});

describe("Chat — Code Mode", () => {
  const messagesWithExecute = [
    { type: "user", id: "u1", text: "lee y dime", time: { created: 1 } },
    {
      type: "assistant",
      id: "a1",
      content: [
        { type: "text", text: "hecho" },
        {
          type: "tool",
          id: "exec-1",
          name: "execute",
          state: {
            status: "completed",
            input: {
              code: "const [a, b] = await Promise.all([read('package.json'), read('README.md')]);\nreturn { a, b };",
            },
            content: [{ type: "text", text: '{"ok":true}' }],
            metadata: {
              toolCalls: [
                { tool: "read", status: "completed", input: { path: "package.json" } },
                { tool: "read", status: "completed", input: { path: "README.md" } },
              ],
            },
          },
        },
      ],
      time: { created: 2 },
    },
  ];

  test("la fila execute enseña llamadas, código y resultado al desplegarla", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({ messages: messagesWithExecute });
    await ready(client);
    await screen.findByText("hecho");

    await user.click(screen.getByText(/Actividad/));
    expect(screen.getByText(/2 llamadas/)).toBeInTheDocument();

    await user.click(screen.getByText("Llamadas"));
    expect(screen.getByText("package.json")).toBeInTheDocument();
    expect(screen.getByText("README.md")).toBeInTheDocument();

    await user.click(screen.getByText("Código"));
    expect(screen.getByText(/Promise\.all/)).toBeInTheDocument();

    await user.click(screen.getByText("Resultado"));
    expect(screen.getByText('{"ok":true}')).toBeInTheDocument();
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
