import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { makeWorkspace } from "../../../tests/fakes";
import { ready, renderChat } from "./chatTestHelper";

beforeEach(() => {
  localStorage.clear();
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
