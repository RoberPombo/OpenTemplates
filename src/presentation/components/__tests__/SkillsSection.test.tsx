import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SkillsSection } from "../settings/SkillsSection";
import type { SkillInfo, SkillRef } from "../../../types";

const alpha: SkillInfo = {
  id: "alpha",
  name: "Alpha",
  description: "Primera skill",
  path: "/skills/alpha",
  source: "global",
};
const beta: SkillInfo = {
  id: "beta",
  name: "Beta",
  description: "",
  path: "/skills/beta",
  source: "workspace",
};

function setup(selectedIds: string[] = []) {
  const onToggle = vi.fn();
  const selected = new Map<string, SkillRef>(
    selectedIds.map((id) => [id, { id, path: `/skills/${id}` }]),
  );
  render(<SkillsSection skills={[alpha, beta]} selected={selected} onToggle={onToggle} />);
  return { onToggle };
}

describe("SkillsSection", () => {
  test("muestra el detalle de la primera skill y permite alternar desde el detalle", async () => {
    const user = userEvent.setup();
    const { onToggle } = setup();

    expect(screen.getByRole("heading", { name: "Alpha" })).toBeInTheDocument();
    expect(screen.getByText("Primera skill")).toBeInTheDocument();
    expect(screen.getByText("/skills/alpha")).toBeInTheDocument();
    expect(screen.getByText("inactiva")).toBeInTheDocument();
    expect(screen.getByText("0 activas")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Activar en este workspace" }));
    expect(onToggle).toHaveBeenCalledWith(alpha);
  });

  test("selecciona una skill desde la lista, filtra y alterna desde el checkbox", async () => {
    const user = userEvent.setup();
    const { onToggle } = setup(["alpha"]);

    expect(screen.getByText("1 activas")).toBeInTheDocument();
    expect(screen.getByText("activa")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Desactivar en este workspace" }));
    expect(onToggle).toHaveBeenLastCalledWith(alpha);

    await user.click(screen.getByRole("checkbox", { name: "Beta" }));
    expect(onToggle).toHaveBeenLastCalledWith(beta);
    expect(screen.getByRole("heading", { name: "Beta" })).toBeInTheDocument();
    expect(screen.getByText("Esta skill no trae descripción.")).toBeInTheDocument();

    await user.type(screen.getByLabelText("Buscar skill"), "alpha");
    expect(screen.queryByRole("checkbox", { name: "Beta" })).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Alpha" })).toBeInTheDocument();
  });

  test("muestra estado vacío si el filtro no encuentra skills", async () => {
    const user = userEvent.setup();
    setup();
    await user.type(screen.getByLabelText("Buscar skill"), "inexistente");
    expect(screen.getByText("No se encontraron skills.")).toBeInTheDocument();
    expect(screen.getByText("Selecciona una skill para ver su detalle.")).toBeInTheDocument();
  });

  test("sin skills muestra el estado vacío", () => {
    render(<SkillsSection skills={[]} selected={new Map()} onToggle={vi.fn()} />);
    expect(screen.getByText("No se encontraron skills.")).toBeInTheDocument();
    expect(screen.getByText("Selecciona una skill para ver su detalle.")).toBeInTheDocument();
  });
});
