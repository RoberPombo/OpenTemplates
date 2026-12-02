import { describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { WorkspaceContextMenu } from "../WorkspaceContextMenu";
import { disableNativeContextMenu } from "../../nativeContextMenu";
import { makeWorkspace } from "../../../tests/fakes";

function setup(overrides: Partial<Parameters<typeof WorkspaceContextMenu>[0]> = {}) {
  const props = {
    workspace: makeWorkspace(),
    running: false,
    starting: false,
    suspended: false,
    canRepair: false,
    onOpen: vi.fn(),
    onStart: vi.fn(),
    onStop: vi.fn(),
    onRepair: vi.fn(),
    onDelete: vi.fn(),
    ...overrides,
  };
  render(
    <WorkspaceContextMenu {...props}>
      <button>Workspace demo</button>
    </WorkspaceContextMenu>,
  );
  return props;
}

function openMenu() {
  fireEvent.contextMenu(screen.getByRole("button", { name: "Workspace demo" }));
  return screen.findByRole("menu");
}

describe("WorkspaceContextMenu", () => {
  test("en parado ofrece abrir, arrancar y eliminar", async () => {
    const user = userEvent.setup();
    const props = setup();

    expect(await openMenu()).toBeInTheDocument();
    await user.click(screen.getByRole("menuitem", { name: "Abrir workspace" }));
    expect(props.onOpen).toHaveBeenCalledTimes(1);

    fireEvent.contextMenu(screen.getByRole("button", { name: "Workspace demo" }));
    await user.click(await screen.findByRole("menuitem", { name: "Arrancar workspace" }));
    expect(props.onStart).toHaveBeenCalledTimes(1);

    fireEvent.contextMenu(screen.getByRole("button", { name: "Workspace demo" }));
    await user.click(await screen.findByRole("menuitem", { name: /Eliminar workspace/ }));
    expect(props.onDelete).toHaveBeenCalledTimes(1);
  });

  test("en marcha ofrece parar y no arrancar", async () => {
    const user = userEvent.setup();
    const props = setup({ running: true });

    await openMenu();
    expect(screen.queryByRole("menuitem", { name: "Arrancar workspace" })).toBeNull();
    await user.click(screen.getByRole("menuitem", { name: "Parar workspace" }));
    expect(props.onStop).toHaveBeenCalledTimes(1);
  });

  test("suspendido ofrece reanudar y missing permite reparar", async () => {
    setup({ suspended: true, canRepair: true });

    await openMenu();
    expect(screen.getByRole("menuitem", { name: "Reanudar contexto" })).toBeInTheDocument();
    expect(screen.getByRole("menuitem", { name: "Reparar worktree" })).toBeInTheDocument();
  });

  test("arrancando deshabilita la acción de arranque", async () => {
    setup({ starting: true });

    await openMenu();
    expect(screen.getByRole("menuitem", { name: "Arrancando…" })).toHaveAttribute(
      "aria-disabled",
      "true",
    );
  });

  test("el menú propio sigue abriéndose con el menú nativo desactivado", async () => {
    const cleanup = disableNativeContextMenu(document);
    setup();

    await openMenu();
    expect(screen.getByRole("menu")).toBeInTheDocument();

    cleanup();
  });
});
