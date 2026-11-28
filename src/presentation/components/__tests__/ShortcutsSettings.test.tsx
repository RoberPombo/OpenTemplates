import { beforeEach, describe, expect, test } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { ShortcutsSettings } from "../ShortcutsSettings";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { useShortcuts } from "../../hooks/useShortcuts";
import { prefKeys } from "../../../domain/repositories/Preferences";

function Harness() {
  const { overrides, assign, reset, resetAll } = useShortcuts();
  return (
    <ShortcutsSettings
      overrides={overrides}
      onAssign={assign}
      onReset={reset}
      onResetAll={resetAll}
    />
  );
}

function renderSettings() {
  render(
    <AppProvider root={new CompositionRoot()}>
      <Harness />
    </AppProvider>,
  );
}

function row(label: string): HTMLElement {
  const element = screen.getByText(label).closest("li");
  if (!element) throw new Error(`No existe la fila ${label}`);
  return element;
}

function stored(): unknown {
  const raw = localStorage.getItem(prefKeys.shortcuts);
  return raw ? JSON.parse(raw) : null;
}

function captureButton(label: string): HTMLElement {
  return screen.getByRole("button", { name: `Pulsa la combinación para ${label}` });
}

beforeEach(() => {
  localStorage.clear();
});

describe("ShortcutsSettings", () => {
  test("lista el set completo con su etiqueta efectiva", () => {
    renderSettings();

    expect(screen.getByText("Abrir la paleta de comandos")).toBeInTheDocument();
    expect(screen.getByText("Nueva sesión en el workspace")).toBeInTheDocument();
    expect(screen.getByText("Cerrar el panel o dock activo")).toBeInTheDocument();
    expect(screen.getByText("Parar el turno en curso")).toBeInTheDocument();
    expect(screen.getByText("Ir al workspace siguiente")).toBeInTheDocument();
    expect(screen.getByText("Ir al workspace anterior")).toBeInTheDocument();
    expect(screen.getByText("Abrir o cerrar el terminal")).toBeInTheDocument();
    expect(screen.getByText("Abrir el panel de diff y cambios")).toBeInTheDocument();
    expect(screen.getByText("Abrir o cerrar la vista previa de la app")).toBeInTheDocument();
    expect(within(row("Abrir la paleta de comandos")).getByText("Ctrl+K")).toBeInTheDocument();
    expect(within(row("Cerrar el panel o dock activo")).getByText("Esc")).toBeInTheDocument();
  });

  test("captura una combinación, la muestra formateada y la persiste", async () => {
    const user = userEvent.setup();
    renderSettings();

    await user.click(
      within(row("Nueva sesión en el workspace")).getByRole("button", { name: "Cambiar" }),
    );
    const capture = captureButton("Nueva sesión en el workspace");

    fireEvent.keyDown(capture, { key: "j", ctrlKey: true });

    expect(within(row("Nueva sesión en el workspace")).getByText("Ctrl+J")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Guardar" }));

    expect(within(row("Nueva sesión en el workspace")).getByText("Ctrl+J")).toBeInTheDocument();
    expect(
      within(row("Nueva sesión en el workspace")).getByText("Personalizado"),
    ).toBeInTheDocument();
    expect(stored()).toEqual({ "session.new": { key: "j", mod: true } });
  });

  test("avisa del conflicto y permite sustituir o cancelar", async () => {
    const user = userEvent.setup();
    renderSettings();

    const startConflict = async () => {
      await user.click(
        within(row("Nueva sesión en el workspace")).getByRole("button", { name: "Cambiar" }),
      );
      fireEvent.keyDown(captureButton("Nueva sesión en el workspace"), {
        key: "k",
        ctrlKey: true,
      });
    };

    await startConflict();
    expect(screen.getByText(/Ya lo usa «Abrir la paleta de comandos»/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Sustituir" })).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(stored()).toBeNull();
    expect(within(row("Nueva sesión en el workspace")).getByText("Ctrl+N")).toBeInTheDocument();

    await startConflict();
    await user.click(screen.getByRole("button", { name: "Sustituir" }));

    expect(stored()).toEqual({
      "palette.open": null,
      "session.new": { key: "k", mod: true },
    });
    expect(within(row("Abrir la paleta de comandos")).getByText("Sin atajo")).toBeInTheDocument();
    expect(within(row("Nueva sesión en el workspace")).getByText("Ctrl+K")).toBeInTheDocument();
  });

  test("restaura un atajo y después todos", async () => {
    localStorage.setItem(
      prefKeys.shortcuts,
      JSON.stringify({ "session.new": { key: "j", mod: true }, "panel.close": null }),
    );
    const user = userEvent.setup();
    renderSettings();

    expect(screen.getAllByText("Personalizado")).toHaveLength(2);
    expect(within(row("Nueva sesión en el workspace")).getByText("Ctrl+J")).toBeInTheDocument();
    expect(within(row("Cerrar el panel o dock activo")).getByText("Sin atajo")).toBeInTheDocument();

    await user.click(
      within(row("Nueva sesión en el workspace")).getByRole("button", { name: "Restaurar" }),
    );

    expect(within(row("Nueva sesión en el workspace")).getByText("Ctrl+N")).toBeInTheDocument();
    expect(stored()).toEqual({ "panel.close": null });

    await user.click(screen.getByRole("button", { name: "Restaurar todos" }));

    expect(localStorage.getItem(prefKeys.shortcuts)).toBeNull();
    expect(within(row("Cerrar el panel o dock activo")).getByText("Esc")).toBeInTheDocument();
    expect(screen.queryByText("Personalizado")).toBeNull();
    expect(screen.queryByRole("button", { name: "Restaurar todos" })).toBeNull();
  });

  test("rechaza teclas sueltas y avisa de un atajo reservado", async () => {
    const user = userEvent.setup();
    renderSettings();

    await user.click(
      within(row("Abrir la paleta de comandos")).getByRole("button", { name: "Cambiar" }),
    );
    const capture = captureButton("Abrir la paleta de comandos");

    fireEvent.keyDown(capture, { key: "x" });
    expect(screen.getByRole("alert")).toHaveTextContent("Necesita Ctrl/Cmd o Alt");
    expect(screen.getByRole("button", { name: "Guardar" })).toBeDisabled();
    expect(stored()).toBeNull();

    fireEvent.keyDown(capture, { key: "x", shiftKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Necesita Ctrl/Cmd o Alt");

    fireEvent.keyDown(capture, { key: "Control", ctrlKey: true });
    expect(screen.getByRole("alert")).toHaveTextContent("Necesita Ctrl/Cmd o Alt");

    fireEvent.keyDown(capture, { key: "x", ctrlKey: true });
    expect(screen.getByText(/Reservado por el sistema: corta/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Guardar" })).toBeEnabled();

    await user.click(screen.getByRole("button", { name: "Guardar" }));
    expect(stored()).toEqual({ "palette.open": { key: "x", mod: true } });
  });
});
