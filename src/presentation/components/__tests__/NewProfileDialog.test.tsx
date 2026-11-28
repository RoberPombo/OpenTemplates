import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { ProfileManifest } from "../../../types";
import { NewProfileDialog, type NewProfileInput } from "../NewProfileDialog";

function profile(overrides: Partial<ProfileManifest> = {}): ProfileManifest {
  return {
    id: "origen",
    name: "Origen",
    description: "Perfil base",
    version: 2,
    agents: ["reviewer"],
    skills: ["testing"],
    mcps: ["postgres"],
    commands: ["review"],
    plugins: ["guard"],
    models: ["openai/gpt"],
    model: "openai/gpt",
    permissions: [],
    createdAt: 10,
    updatedAt: 10,
    ...overrides,
  };
}

function setup(
  props: {
    profiles?: ProfileManifest[];
    sourceProfile?: ProfileManifest | null;
    modelOptions?: string[];
  } = {},
) {
  const onSave = vi.fn(async (_input: NewProfileInput) => undefined);
  const onOpenAdvanced = vi.fn();
  const onClose = vi.fn();
  render(
    <NewProfileDialog
      profiles={props.profiles ?? [profile()]}
      sourceProfile={props.sourceProfile ?? profile()}
      modelOptions={props.modelOptions ?? ["openai/gpt", "anthropic/claude"]}
      onSave={onSave}
      onOpenAdvanced={onOpenAdvanced}
      onClose={onClose}
    />,
  );
  return { onSave, onOpenAdvanced, onClose };
}

describe("NewProfileDialog", () => {
  test("crea un perfil mínimo con nombre y modelo", async () => {
    const user = userEvent.setup();
    const { onSave, onClose } = setup();

    await user.type(screen.getByLabelText("Nombre"), "Backend");
    await user.type(screen.getByLabelText("Modelo (opcional)"), "anthropic/claude");
    await user.click(screen.getByRole("button", { name: "Crear y usar" }));

    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    const input = onSave.mock.calls[0]?.[0];
    expect(input?.duplicateFrom).toBeNull();
    expect(input?.manifest).toMatchObject({
      id: "backend",
      name: "Backend",
      version: 1,
      agents: [],
      skills: [],
      mcps: [],
      models: ["anthropic/claude"],
      model: "anthropic/claude",
    });
    expect(onClose).not.toHaveBeenCalled();
  });

  test("duplicar copia la selección del perfil activo y su modelo", async () => {
    const user = userEvent.setup();
    const { onSave } = setup();

    await user.type(screen.getByLabelText("Nombre"), "Copia de backend");
    await user.click(screen.getByRole("checkbox"));

    expect(screen.getByLabelText("Modelo (opcional)")).toHaveValue("openai/gpt");
    await user.click(screen.getByRole("button", { name: "Crear y usar" }));

    await waitFor(() => expect(onSave).toHaveBeenCalledTimes(1));
    const input = onSave.mock.calls[0]?.[0];
    expect(input?.duplicateFrom).toBe("origen");
    expect(input?.manifest).toMatchObject({
      id: "copia-de-backend",
      name: "Copia de backend",
      description: "Perfil base",
      version: 1,
      agents: ["reviewer"],
      skills: ["testing"],
      mcps: ["postgres"],
      commands: ["review"],
      plugins: ["guard"],
      models: ["openai/gpt"],
      model: "openai/gpt",
    });
  });

  test("valida el identificador y no guarda si el nombre no lo genera", async () => {
    const user = userEvent.setup();
    const { onSave } = setup();

    expect(screen.getByRole("button", { name: "Crear y usar" })).toBeDisabled();
    await user.type(screen.getByLabelText("Nombre"), "!!!");
    await user.click(screen.getByRole("button", { name: "Crear y usar" }));

    expect(screen.getByRole("alert")).toHaveTextContent("identificador válido");
    expect(onSave).not.toHaveBeenCalled();
  });

  test("avisa de un identificador ya existente", async () => {
    const user = userEvent.setup();
    const { onSave } = setup({ profiles: [profile()] });

    await user.type(screen.getByLabelText("Nombre"), "Origen");
    await user.click(screen.getByRole("button", { name: "Crear y usar" }));

    expect(screen.getByRole("alert")).toHaveTextContent('Ya existe un perfil con el id "origen"');
    expect(onSave).not.toHaveBeenCalled();
  });

  test("enlaza al editor completo de Ajustes", async () => {
    const user = userEvent.setup();
    const { onOpenAdvanced } = setup();

    await user.click(screen.getByRole("button", { name: "Más opciones en Ajustes" }));

    expect(onOpenAdvanced).toHaveBeenCalledTimes(1);
  });
});
