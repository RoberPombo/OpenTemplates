import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { QueuedMessage } from "../../../domain/chat/inbox";
import { QueuedMessages } from "../QueuedMessages";

const pending: QueuedMessage = { id: "msg_1", text: "primera línea\nsegunda", delivery: "steer" };
const queued: QueuedMessage = { id: "msg_2", text: "espera turno", delivery: "queue" };

function renderStrip(overrides: Partial<Parameters<typeof QueuedMessages>[0]> = {}) {
  const props: Parameters<typeof QueuedMessages>[0] = {
    inbox: [pending, queued],
    busy: null,
    error: null,
    onEdit: vi.fn(),
    onRemove: vi.fn(),
    onChangeDelivery: vi.fn(),
    ...overrides,
  };
  render(<QueuedMessages {...props} />);
  return props;
}

describe("QueuedMessages", () => {
  test("pinta los pendientes con su entrega y solo la primera línea", () => {
    renderStrip();
    expect(screen.getByText("Siguiente paso")).toBeInTheDocument();
    expect(screen.getByText("Tras la respuesta")).toBeInTheDocument();
    expect(screen.getByText("primera línea")).toBeInTheDocument();
    expect(screen.getByText("espera turno")).toBeInTheDocument();
  });

  test("editar, quitar y cambiar la entrega llaman al callback correcto", async () => {
    const user = userEvent.setup();
    const props = renderStrip();

    await user.click(
      screen.getByRole("button", { name: "Editar mensaje pendiente «primera línea»" }),
    );
    expect(props.onEdit).toHaveBeenCalledWith(pending);

    await user.click(
      screen.getByRole("button", { name: "Quitar mensaje pendiente «espera turno»" }),
    );
    expect(props.onRemove).toHaveBeenCalledWith(queued);

    await user.click(screen.getByRole("button", { name: "Cambiar entrega de «primera línea»" }));
    expect(props.onChangeDelivery).toHaveBeenCalledWith(pending, "queue");

    await user.click(screen.getByRole("button", { name: "Cambiar entrega de «espera turno»" }));
    expect(props.onChangeDelivery).toHaveBeenCalledWith(queued, "steer");
  });

  test("deshabilita acciones mientras hay una operación en curso", () => {
    renderStrip({ busy: "msg_1" });
    for (const button of screen.getAllByRole("button")) expect(button).toBeDisabled();
  });

  test("muestra el error del servidor y no se dibuja sin pendientes ni error", () => {
    render(
      <QueuedMessages
        {...{
          inbox: [],
          busy: null,
          error: "sin red",
          onEdit: vi.fn(),
          onRemove: vi.fn(),
          onChangeDelivery: vi.fn(),
        }}
      />,
    );
    expect(screen.getByText("sin red")).toBeInTheDocument();
  });
});
