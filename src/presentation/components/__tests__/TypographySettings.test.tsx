import { afterEach, describe, expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TypographySettings } from "../TypographySettings";
import { AppProvider } from "../../context/AppContext";
import type { CompositionRoot } from "../../../CompositionRoot";
import { prefKeys } from "../../../domain/repositories/Preferences";

function setup() {
  const store = new Map<string, string>();
  const preferences = {
    get: (key: string) => store.get(key) ?? null,
    set: (key: string, value: string) => store.set(key, value),
    remove: (key: string) => store.delete(key),
  };
  const root = { preferences } as unknown as CompositionRoot;
  render(
    <AppProvider root={root}>
      <TypographySettings />
    </AppProvider>,
  );
  return { store };
}

function saved(store: Map<string, string>) {
  return JSON.parse(store.get(prefKeys.typography) ?? "{}") as Record<string, unknown>;
}

afterEach(() => {
  document.documentElement.removeAttribute("style");
});

describe("TypographySettings", () => {
  test("cambia la escala, la guarda y la aplica al DOM", async () => {
    const user = userEvent.setup();
    const { store } = setup();

    await user.click(screen.getByRole("button", { name: "Subir tamaño de fuente de la interfaz" }));

    expect(saved(store).uiScale).toBe(105);
    expect(document.documentElement.style.getPropertyValue("--ui-font-scale")).toBe("1.05");
    expect(screen.getByLabelText("Tamaño de fuente de la interfaz")).toHaveValue(105);
  });

  test("restablece un control a su valor por defecto", async () => {
    const user = userEvent.setup();
    const { store } = setup();

    await user.click(screen.getByRole("button", { name: "Subir tamaño de fuente del terminal" }));
    expect(saved(store).terminalSize).toBe(13);

    await user.click(
      screen.getByRole("button", { name: "Restaurar tamaño de fuente del terminal" }),
    );
    expect(saved(store).terminalSize).toBe(12);
  });

  test("el grosor y la fuente elegidos se aplican", async () => {
    const user = userEvent.setup();
    const { store } = setup();

    await user.click(screen.getByRole("button", { name: "Intenso" }));
    expect(saved(store).uiWeight).toBe("intense");
    expect(document.documentElement.style.getPropertyValue("--ui-font-weight")).toBe("500");

    await user.click(screen.getByRole("combobox", { name: "Fuente de la interfaz" }));
    await user.click(await screen.findByRole("option", { name: "Roboto" }));

    expect(saved(store).uiFont).toBe("roboto");
    expect(document.documentElement.style.getPropertyValue("--font-ui")).toContain("Roboto");
  });

  test("el input escribe un valor y lo confirma al salir", async () => {
    const user = userEvent.setup();
    const { store } = setup();
    const input = screen.getByLabelText("Tamaño de fuente del chat");

    await user.clear(input);
    await user.type(input, "125");
    await user.tab();

    expect(saved(store).chatScale).toBe(125);
    expect(document.documentElement.style.getPropertyValue("--chat-font-scale")).toBe("1.25");
  });
});
