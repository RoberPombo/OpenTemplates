import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { useWorkspaces } from "../useWorkspaces";
import type { Bootstrap, ConfigOutcome, ProfileManifest, Workspace } from "../../../types";
import { makeWorkspace } from "../../../tests/fakes";

const workspace: Workspace = makeWorkspace({
  id: "w1",
  name: "Feature",
  mode: "worktree",
  repoId: "r1",
  projectPath: "/wt/feature",
  worktreePath: "/wt/feature",
  branch: "feature",
  missing: true,
});

const EMPTY_LIBRARY = { agents: [], commands: [], plugins: [], skills: [], mcps: [] };

function bootstrapStub(): Bootstrap {
  return {
    workspaces: [workspace],
    repos: [],
    profiles: [],
    settings: {} as Bootstrap["settings"],
    worktreesRoot: "",
    running: [],
    dataDir: "",
    opencodeBin: null,
    error: null,
    notices: [],
  };
}

function setup(opts: { confirm?: boolean } = {}) {
  const outcome: ConfigOutcome = {
    workspace: { ...workspace, missing: false },
    configPath: "/cfg",
    agentsPath: "/agents",
    warnings: [],
  };
  const repair = vi.fn(async () => outcome);
  const root = new CompositionRoot({
    bootstrap: { bootstrap: async () => bootstrapStub() } as never,
    library: { library: async () => EMPTY_LIBRARY } as never,
    workspaces: {
      status: vi.fn(async () => []),
      repair,
    } as never,
    confirm: { confirm: async () => opts.confirm ?? true },
  });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <AppProvider root={root}>{children}</AppProvider>
  );
  const view = renderHook(() => useWorkspaces(), { wrapper });
  return { repair, ...view };
}

beforeEach(() => {
  localStorage.clear();
});

function profile(id: string, name: string): ProfileManifest {
  return {
    id,
    name,
    description: "",
    version: 1,
    agents: [],
    skills: [],
    mcps: [],
    commands: [],
    plugins: [],
    models: [],
    model: null,
    permissions: [],
    createdAt: 0,
    updatedAt: 0,
  };
}

describe("useWorkspaces.profileCreated", () => {
  test("hace upsert y mantiene el orden por nombre", async () => {
    const { result } = setup();
    await waitFor(() => expect(result.current.workspaces).toHaveLength(1));

    act(() => result.current.profileCreated(profile("zeta", "Zeta")));
    act(() => result.current.profileCreated(profile("alfa", "Alfa")));
    act(() => result.current.profileCreated(profile("zeta", "Zeta 2")));

    expect(result.current.profiles.map((item) => item.name)).toEqual(["Alfa", "Zeta 2"]);
  });
});

describe("useWorkspaces.repair", () => {
  test("worktree missing: pide confirmación, repara, refresca y avisa", async () => {
    const { result, repair } = setup();
    await waitFor(() => expect(result.current.workspaces).toHaveLength(1));

    await act(async () => {
      await result.current.repair("w1");
    });

    expect(repair).toHaveBeenCalledWith("w1");
    expect(result.current.notice).toMatch(/reparado/i);
  });

  test("confirmación rechazada no repara", async () => {
    const { result, repair } = setup({ confirm: false });
    await waitFor(() => expect(result.current.workspaces).toHaveLength(1));

    await act(async () => {
      await result.current.repair("w1");
    });

    expect(repair).not.toHaveBeenCalled();
  });

  test("error del backend se muestra como aviso", async () => {
    const { result, repair } = setup();
    repair.mockRejectedValueOnce(new Error("La ruta está ocupada"));
    await waitFor(() => expect(result.current.workspaces).toHaveLength(1));

    await act(async () => {
      await result.current.repair("w1");
    });

    expect(result.current.notice).toContain("La ruta está ocupada");
  });
});
