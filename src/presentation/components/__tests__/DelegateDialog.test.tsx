import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { DelegateDialog, DEFAULT_ACCEPTANCE } from "../DelegateDialog";
import type { AgentOption, ModelOption } from "../../../domain/chat/selection";

const MODELS: ModelOption[] = [
  { key: "anthropic/claude", providerID: "anthropic", id: "claude", name: "Claude", variants: [] },
  { key: "openai/gpt", providerID: "openai", id: "gpt", name: "GPT", variants: [] },
];
const AGENTS: AgentOption[] = [
  { id: "build", name: "Build" },
  { id: "plan", name: "Plan" },
];

function renderDialog(overrides: Partial<Parameters<typeof DelegateDialog>[0]> = {}) {
  const onConfirm = overrides.onConfirm ?? vi.fn(async () => undefined);
  const onClose = overrides.onClose ?? vi.fn();
  render(
    <DelegateDialog
      models={MODELS}
      agents={AGENTS}
      modelPolicy={{ agents: { plan: "openai/gpt" } }}
      initialModelKey="anthropic/claude"
      initialAgentId="build"
      depth={0}
      {...overrides}
      onConfirm={onConfirm}
      onClose={onClose}
    />,
  );
  return { onConfirm, onClose };
}

describe("DelegateDialog", () => {
  test("prerrellena el criterio editable, avisa del worktree compartido y muestra el nivel", () => {
    renderDialog({ depth: 1 });
    expect(screen.getByRole("dialog", { name: "Delegar tarea" })).toBeInTheDocument();
    expect(screen.getByLabelText("Criterio de aceptación")).toHaveValue(DEFAULT_ACCEPTANCE);
    expect(screen.getByText(/corre en el mismo worktree y contexto/)).toBeInTheDocument();
    expect(screen.getByText(/Nivel de delegación 2 de 2/)).toBeInTheDocument();
  });

  test("confirma con agente, modelo de política, contrato y presupuesto", async () => {
    const user = userEvent.setup();
    const { onConfirm, onClose } = renderDialog();
    await user.click(await screen.findByRole("combobox", { name: "Agente destino" }));
    await user.click(await screen.findByRole("option", { name: "Plan" }));
    await waitFor(() =>
      expect(screen.getByRole("combobox", { name: "Modelo destino" })).toHaveValue("GPT"),
    );
    await user.type(screen.getByLabelText("Tarea"), "Añade tests de delegación");
    await user.type(screen.getByLabelText("Contexto (opcional)"), "Solo dominio");
    await user.type(screen.getByLabelText("Presupuesto (USD, opcional)"), "0.25");
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));

    await waitFor(() =>
      expect(onConfirm).toHaveBeenCalledWith({
        task: "Añade tests de delegación",
        context: "Solo dominio",
        acceptance: DEFAULT_ACCEPTANCE,
        agentId: "plan",
        modelKey: "openai/gpt",
        budgetUsd: 0.25,
      }),
    );
    expect(onClose).toHaveBeenCalled();
  });

  test("valida tarea, criterio y presupuesto con errores inline", async () => {
    const user = userEvent.setup();
    const { onConfirm } = renderDialog();

    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("La tarea es obligatoria.");

    await user.type(screen.getByLabelText("Tarea"), "Algo");
    await user.clear(screen.getByLabelText("Criterio de aceptación"));
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "El criterio de aceptación es obligatorio.",
    );

    await user.type(screen.getByLabelText("Criterio de aceptación"), "Listo");
    await user.type(screen.getByLabelText("Presupuesto (USD, opcional)"), "0");
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));
    expect(await screen.findByRole("alert")).toHaveTextContent(
      "El presupuesto debe ser un número mayor que 0.",
    );
    expect(onConfirm).not.toHaveBeenCalled();
  });

  test("muestra el error de delegate sin cerrar el diálogo", async () => {
    const user = userEvent.setup();
    const { onConfirm, onClose } = renderDialog({
      onConfirm: vi.fn(async () => {
        throw new Error("Ya hay 3 delegaciones activas");
      }),
    });
    await user.type(screen.getByLabelText("Tarea"), "Algo");
    await user.click(screen.getByRole("button", { name: "Delegar tarea" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("Ya hay 3 delegaciones activas");
    expect(onConfirm).toHaveBeenCalled();
    expect(onClose).not.toHaveBeenCalled();
  });

  test("cancelar cierra sin confirmar", async () => {
    const user = userEvent.setup();
    const { onConfirm, onClose } = renderDialog();
    await user.click(screen.getByRole("button", { name: "Cancelar" }));
    expect(onClose).toHaveBeenCalled();
    expect(onConfirm).not.toHaveBeenCalled();
  });
});
