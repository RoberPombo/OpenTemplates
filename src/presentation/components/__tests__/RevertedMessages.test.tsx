import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { RevertedMessages } from "../RevertedMessages";

describe("RevertedMessages", () => {
  test("muestra el aviso con singular o plural y llama a restaurar", async () => {
    const user = userEvent.setup();
    const onRestore = vi.fn();
    const { rerender } = render(
      <RevertedMessages hiddenCount={1} busy={false} onRestore={onRestore} />,
    );
    expect(screen.getByRole("region", { name: "Conversación rebobinada" })).toBeInTheDocument();
    expect(screen.getByText(/1 mensaje oculto/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    expect(onRestore).toHaveBeenCalledTimes(1);

    rerender(<RevertedMessages hiddenCount={3} busy={true} onRestore={onRestore} />);
    expect(screen.getByText(/3 mensajes ocultos/)).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Restaurar" })).toBeDisabled();
  });

  test("click en restaurar no dispara si está ocupado", async () => {
    const user = userEvent.setup();
    const onRestore = vi.fn();
    render(<RevertedMessages hiddenCount={0} busy={true} onRestore={onRestore} />);
    await user.click(screen.getByRole("button", { name: "Restaurar" }));
    expect(onRestore).not.toHaveBeenCalled();
  });
});
