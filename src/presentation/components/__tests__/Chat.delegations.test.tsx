import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { prefKeys } from "../../../domain/repositories/Preferences";
import { createDelegation, serializeDelegations } from "../../../domain/delegation/delegation";
import { makeWorkspace } from "../../../tests/fakes";
import { ready, renderChat } from "./chatTestHelper";

beforeEach(() => {
  localStorage.clear();
});

async function readyToDelegate(client: ReturnType<typeof renderChat>["client"]) {
  await ready(client);
  await waitFor(() => expect(screen.getByRole("button", { name: "Delegar" })).toBeEnabled());
}

describe("Chat — delegación acotada", () => {
  test("el flujo feliz crea la hija, muestra el panel y devuelve el resultado al padre", async () => {
    const user = userEvent.setup();
    const { client, hub } = renderChat({
      messagesBySession: {
        s2: [
          {
            type: "assistant",
            id: "a1",
            content: [{ type: "text", text: "Resumen de la sesión hija." }],
          },
        ],
      },
      runInfo: { s2: { cost: 0.2, outcome: "succeeded" } },
    });
    await readyToDelegate(client);

    await user.click(screen.getByRole("button", { name: "Delegar" }));
    expect(screen.getByRole("dialog", { name: "Delegar tarea" })).toBeInTheDocument();
    await user.type(screen.getByLabelText("Tarea"), "Revisa el parser");
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));

    await waitFor(() =>
      expect(client.session.create).toHaveBeenCalledWith(
        expect.objectContaining({
          parentID: "s1",
          location: { directory: "/tmp/demo" },
          metadata: expect.objectContaining({
            "opentemplates.delegation": expect.objectContaining({
              parentSessionId: "s1",
              depth: 1,
              maxDepth: 2,
            }),
          }),
        }),
      ),
    );
    const child = vi.mocked(client.session.create).mock.calls.at(-1)?.[0];
    expect(child?.title).toContain("Delegación · Revisa el parser");
    expect(client.session.prompt).toHaveBeenCalledWith(
      expect.objectContaining({ sessionID: "s2" }),
    );
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Delegar tarea" })).not.toBeInTheDocument(),
    );

    const panel = await screen.findByRole("region", { name: "Delegaciones" });
    expect(within(panel).getByText("En curso")).toBeInTheDocument();
    expect(within(panel).getByText("Revisa el parser")).toBeInTheDocument();
    expect(localStorage.getItem(prefKeys.delegations("w1"))).toContain("Revisa el parser");
    await waitFor(() => expect(hub.active).toBeGreaterThan(0));

    await act(async () => {
      hub.push({ type: "session.idle", data: { sessionID: "s2" } });
    });
    await waitFor(() => expect(within(panel).getByText("Completada")).toBeInTheDocument());
    expect(within(panel).getByText("Resumen de la sesión hija.")).toBeInTheDocument();
    const parentPrompt = vi
      .mocked(client.session.prompt)
      .mock.calls.map((call) => call[0])
      .find((input) => input.sessionID === "s1");
    expect(parentPrompt).toMatchObject({ sessionID: "s1", delivery: "queue" });
    expect(parentPrompt?.text).toContain("# Resultado de delegación");
    expect(parentPrompt?.text).toContain("Resumen de la sesión hija.");
  });

  test("Ver sesión selecciona la sesión hija", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await readyToDelegate(client);

    await user.click(screen.getByRole("button", { name: "Delegar" }));
    await user.type(screen.getByLabelText("Tarea"), "Tarea con hija");
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));
    const panel = await screen.findByRole("region", { name: "Delegaciones" });
    await user.click(within(panel).getByRole("button", { name: "Ver sesión" }));

    await waitFor(() => expect(localStorage.getItem(prefKeys.session("w1"))).toBe("s2"));
    await waitFor(() =>
      expect(client.message.list).toHaveBeenCalledWith(
        expect.objectContaining({ sessionID: "s2", limit: 200, order: "asc" }),
      ),
    );
  });

  test("Cancelar interrumpe la sesión hija y no avisa al padre", async () => {
    const user = userEvent.setup();
    const { client } = renderChat();
    await readyToDelegate(client);

    await user.click(screen.getByRole("button", { name: "Delegar" }));
    await user.type(screen.getByLabelText("Tarea"), "Tarea a cancelar");
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));
    const panel = await screen.findByRole("region", { name: "Delegaciones" });
    await user.click(within(panel).getByRole("button", { name: "Cancelar" }));

    await waitFor(() => expect(client.session.interrupt).toHaveBeenCalledWith({ sessionID: "s2" }));
    await waitFor(() => expect(within(panel).getByText("Cancelada")).toBeInTheDocument());
    const parentPrompt = vi
      .mocked(client.session.prompt)
      .mock.calls.map((call) => call[0])
      .find((input) => input.sessionID === "s1");
    expect(parentPrompt).toBeUndefined();
  });

  test("se deshabilita sin sesión, con turno en curso o al alcanzar la profundidad máxima", async () => {
    const first = renderChat();
    const initial = screen.getByRole("button", { name: "Delegar" });
    expect(initial).toBeDisabled();
    expect(initial).toHaveAttribute("title", "Abre una sesión para delegar");
    await readyToDelegate(first.client);
    await waitFor(() => expect(first.hub.active).toBeGreaterThan(0));

    await act(async () => {
      first.hub.push({ type: "session.execution.started", data: { sessionID: "s1" } });
    });
    await waitFor(() => expect(screen.getByRole("button", { name: "Delegar" })).toBeDisabled());
    expect(screen.getByRole("button", { name: "Delegar" })).toHaveAttribute(
      "title",
      "Espera a que termine el turno para delegar",
    );
    first.view.unmount();

    const result = createDelegation({
      id: "del-prev",
      parentSessionId: "otro",
      task: "Nieta",
      acceptance: "Listo",
      parentDepth: 1,
      now: 1,
    });
    if ("error" in result) throw new Error(result.error);
    const stored = [
      { ...result.delegation, childSessionId: "s1", depth: 2, status: "succeeded" as const },
    ];
    localStorage.removeItem(prefKeys.session("w1"));
    localStorage.setItem(prefKeys.delegations("w1"), serializeDelegations(stored));
    const second = renderChat({}, makeWorkspace());
    await ready(second.client);
    const button = screen.getByRole("button", { name: "Delegar" });
    expect(button).toBeDisabled();
    expect(button).toHaveAttribute("title", expect.stringContaining("profundidad máxima"));
  });
});
