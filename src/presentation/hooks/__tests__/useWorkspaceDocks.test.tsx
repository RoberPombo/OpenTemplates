import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CommandActionsProvider, useCommandActions } from "../../context/CommandActions";
import { CompositionRoot } from "../../../CompositionRoot";
import { prefKeys } from "../../../domain/repositories/Preferences";
import type { ServerInfo } from "../../../types";
import { useWorkspaceDocks } from "../useWorkspaceDocks";

const server: ServerInfo = {
  workspaceId: "w1",
  baseUrl: "http://127.0.0.1:4096",
  password: "pw",
  port: 4096,
  pid: 42,
};

type Actions = ReturnType<typeof useCommandActions>;

function setup(
  options: {
    server?: ServerInfo;
    terminalGateway?: unknown;
    onOpenSettings?: ((...args: unknown[]) => void) | null;
    onToggleSessions?: (() => void) | null;
  } = {},
) {
  const root = new CompositionRoot();
  const client = { session: {} };
  let actions = null as unknown as Actions;
  function Probe() {
    actions = useCommandActions();
    return null;
  }
  const wrapper = ({ children }: { children: ReactNode }) => (
    <AppProvider root={root}>
      <CommandActionsProvider>
        <Probe />
        {children}
      </CommandActionsProvider>
    </AppProvider>
  );
  const onOpenSettings = vi.fn();
  const onToggleSessions = vi.fn();
  const view = renderHook(
    () =>
      useWorkspaceDocks({
        root,
        workspaceId: "w1",
        server: "server" in options ? options.server : server,
        client: client as never,
        terminalGateway: ("terminalGateway" in options ? options.terminalGateway : {}) as never,
        onOpenSettings:
          options.onOpenSettings === null ? undefined : (options.onOpenSettings ?? onOpenSettings),
        onToggleSessions:
          options.onToggleSessions === null
            ? undefined
            : (options.onToggleSessions ?? onToggleSessions),
      }),
    { wrapper },
  );
  return { root, client, onOpenSettings, onToggleSessions, actions: () => actions, ...view };
}

beforeEach(() => {
  localStorage.clear();
});

describe("useWorkspaceDocks — estado inicial y persistencia", () => {
  test("prioriza terminal, vista y panel abierto/cerrado guardados", () => {
    localStorage.setItem(prefKeys.terminalOpen, "1");
    localStorage.setItem(prefKeys.previewOpen, "1");
    expect(setup().result.current.dock).toBe("terminal");

    localStorage.clear();
    localStorage.setItem(prefKeys.previewOpen, "1");
    expect(setup().result.current.dock).toBe("vista");

    localStorage.clear();
    localStorage.setItem(prefKeys.panelOpen, "0");
    localStorage.setItem(prefKeys.panelTab("w1"), "cambios");
    expect(setup().result.current.dock).toBeNull();

    localStorage.clear();
    localStorage.setItem(prefKeys.panelTab("w1"), "cambios");
    expect(setup().result.current.dock).toBe("cambios");

    localStorage.setItem(prefKeys.panelTab("w1"), "desconocido");
    expect(setup().result.current.dock).toBe("resumen");
  });

  test("abrir una pestaña de inspector recuerda tab y cierra las demás", () => {
    const { result } = setup();
    expect(result.current.dock).toBe("resumen");

    act(() => result.current.openDock("cambios"));
    expect(result.current.dock).toBe("cambios");
    expect(localStorage.getItem(prefKeys.panelOpen)).toBe("1");
    expect(localStorage.getItem(prefKeys.panelTab("w1"))).toBe("cambios");
    expect(localStorage.getItem(prefKeys.terminalOpen)).toBe("0");
    expect(localStorage.getItem(prefKeys.previewOpen)).toBe("0");

    act(() => result.current.openDock("vista"));
    expect(result.current.dock).toBe("vista");
    expect(localStorage.getItem(prefKeys.panelOpen)).toBe("0");
    expect(localStorage.getItem(prefKeys.previewOpen)).toBe("1");

    act(() => result.current.openDock("terminal"));
    expect(localStorage.getItem(prefKeys.terminalOpen)).toBe("1");
    expect(localStorage.getItem(prefKeys.previewOpen)).toBe("0");
    expect(localStorage.getItem(prefKeys.panelTab("w1"))).toBe("cambios");

    act(() => result.current.closeDock());
    expect(result.current.dock).toBeNull();
    expect(localStorage.getItem(prefKeys.panelOpen)).toBe("0");
  });

  test("toggleDock alterna y togglePanel cierra si ya hay inspector abierto", () => {
    const { result } = setup();
    act(() => result.current.toggleDock("cambios"));
    expect(result.current.dock).toBe("cambios");
    act(() => result.current.toggleDock("cambios"));
    expect(result.current.dock).toBeNull();

    act(() => result.current.togglePanel());
    expect(result.current.dock).toBe("resumen");
    act(() => result.current.togglePanel());
    expect(result.current.dock).toBeNull();

    act(() => result.current.openDock("terminal"));
    act(() => result.current.togglePanel());
    expect(result.current.dock).toBe("resumen");

    act(() => result.current.toggleTerminal());
    expect(result.current.dock).toBe("terminal");
    act(() => result.current.toggleTerminal());
    expect(result.current.dock).toBeNull();

    act(() => result.current.togglePreview());
    expect(result.current.dock).toBe("vista");
    act(() => result.current.openChanges());
    expect(result.current.dock).toBe("cambios");
    act(() => result.current.toggleChanges());
    expect(result.current.dock).toBeNull();
    act(() => result.current.toggleChanges());
    expect(result.current.dock).toBe("cambios");
    act(() => result.current.closeActivePanel());
    expect(result.current.dock).toBeNull();
  });
});

describe("useWorkspaceDocks — comandos de la paleta", () => {
  test("registra acciones habilitadas con servidor y las despacha", () => {
    const { result, actions, client, onOpenSettings, onToggleSessions } = setup();
    const registry = actions();

    expect(registry.entries["workspace.settings"]?.enabled).toBe(true);
    expect(registry.entries["panel.toggle"]?.enabled).toBe(true);
    expect(registry.entries["panel.sessions"]?.enabled).toBe(true);
    expect(registry.entries["panel.terminal"]?.enabled).toBe(true);
    expect(registry.entries["panel.diff"]?.enabled).toBe(true);
    expect(registry.entries["panel.preview"]?.enabled).toBe(true);
    expect(registry.entries["panel.close"]?.enabled).toBe(true);

    act(() => {
      expect(registry.run("workspace.settings")).toBe(true);
    });
    expect(onOpenSettings).toHaveBeenCalledWith(client);

    act(() => {
      registry.run("panel.toggle");
    });
    expect(result.current.dock).toBeNull();
    expect(actions().entries["panel.close"]?.enabled).toBe(false);

    act(() => {
      registry.run("panel.sessions");
    });
    expect(onToggleSessions).toHaveBeenCalledTimes(1);

    act(() => {
      registry.run("panel.terminal");
    });
    expect(result.current.dock).toBe("terminal");

    act(() => {
      registry.run("panel.diff");
    });
    expect(result.current.dock).toBe("cambios");

    act(() => {
      registry.run("panel.preview");
    });
    expect(result.current.dock).toBe("vista");

    act(() => {
      registry.run("panel.close");
    });
    expect(result.current.dock).toBeNull();
  });

  test("sin servidor o sin terminal las acciones quedan deshabilitadas con motivo", () => {
    const { actions } = setup({ server: undefined, terminalGateway: null });
    const registry = actions();
    expect(registry.entries["panel.toggle"]?.enabled).toBe(false);
    expect(registry.entries["panel.sessions"]?.enabled).toBe(false);
    expect(registry.entries["panel.terminal"]?.enabled).toBe(false);
    expect(registry.entries["panel.diff"]?.enabled).toBe(false);
    expect(registry.entries["panel.preview"]?.enabled).toBe(false);
    expect(registry.entries["panel.close"]?.enabled).toBe(false);
    expect(registry.entries["panel.toggle"]?.reason).toContain("Arranca el workspace");
    expect(registry.run("panel.toggle")).toBe(false);
    expect(registry.entries["workspace.settings"]?.enabled).toBe(true);
  });

  test("sin callbacks opcionales los comandos asociados siguen funcionando sin romper", () => {
    const { actions } = setup({
      terminalGateway: null,
      onOpenSettings: null,
      onToggleSessions: null,
    });
    const registry = actions();
    expect(registry.entries["workspace.settings"]?.enabled).toBe(true);
    expect(registry.entries["panel.sessions"]?.enabled).toBe(false);
    expect(registry.entries["panel.terminal"]?.enabled).toBe(false);
    act(() => {
      expect(registry.run("workspace.settings")).toBe(true);
    });
  });
});
