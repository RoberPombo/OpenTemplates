// @vitest-environment node
import { describe, expect, test, vi } from "vitest";
import { RepairWorkspace, repairWorkspaceMessage } from "../usecases/RepairWorkspace";
import type { WorkspaceGateway } from "../repositories/WorkspaceGateway";
import type { ConfirmDialog } from "../repositories/Dialogs";
import type { ConfigOutcome, Workspace } from "../../types";
import { makeWorkspace } from "../../tests/fakes";

const outcome = (workspace: Workspace): ConfigOutcome => ({
  workspace,
  configPath: "/cfg",
  agentsPath: "/agents",
  warnings: [],
});

function setup(opts: { confirm?: boolean; workspace?: Workspace } = {}) {
  const workspace =
    opts.workspace ??
    makeWorkspace({
      id: "w1",
      name: "Feature",
      mode: "worktree",
      repoId: "r1",
      projectPath: "/wt/feature",
      worktreePath: "/wt/feature",
      branch: "feature",
      missing: true,
    });
  const repair = vi.fn(async () => outcome(workspace));
  const gateway = { repair } as unknown as WorkspaceGateway;
  const messages: string[] = [];
  const confirm: ConfirmDialog = {
    confirm(message: string) {
      messages.push(message);
      return opts.confirm ?? true;
    },
  };
  return { workspace, repair, messages, useCase: new RepairWorkspace(gateway, confirm) };
}

describe("RepairWorkspace", () => {
  test("worktree missing: confirma explicando qué se recrea y repara", async () => {
    const { workspace, repair, messages, useCase } = setup();
    const result = await useCase.execute(workspace);
    expect(result.repaired).toBe(true);
    expect(repair).toHaveBeenCalledWith("w1");
    expect(messages).toHaveLength(1);
    const msg = messages[0];
    expect(msg).toContain("¿Reparar el workspace «Feature»?");
    expect(msg).toContain("/wt/feature");
    expect(msg).toContain("feature");
    expect(msg).toContain("No se borrará nada");
    expect(msg).toMatch(/recrear/i);
  });

  test("confirmación rechazada no repara", async () => {
    const { workspace, repair, useCase } = setup({ confirm: false });
    const result = await useCase.execute(workspace);
    expect(result).toEqual({ repaired: false });
    expect(repair).not.toHaveBeenCalled();
  });

  test("no repara adhoc", async () => {
    const { repair, useCase } = setup({ workspace: makeWorkspace({ mode: "adhoc" }) });
    await expect(useCase.execute(makeWorkspace({ mode: "adhoc" }))).rejects.toThrow(/worktree/);
    expect(repair).not.toHaveBeenCalled();
  });

  test("no repara principal", async () => {
    const { repair, useCase } = setup({ workspace: makeWorkspace({ mode: "principal" }) });
    await expect(useCase.execute(makeWorkspace({ mode: "principal" }))).rejects.toThrow(/worktree/);
    expect(repair).not.toHaveBeenCalled();
  });

  test("mensaje explica la recreación sin borrar", () => {
    const msg = repairWorkspaceMessage(
      makeWorkspace({
        mode: "worktree",
        name: "W",
        worktreePath: "/p",
        projectPath: "/p",
        branch: "b",
      }),
    );
    expect(msg).toContain("Se recreará el worktree en «/p».");
    expect(msg).toContain("Rama: «b».");
    expect(msg).toContain("rama principal");
    expect(msg).toContain("No se borrará nada");
  });
});
