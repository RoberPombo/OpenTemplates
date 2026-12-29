import { beforeEach, describe, expect, test, vi } from "vitest";
import { screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { makeWorkspace } from "../../../tests/fakes";
import { ready, renderChat } from "./chatTestHelper";

beforeEach(() => {
  localStorage.clear();
});

async function settle(client: ReturnType<typeof renderChat>["client"]) {
  await ready(client);
  await waitFor(() =>
    expect(client.session.switchAgent).toHaveBeenCalledWith({ sessionID: "s1", agent: "build" }),
  );
  await waitFor(() =>
    expect(client.session.switchModel).toHaveBeenCalledWith({
      sessionID: "s1",
      model: { id: "claude", providerID: "anthropic" },
    }),
  );
  vi.mocked(client.session.switchModel).mockClear();
  vi.mocked(client.session.switchAgent).mockClear();
  vi.mocked(client.session.prompt).mockClear();
}

async function pickAgent(user: ReturnType<typeof userEvent.setup>, name: RegExp | string) {
  await waitFor(() => expect(screen.getByRole("combobox", { name: "Agente" })).toBeEnabled());
  await user.click(screen.getByRole("combobox", { name: "Agente" }));
  await user.click(await screen.findByRole("option", { name }));
}

describe("Chat — política de modelos por agente", () => {
  test("al cambiar de agente aplica su modelo de política si está en el catálogo", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({}, makeWorkspace(), {
      modelPolicy: { agents: { plan: "openai/gpt" } },
    });
    await settle(client);

    await pickAgent(user, "Plan");

    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("GPT"),
    );
    await waitFor(() =>
      expect(client.session.switchModel).toHaveBeenCalledWith({
        sessionID: "s1",
        model: { id: "gpt", providerID: "openai" },
      }),
    );
    expect(localStorage.getItem("opentemplates:model:w1")).toBe("openai/gpt");
  });

  test("si el modelo de política no está en el catálogo mantiene la selección actual", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({}, makeWorkspace(), {
      modelPolicy: { agents: { plan: "x/ausente" } },
    });
    await settle(client);

    await pickAgent(user, "Plan");
    await waitFor(() =>
      expect(client.session.switchAgent).toHaveBeenCalledWith({
        sessionID: "s1",
        agent: "plan",
      }),
    );

    expect(client.session.switchModel).not.toHaveBeenCalled();
    expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("Claude");
  });

  test("el cambio manual de modelo sigue funcionando después de la política", async () => {
    const user = userEvent.setup();
    const { client } = renderChat({}, makeWorkspace(), {
      modelPolicy: { agents: { plan: "openai/gpt" } },
    });
    await settle(client);
    await pickAgent(user, "Plan");
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("GPT"),
    );
    vi.mocked(client.session.switchModel).mockClear();

    await user.click(screen.getByRole("combobox", { name: "Modelo" }));
    await user.type(screen.getByRole("combobox", { name: "Modelo" }), "Claude");
    await user.click(await screen.findByRole("option", { name: /Claude/ }));

    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo" })).toHaveValue("Claude"),
    );
    await waitFor(() =>
      expect(client.session.switchModel).toHaveBeenCalledWith({
        sessionID: "s1",
        model: { id: "claude", providerID: "anthropic" },
      }),
    );
  });
});
