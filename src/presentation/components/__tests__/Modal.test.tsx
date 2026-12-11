import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { Modal } from "../ui/Modal";

describe("Modal", () => {
  test("pinta título, descripción, cuerpo y pie, y Escape cierra", async () => {
    const onClose = vi.fn();
    render(
      <Modal
        title="Guardar cambios"
        description="Se aplicarán al workspace."
        onClose={onClose}
        footer={<button>Guardar</button>}
      >
        <p>Contenido</p>
      </Modal>,
    );

    expect(screen.getByRole("dialog", { name: "Guardar cambios" })).toBeInTheDocument();
    expect(screen.getByText("Se aplicarán al workspace.")).toBeInTheDocument();
    expect(screen.getByText("Contenido")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Guardar" })).toBeInTheDocument();

    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  test("puede ser un alertdialog que no se cierra mientras hay trabajo", async () => {
    const onClose = vi.fn();
    render(
      <Modal title="Eliminar" role="alertdialog" dismissible={false} hideClose onClose={onClose}>
        <p>¿Seguro?</p>
      </Modal>,
    );

    expect(screen.getByRole("alertdialog", { name: "Eliminar" })).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cerrar" })).toBeNull();

    await userEvent.keyboard("{Escape}");
    expect(onClose).not.toHaveBeenCalled();
  });
});
