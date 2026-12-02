import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { CommandsSettings } from "../CommandsSettings";

describe("CommandsSettings", () => {
  test("lista los comandos de la paleta y muestra su atajo", () => {
    render(<CommandsSettings overrides={{}} onOpenShortcuts={vi.fn()} />);

    expect(screen.getByText(/disponibles/)).toBeInTheDocument();
    expect(screen.getByText("Parar el workspace")).toBeInTheDocument();
    expect(screen.getByText("Eliminar el workspace")).toBeInTheDocument();
    expect(screen.getAllByText("Sin atajo").length).toBeGreaterThan(0);
    expect(screen.getByText("Ctrl+`")).toBeInTheDocument();
  });

  test("abre la sección de atajos", async () => {
    const user = userEvent.setup();
    const onOpenShortcuts = vi.fn();
    render(<CommandsSettings overrides={{}} onOpenShortcuts={onOpenShortcuts} />);

    await user.click(screen.getByRole("button", { name: "Configurar atajos" }));
    expect(onOpenShortcuts).toHaveBeenCalledTimes(1);
  });
});
