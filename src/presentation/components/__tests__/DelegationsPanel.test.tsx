import { describe, expect, test, vi } from "vitest";
import { render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DelegationsPanel } from "../DelegationsPanel";
import { createDelegation, type Delegation } from "../../../domain/delegation/delegation";
import type { AgentOption } from "../../../domain/chat/selection";

const AGENTS: AgentOption[] = [
  { id: "build", name: "Build" },
  { id: "plan", name: "Plan" },
];

function makeDelegation(overrides: Partial<Delegation> = {}): Delegation {
  const result = createDelegation({
    id: "del-1",
    parentSessionId: "parent",
    task: "Añade tests de delegación y cubre los casos límite del parser",
    acceptance: "Tests en verde",
    agentId: "plan",
    model: { providerID: "openai", id: "gpt", name: "GPT" },
    parentDepth: 0,
    budgetUsd: 0.5,
    now: 100,
  });
  if ("error" in result) throw new Error(result.error);
  return { ...result.delegation, childSessionId: "child-1", ...overrides };
}

describe("DelegationsPanel", () => {
  test("no se muestra sin delegaciones", () => {
    const { container } = render(
      <DelegationsPanel
        delegations={[]}
        agents={AGENTS}
        onOpenSession={vi.fn()}
        onCancel={vi.fn()}
      />,
    );
    expect(container).toBeEmptyDOMElement();
  });

  test("muestra estado, destino, coste/presupuesto y permite ver sesión y cancelar", async () => {
    const user = userEvent.setup();
    const onOpenSession = vi.fn();
    const onCancel = vi.fn();
    const running = makeDelegation({ status: "running", cost: 0.1 });
    render(
      <DelegationsPanel
        delegations={[running]}
        agents={AGENTS}
        onOpenSession={onOpenSession}
        onCancel={onCancel}
      />,
    );

    expect(screen.getByRole("region", { name: "Delegaciones" })).toBeInTheDocument();
    expect(screen.getByText("En curso")).toBeInTheDocument();
    expect(screen.getByText(/Plan · GPT/)).toBeInTheDocument();
    expect(screen.getByText(/Coste: \$0\.100 \/ \$0\.500/)).toBeInTheDocument();
    expect(screen.getByText(/Nivel 1/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Ver sesión" }));
    expect(onOpenSession).toHaveBeenCalledWith("child-1");
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onCancel).toHaveBeenCalledWith("del-1");
  });

  test("muestra el error primario y el error de entrega por separado", () => {
    const failed = makeDelegation({
      id: "del-fail",
      status: "failed",
      error: "Presupuesto de delegación superado",
      deliveryError: "No se pudo avisar al padre: sin red",
      resultDelivered: false,
    });
    render(
      <DelegationsPanel
        delegations={[failed]}
        agents={AGENTS}
        onOpenSession={vi.fn()}
        onCancel={vi.fn()}
        onRetryDelivery={vi.fn()}
      />,
    );
    expect(screen.getByText("Presupuesto de delegación superado")).toBeInTheDocument();
    expect(screen.getByText("No se pudo avisar al padre: sin red")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Reintentar aviso" })).toBeInTheDocument();
  });

  test("muestra resumen, error y reintentar aviso solo si quedó sin entregar", async () => {
    const user = userEvent.setup();
    const onRetryDelivery = vi.fn();
    const succeeded = makeDelegation({
      id: "del-ok",
      status: "succeeded",
      summary: "Cambios listos y probados.",
      cost: 0.3,
      resultDelivered: true,
    });
    const failed = makeDelegation({
      id: "del-fail",
      childSessionId: "child-2",
      status: "failed",
      error: "La ejecución falló",
      resultDelivered: false,
    });
    const cancelled = makeDelegation({
      id: "del-cancel",
      childSessionId: "child-3",
      status: "cancelled",
      resultDelivered: false,
    });
    render(
      <DelegationsPanel
        delegations={[succeeded, failed, cancelled]}
        agents={AGENTS}
        onOpenSession={vi.fn()}
        onCancel={vi.fn()}
        onRetryDelivery={onRetryDelivery}
      />,
    );

    expect(screen.getByText("Completada")).toBeInTheDocument();
    expect(screen.getByText("Fallida")).toBeInTheDocument();
    expect(screen.getByText("Cancelada")).toBeInTheDocument();
    expect(screen.getByText("Cambios listos y probados.")).toBeInTheDocument();
    expect(screen.getByText("La ejecución falló")).toBeInTheDocument();
    // Completada con entrega correcta y cancelada no ofrecen reintento.
    expect(screen.getAllByRole("button", { name: "Reintentar aviso" })).toHaveLength(1);

    const failedCard = screen.getByText("La ejecución falló").closest("article");
    if (!failedCard) throw new Error("tarjeta fallida no encontrada");
    await user.click(within(failedCard).getByRole("button", { name: "Reintentar aviso" }));
    expect(onRetryDelivery).toHaveBeenCalledWith("del-fail");
  });
});
