import { describe, expect, test } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { TodoPill } from "../TodoPill";
import type { AgentTodo } from "../../../domain/chat/todos";

const todos: AgentTodo[] = [
  { content: "Leer el plan", status: "completed" },
  { content: "Implementar el flag", status: "in_progress" },
  { content: "Escribir tests", status: "pending" },
  { content: "Descartar idea", status: "cancelled" },
];

describe("TodoPill", () => {
  test("muestra el progreso y expande la lista con estados", async () => {
    const user = userEvent.setup();
    render(<TodoPill todos={todos} />);

    const pill = screen.getByRole("button", { name: /Todos/ });
    expect(pill).toHaveTextContent("1/4");
    expect(pill).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Leer el plan")).not.toBeInTheDocument();

    await user.click(pill);

    expect(pill).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("Leer el plan")).toBeInTheDocument();
    expect(screen.getByText("Implementar el flag")).toBeInTheDocument();
    expect(screen.getByText("hecho")).toBeInTheDocument();
    expect(screen.getByText("en curso")).toBeInTheDocument();
    expect(screen.getByText("pendiente")).toBeInTheDocument();
    expect(screen.getByText("cancelado")).toBeInTheDocument();

    await user.click(pill);
    expect(pill).toHaveAttribute("aria-expanded", "false");
    expect(screen.queryByText("Leer el plan")).not.toBeInTheDocument();
  });

  test("con la lista vacía no pinta nada", () => {
    const { container } = render(<TodoPill todos={[]} />);
    expect(container).toBeEmptyDOMElement();
  });
});
