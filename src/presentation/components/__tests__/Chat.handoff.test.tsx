import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { makeWorkspace } from "../../../tests/fakes";
import { rawMessages, ready, renderChat } from "./chatTestHelper";

beforeEach(() => {
  localStorage.clear();
});

async function settleInitialSelection(client: ReturnType<typeof renderChat>["client"]) {
  await ready(client);
  await waitFor(() =>
    expect(client.session.switchAgent).toHaveBeenCalledWith({ sessionID: "s1", agent: "build" }),
  );
  vi.mocked(client.session.switchModel).mockClear();
  vi.mocked(client.session.switchAgent).mockClear();
  vi.mocked(client.session.prompt).mockClear();
}

async function chooseTarget(
  user: ReturnType<typeof userEvent.setup>,
  modelName: RegExp,
  agentName: string,
) {
  await user.click(await screen.findByRole("combobox", { name: "Modelo destino" }));
  await user.click(await screen.findByRole("option", { name: modelName }));
  await user.click(await screen.findByRole("combobox", { name: "Agente destino" }));
  await user.click(await screen.findByRole("option", { name: agentName }));
}

describe("Chat — handoff entre modelos y agentes", () => {
  test("cambia modelo y agente, envía el prompt de handoff y actualiza la selección", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await settleInitialSelection(client);

    await user.click(screen.getByRole("button", { name: "Handoff" }));
    expect(screen.getByRole("dialog", { name: "Handoff de sesión" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Hacer handoff" })).toBeDisabled();

    await chooseTarget(user, /GPT/, "Plan");
    await user.type(
      screen.getByLabelText(/Nota de handoff/),
      "Decisiones: reutiliza el gateway. Pendiente: revisar el lint.",
    );
    expect(screen.getByRole("button", { name: "Hacer handoff" })).toBeEnabled();
    await user.click(screen.getByRole("button", { name: "Hacer handoff" }));

    await waitFor(() =>
      expect(client.session.switchModel).toHaveBeenCalledWith({
        sessionID: "s1",
        model: { id: "gpt", providerID: "openai" },
      }),
    );
    expect(client.session.switchAgent).toHaveBeenCalledWith({
      sessionID: "s1",
      agent: "plan",
    });
    await waitFor(() => expect(client.session.prompt).toHaveBeenCalled());
    const prompt = vi.mocked(client.session.prompt).mock.calls.at(-1)?.[0];
    expect(prompt).toMatchObject({ sessionID: "s1" });
    expect(prompt?.text).toContain("Handoff de sesión");
    expect(prompt?.text).toContain("modelo «GPT»");
    expect(prompt?.text).toContain("agente «Plan»");
    expect(prompt?.text).toContain("Decisiones: reutiliza el gateway.");

    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Handoff de sesión" })).not.toBeInTheDocument(),
    );
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("GPT"),
    );
    expect(screen.getByRole("combobox", { name: "Agente" })).toHaveTextContent("Plan");
    await waitFor(() => expect(localStorage.getItem("opentemplates:model:w1")).toBe("openai/gpt"));
    expect(localStorage.getItem("opentemplates:agent:w1")).toBe("plan");
    expect(screen.getByText(/Decisiones: reutiliza el gateway/)).toBeInTheDocument();
  });

  test("cancelar cierra el diálogo sin llamar al gateway", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await settleInitialSelection(client);

    await user.click(screen.getByRole("button", { name: "Handoff" }));
    await chooseTarget(user, /GPT/, "Plan");
    await user.click(screen.getByRole("button", { name: "Cancelar" }));

    expect(screen.queryByRole("dialog", { name: "Handoff de sesión" })).not.toBeInTheDocument();
    expect(client.session.switchModel).not.toHaveBeenCalled();
    expect(client.session.switchAgent).not.toHaveBeenCalled();
    expect(client.session.prompt).not.toHaveBeenCalled();
  });

  test("con solo nota no cambia modelo ni agente pero envía el prompt", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await settleInitialSelection(client);

    await user.click(screen.getByRole("button", { name: "Handoff" }));
    await user.type(screen.getByLabelText(/Nota de handoff/), "Sigue con los tests");
    await user.click(screen.getByRole("button", { name: "Hacer handoff" }));

    await waitFor(() => expect(client.session.prompt).toHaveBeenCalled());
    expect(client.session.switchModel).not.toHaveBeenCalled();
    expect(client.session.switchAgent).not.toHaveBeenCalled();
    expect(vi.mocked(client.session.prompt).mock.calls.at(-1)?.[0].text).toContain(
      "Sigue con los tests",
    );
  });

  test("se deshabilita sin sesión y con un turno en curso", async () => {
    const { client, hub } = renderChat();
    const button = screen.getByRole("button", { name: "Handoff" });
    expect(button).toBeDisabled();

    await settleInitialSelection(client);
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));
    expect(screen.getByRole("button", { name: "Handoff" })).toBeEnabled();

    await act(async () => {
      hub.push({ type: "session.execution.started", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(screen.getByRole("button", { name: "Handoff" })).toBeDisabled());
  });

  test("se deshabilita con un revert marcado o un mensaje pendiente", async () => {
    const user = userEvent.setup();
    const first = renderChat({ messages: rawMessages });
    await settleInitialSelection(first.client);
    await screen.findByText("respuesta");

    await user.click(screen.getByRole("button", { name: "Rebobinar aquí" }));
    await screen.findByRole("region", { name: "Conversación rebobinada" });
    expect(screen.getByRole("button", { name: "Handoff" })).toBeDisabled();
    first.view.unmount();

    const pending = { id: "msg_p", text: "pendiente", delivery: "steer" as const };
    renderChat({ inbox: [pending] });
    await screen.findByText("Siguiente paso");
    expect(screen.getByRole("button", { name: "Handoff" })).toBeDisabled();
  });

  test("expone la escalada de la política, rellena la nota y confirma con ese modelo", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({}, makeWorkspace(), {
      modelPolicy: { escalation: "openai/gpt" },
    });
    await settleInitialSelection(client);

    await user.click(screen.getByRole("button", { name: "Handoff" }));
    await user.click(await screen.findByRole("button", { name: "Escalar a GPT" }));

    expect(screen.getByRole("combobox", { name: "Modelo destino" })).toHaveValue("GPT");
    const note = screen.getByLabelText(/Nota de handoff/);
    expect(note).toHaveValue("Escalada tras fallo o bloqueo del intento anterior.");
    await user.type(note, " Revisa el diff.");
    await user.click(screen.getByRole("button", { name: "Hacer handoff" }));

    await waitFor(() =>
      expect(client.session.switchModel).toHaveBeenCalledWith({
        sessionID: "s1",
        model: { id: "gpt", providerID: "openai" },
      }),
    );
    await waitFor(() => expect(client.session.prompt).toHaveBeenCalled());
    expect(vi.mocked(client.session.prompt).mock.calls.at(-1)?.[0].text).toContain(
      "Escalada tras fallo o bloqueo del intento anterior. Revisa el diff.",
    );
  });

  test("no muestra escalada si la política no la define o coincide con el modelo actual", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({}, makeWorkspace(), {
      modelPolicy: { escalation: "anthropic/claude" },
    });
    await settleInitialSelection(client);

    await user.click(screen.getByRole("button", { name: "Handoff" }));
    expect(screen.getByRole("dialog", { name: "Handoff de sesión" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: /^Escalar a / })).not.toBeInTheDocument();
  });

  test("muestra el error inline y no cierra el diálogo si falla el cambio", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await settleInitialSelection(client);
    vi.mocked(client.session.switchModel).mockRejectedValueOnce(new Error("sin red"));

    await user.click(screen.getByRole("button", { name: "Handoff" }));
    await chooseTarget(user, /GPT/, "Plan");
    await user.type(screen.getByLabelText(/Nota de handoff/), "nota");
    await user.click(screen.getByRole("button", { name: "Hacer handoff" }));

    expect(await screen.findByRole("alert")).toHaveTextContent("sin red");
    expect(screen.getByRole("dialog", { name: "Handoff de sesión" })).toBeInTheDocument();
    expect(client.session.switchAgent).not.toHaveBeenCalled();
    expect(client.session.prompt).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("Claude"),
    );
    expect(screen.getByRole("combobox", { name: "Agente" })).toHaveTextContent("Build");
  });
});
