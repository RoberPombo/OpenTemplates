import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import {
  WORKSPACES_POLL_IDLE_MS,
  sameRuntimeInfos,
  sameServerInfos,
  useWorkspaces,
} from "../useWorkspaces";
import type {
  Bootstrap,
  ConfigOutcome,
  ContextRuntimeInfo,
  ProfileManifest,
  ServerInfo,
  Workspace,
} from "../../../types";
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

function setup(
  opts: {
    confirm?: boolean;
    runtime?: ContextRuntimeInfo[];
    startError?: string;
    onRender?: () => void;
  } = {},
) {
  const outcome: ConfigOutcome = {
    workspace: { ...workspace, missing: false },
    configPath: "/cfg",
    agentsPath: "/agents",
    warnings: [],
  };
  const repair = vi.fn(async () => outcome);
  const runtime = vi.fn(async () => opts.runtime ?? []);
  const status = vi.fn(async () => [] as ServerInfo[]);
  const start = vi.fn(async (): Promise<ServerInfo> => {
    if (opts.startError) throw new Error(opts.startError);
    return {
      workspaceId: workspace.id,
      contextHash: "hash-1",
      baseUrl: "http://127.0.0.1:1",
      password: "pw",
      port: 1,
      pid: 10,
    };
  });
  const root = new CompositionRoot({
    bootstrap: { bootstrap: async () => bootstrapStub() } as never,
    library: { library: async () => EMPTY_LIBRARY } as never,
    workspaces: {
      status,
      start,
      repair,
    } as never,
    contexts: {
      runtime,
      lease: vi.fn(async () => undefined),
    } as never,
    confirm: { confirm: async () => opts.confirm ?? true },
  });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <AppProvider root={root}>{children}</AppProvider>
  );
  const view = renderHook(
    () => {
      opts.onRender?.();
      return useWorkspaces();
    },
    { wrapper },
  );
  return { repair, runtime, start, status, ...view };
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

describe("useWorkspaces · igualdad del sondeo", () => {
  test("compara contexts y runtime por valor, no por identidad", () => {
    const server: ServerInfo = {
      workspaceId: "w1",
      contextHash: "hash-1",
      baseUrl: "http://127.0.0.1:1",
      password: "pw",
      port: 1,
      pid: 10,
      model: "m",
      models: ["a", "b"],
    };
    expect(sameServerInfos([server], [{ ...server, models: ["a", "b"] }])).toBe(true);
    expect(sameServerInfos([server], [{ ...server, pid: 11 }])).toBe(false);
    expect(sameServerInfos([server], [{ ...server, models: ["a"] }])).toBe(false);

    const info: ContextRuntimeInfo = {
      contextHash: "hash-1",
      state: "active",
      workspaces: ["w1"],
      features: [],
      lastActivityAt: 1,
    };
    expect(sameRuntimeInfos([info], [{ ...info, workspaces: ["w1"] }])).toBe(true);
    expect(sameRuntimeInfos([info], [{ ...info, state: "suspended" }])).toBe(false);
    expect(sameRuntimeInfos([info], [{ ...info, features: ["f1"] }])).toBe(false);
  });

  test("el poll no re-renderiza si contexts y runtime no cambian", async () => {
    vi.useFakeTimers();
    try {
      const onRender = vi.fn();
      const { result, unmount } = setup({ onRender });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1_000);
      });
      expect(result.current.workspaces).toHaveLength(1);
      expect(result.current.selectedId).toBe("w1");
      const rendersBefore = onRender.mock.calls.length;

      await act(async () => {
        await vi.advanceTimersByTimeAsync(WORKSPACES_POLL_IDLE_MS + 100);
      });
      expect(onRender.mock.calls.length).toBe(rendersBefore);
      unmount();
    } finally {
      vi.useRealTimers();
    }
  });

  test("pausa el poll con la ventana oculta y reanuda al mostrarla", async () => {
    vi.useFakeTimers();
    const visibility = vi.spyOn(document, "visibilityState", "get").mockReturnValue("visible");
    try {
      const { status, unmount } = setup();
      await act(async () => {
        await vi.advanceTimersByTimeAsync(1_000);
      });
      const callsBefore = status.mock.calls.length;
      expect(callsBefore).toBe(0);

      visibility.mockReturnValue("hidden");
      act(() => {
        document.dispatchEvent(new Event("visibilitychange"));
      });
      await act(async () => {
        await vi.advanceTimersByTimeAsync(60_000);
      });
      expect(status).toHaveBeenCalledTimes(callsBefore);

      visibility.mockReturnValue("visible");
      await act(async () => {
        document.dispatchEvent(new Event("visibilitychange"));
        await vi.advanceTimersByTimeAsync(0);
      });
      expect(status).toHaveBeenCalledTimes(callsBefore + 1);
      unmount();
    } finally {
      visibility.mockRestore();
      vi.useRealTimers();
    }
  });
});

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

describe("useWorkspaces.runtime", () => {
  const suspended: ContextRuntimeInfo = {
    contextHash: "hash-1",
    state: "suspended",
    workspaces: ["w1"],
    features: [],
    lastActivityAt: 1,
    suspendedAt: 2,
  };

  test("reanuda una vez el workspace suspendido seleccionado", async () => {
    const { result, start } = setup({ runtime: [suspended] });
    await waitFor(() => expect(result.current.workspaces).toHaveLength(1));

    await waitFor(() => expect(start).toHaveBeenCalledTimes(1));
    expect(start).toHaveBeenCalledWith("w1");
    expect(result.current.runtimeFor("w1", "hash-1")?.state).toBe("suspended");
  });

  test("no reanuda si el contexto ya está arrancando o activo", async () => {
    const starting = setup({
      runtime: [{ ...suspended, state: "starting" }],
    });
    await waitFor(() => expect(starting.result.current.workspaces).toHaveLength(1));
    expect(starting.start).not.toHaveBeenCalled();

    const active = setup({
      runtime: [{ ...suspended, state: "active" }],
    });
    await waitFor(() => expect(active.result.current.workspaces).toHaveLength(1));
    expect(active.start).not.toHaveBeenCalled();
  });

  test("un fallo de reanudación no reintenta en bucle", async () => {
    const { result, start } = setup({ runtime: [suspended], startError: "boom" });
    await waitFor(() => expect(result.current.workspaces).toHaveLength(1));
    await waitFor(() => expect(start).toHaveBeenCalledTimes(1));
    await act(async () => {
      await Promise.resolve();
    });
    expect(start).toHaveBeenCalledTimes(1);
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
