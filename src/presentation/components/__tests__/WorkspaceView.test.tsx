import { describe, expect, test, vi } from "vitest";
import type React from "react";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { WorkspaceView } from "../WorkspaceView";
import { AppProvider } from "../../context/AppContext";
import type { CompositionRoot } from "../../../CompositionRoot";
import type { ServerInfo } from "../../../types";
import {
  makeFakeClient,
  makePreviewGateway,
  makeTerminalGateway,
  makeWorkspace,
} from "../../../tests/fakes";

vi.mock("@xterm/xterm", () => {
  class Terminal {
    cols = 80;
    rows = 24;
    write = vi.fn();
    open = vi.fn();
    loadAddon = vi.fn();
    focus = vi.fn();
    dispose = vi.fn();
    onData = vi.fn(() => ({ dispose: vi.fn() }));
  }
  return { Terminal };
});

vi.mock("@xterm/addon-fit", () => ({
  FitAddon: class {
    fit() {}
  },
}));

const server: ServerInfo = {
  workspaceId: "w1",
  baseUrl: "http://127.0.0.1:4096",
  password: "secreto",
  port: 4096,
  pid: 42,
};

function setup(
  sharedWith: string[] = [],
  extra: Partial<React.ComponentProps<typeof WorkspaceView>> = {},
  rootExtra: Partial<CompositionRoot> = {},
) {
  const store = new Map<string, string>([
    ["opentemplates:panel", "0"],
    ["opentemplates:session:w1", "s1"],
  ]);
  const preferences = {
    get: (key: string) => store.get(key) ?? null,
    set: (key: string, value: string) => {
      store.set(key, value);
    },
    remove: (key: string) => {
      store.delete(key);
    },
  };
  const terminals = makeTerminalGateway();
  const preview = makePreviewGateway();
  const { client } = makeFakeClient({
    sessionDiff: [
      {
        file: "notas.txt",
        patch: "diff --git a/notas.txt b/notas.txt\n@@ -1 +1 @@\n-dos\n+dos cambiado\n",
        additions: 1,
        deletions: 1,
        status: "modified",
      },
    ],
  });
  const root = {
    preferences,
    resources: { usage: vi.fn(async () => null) },
    provideChatGateway: () => client,
    provideTerminalGateway: () => terminals.gateway,
    providePreviewGateway: () => preview.gateway,
    contexts: { lease: vi.fn(async () => undefined) },
    ...rootExtra,
  } as unknown as CompositionRoot;
  render(
    <AppProvider root={root}>
      <WorkspaceView
        workspace={makeWorkspace()}
        sharedWith={sharedWith}
        server={server}
        starting={false}
        onStart={vi.fn()}
        onUpdated={vi.fn()}
        worktreesRoot="/wt"
        repoPath={null}
        {...extra}
      />
    </AppProvider>,
  );
  return { client, store, terminals, preview };
}

describe("WorkspaceView — estado del contexto", () => {
  test("sin servidor suspendido muestra el estado y permite reanudar", () => {
    const onStart = vi.fn();
    setup([], {
      server: undefined,
      starting: false,
      onStart,
      runtime: {
        contextHash: "hash-1",
        state: "suspended",
        workspaces: ["w1"],
        features: [],
        lastActivityAt: 1,
        suspendedAt: 2,
        lastFreedBytes: 4 * 1024 * 1024,
        lastResumeMs: 120,
      },
    });

    expect(screen.getByText("Contexto suspendido")).toBeInTheDocument();
    expect(screen.getByText(/4 MB liberados/)).toBeInTheDocument();
    expect(screen.getByText(/120 ms/)).toBeInTheDocument();
    expect(screen.getAllByRole("button", { name: "Reanudar contexto" })).toHaveLength(2);
  });

  test("sin servidor arrancando muestra el progreso", () => {
    setup([], {
      server: undefined,
      runtime: {
        contextHash: "hash-1",
        state: "starting",
        workspaces: ["w1"],
        features: [],
        lastActivityAt: 1,
      },
    });

    expect(screen.getByText("Reanudando contexto")).toBeInTheDocument();
    for (const button of screen.getAllByRole("button", { name: "Reanudando…" })) {
      expect(button).toBeDisabled();
    }
  });
});

describe("WorkspaceView — panel de cambios", () => {
  test("el selector de la cabecera elige agente", async () => {
    const user = userEvent.setup();
    const workspace = makeWorkspace({
      agents: [
        { id: "backend", path: "/agents/backend.md", source: "profile" },
        { id: "frontend", path: "/agents/frontend.md", source: "profile" },
      ],
    });
    setup([], { workspace });
    const select = await screen.findByRole("combobox", { name: "Agente del workspace" });
    await user.selectOptions(select, "frontend");
    expect(select).toHaveValue("frontend");
  });

  test("muestra con qué workspaces comparte servidor", () => {
    setup(["Backend", "Métricas"]);
    expect(screen.getByText(/comparte servidor con Backend, Métricas/)).toBeInTheDocument();
  });

  test("el botón Cambios abre el panel en esa pestaña y la recuerda", async () => {
    const user = userEvent.setup();
    const { client, store } = setup();
    expect(screen.queryByRole("tab", { name: "Cambios" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Cambios" }));
    expect(await screen.findByLabelText("Panel: Cambios")).toBeInTheDocument();
    await waitFor(() => expect(client.session.diff).toHaveBeenCalledWith({ sessionID: "s1" }));
    expect(await screen.findByText("notas.txt")).toBeInTheDocument();
    expect(store.get("opentemplates:panel")).toBe("1");
    expect(store.get("opentemplates:panel-tab:w1")).toBe("cambios");
  });

  test("el riel cambia entre resumen, contexto, cambios y ficheros", async () => {
    const user = userEvent.setup();
    const { client, store } = setup();
    await user.click(screen.getByRole("button", { name: "Resumen" }));
    expect(await screen.findByLabelText("Panel: Resumen")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Contexto" }));
    expect(await screen.findByLabelText("Panel: Contexto")).toBeInTheDocument();
    await waitFor(() => expect(client.session.contextUsage).toHaveBeenCalled());
    expect(store.get("opentemplates:panel-tab:w1")).toBe("contexto");
    await user.click(screen.getByRole("button", { name: "Ficheros" }));
    expect(await screen.findByLabelText("Panel: Ficheros")).toBeInTheDocument();
    await waitFor(() => expect(client.file.list).toHaveBeenCalled());
  });

  test("el riel abre Logs, sigue la sesión activa y recuerda la pestaña", async () => {
    const user = userEvent.setup();
    const { client, store } = setup();
    await user.click(screen.getByRole("button", { name: "Logs" }));
    expect(await screen.findByLabelText("Panel: Logs")).toBeInTheDocument();
    expect(await screen.findByRole("region", { name: "Logs de la sesión" })).toBeInTheDocument();
    await waitFor(() =>
      expect(client.session.log).toHaveBeenCalledWith(
        expect.objectContaining({ sessionID: "s1", follow: true }),
      ),
    );
    expect(store.get("opentemplates:panel-tab:w1")).toBe("logs");
  });

  test("el riel abre Media y con el flag apagado no pide assets", async () => {
    const user = userEvent.setup();
    const { client, store } = setup();
    await user.click(screen.getByRole("button", { name: "Media" }));
    expect(await screen.findByLabelText("Panel: Media")).toBeInTheDocument();
    expect(
      screen.getByText(/El panel de media está desactivado\. Activa «Assets de sesión»/),
    ).toBeInTheDocument();
    expect(client.asset.list).not.toHaveBeenCalled();
    expect(store.get("opentemplates:panel-tab:w1")).toBe("media");
  });

  test("con el flag experimental de assets activo lista la media de la sesión", async () => {
    const user = userEvent.setup();
    const { client } = setup([], {
      workspace: makeWorkspace({ experimentalSessionAsset: true }),
    });
    await user.click(screen.getByRole("button", { name: "Media" }));
    expect(await screen.findByText("Sin media en esta sesión.")).toBeInTheDocument();
    await waitFor(() =>
      expect(client.asset.list).toHaveBeenCalledWith(
        expect.objectContaining({ sessionID: "s1", counts: true }),
      ),
    );
  });

  test("el botón Vista abre la vista previa y la cierra sin tocar el servidor", async () => {
    const user = userEvent.setup();
    const { preview, store } = setup();
    expect(screen.queryByRole("region", { name: "Vista previa de la aplicación" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Vista" }));
    expect(
      await screen.findByRole("region", { name: "Vista previa de la aplicación" }),
    ).toBeInTheDocument();
    await waitFor(() => expect(preview.probe).toHaveBeenCalledWith("http://localhost:5173"));
    expect(store.get("opentemplates:preview")).toBe("1");

    await user.click(screen.getByRole("button", { name: "Vista" }));
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Vista previa de la aplicación" })).toBeNull(),
    );
    expect(store.get("opentemplates:preview")).toBe("0");
  });

  test("el botón Terminal abre y cierra el dock sin borrar los PTYs", async () => {
    const user = userEvent.setup();
    const { terminals, store } = setup();
    expect(screen.queryByRole("region", { name: "Terminal del workspace" })).toBeNull();

    await user.click(screen.getByRole("button", { name: "Terminal" }));
    expect(
      await screen.findByRole("region", { name: "Terminal del workspace" }),
    ).toBeInTheDocument();
    expect(await screen.findByRole("tab", { name: "Terminal 1" })).toBeInTheDocument();
    expect(terminals.create).toHaveBeenCalledTimes(1);
    expect(store.get("opentemplates:terminal")).toBe("1");

    await user.click(screen.getByRole("button", { name: "Terminal" }));
    await waitFor(() =>
      expect(screen.queryByRole("region", { name: "Terminal del workspace" })).toBeNull(),
    );
    expect(store.get("opentemplates:terminal")).toBe("0");
    expect(terminals.remove).not.toHaveBeenCalled();
  });
});

describe("WorkspaceView — reparar worktree missing", () => {
  test("worktree missing ofrece «Reparar» y llama onRepair", async () => {
    const user = userEvent.setup();
    const onRepair = vi.fn();
    setup([], {
      workspace: makeWorkspace({
        mode: "worktree",
        missing: true,
        projectPath: "/wt/feature",
        worktreePath: "/wt/feature",
        branch: "feature",
      }),
      server: undefined,
      onRepair,
    });
    const button = screen.getByRole("button", { name: "Reparar" });
    await user.click(button);
    expect(onRepair).toHaveBeenCalledTimes(1);
    expect(screen.getByText(/carpeta de este workspace ya no existe/)).toBeInTheDocument();
  });

  test("adhoc missing no ofrece «Reparar»", () => {
    setup([], {
      workspace: makeWorkspace({ mode: "adhoc", missing: true }),
      server: undefined,
      onRepair: vi.fn(),
    });
    expect(screen.queryByRole("button", { name: "Reparar" })).not.toBeInTheDocument();
  });

  test("principal missing no ofrece «Reparar»", () => {
    setup([], {
      workspace: makeWorkspace({ mode: "principal", missing: true }),
      server: undefined,
      onRepair: vi.fn(),
    });
    expect(screen.queryByRole("button", { name: "Reparar" })).not.toBeInTheDocument();
  });
});

describe("WorkspaceView — Arena", () => {
  test("monta el botón Arena en el hueco de la barra lateral", async () => {
    const slot = document.createElement("div");
    slot.id = "sidebar-arena-slot";
    document.body.append(slot);
    try {
      setup();
      const button = await screen.findByRole("button", { name: "Arena" });
      expect(button.parentElement).toBe(slot);
    } finally {
      slot.remove();
    }
  });
});

describe("WorkspaceView — actualizar base del perfil", () => {
  test("ofrece actualizar, muestra el estado ocupado y llama al callback", async () => {
    const user = userEvent.setup();
    let resolve!: () => void;
    const pending = new Promise<void>((done) => {
      resolve = done;
    });
    const onUpdateProfile = vi.fn(() => pending);
    setup([], {
      workspace: makeWorkspace({ profilePending: true }),
      server: undefined,
      onUpdateProfile,
    });

    expect(screen.getByText(/revisión más nueva/)).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Actualizar ahora" }));
    expect(onUpdateProfile).toHaveBeenCalledWith("w1");
    expect(screen.getByRole("button", { name: "Actualizando…" })).toBeDisabled();

    await act(async () => {
      resolve();
      await pending;
    });
    expect(screen.getByRole("button", { name: "Actualizar ahora" })).toBeEnabled();
  });

  test("si actualizar falla muestra el error", async () => {
    const user = userEvent.setup();
    setup([], {
      workspace: makeWorkspace({ profilePending: true }),
      server: undefined,
      onUpdateProfile: vi.fn(async () => {
        throw new Error("perfil roto");
      }),
    });
    await user.click(screen.getByRole("button", { name: "Actualizar ahora" }));
    expect(await screen.findByText(/No se pudo abrir el perfil: perfil roto/)).toBeInTheDocument();
  });
});
