type InvokeArgs = Record<string, unknown> | undefined;

const settings = {
  version: 1,
  worktreesRoot: "/tmp/openconf-ui-sandbox/worktrees",
  defaultProfileId: null,
  suspendInactiveContexts: true,
  contextIdleMinutes: 30,
};

const emptyLibrary = { agents: [], commands: [], plugins: [], skills: [], mcps: [] };
const emptyBootstrap = {
  workspaces: [],
  repos: [],
  profiles: [],
  subprofiles: [],
  settings,
  worktreesRoot: settings.worktreesRoot,
  running: [],
  dataDir: "/tmp/openconf-ui-sandbox/data",
  opencodeBin: "/sandbox/opencode",
  error: null,
  notices: ["Modo navegador: backend simulado en memoria; no se usan datos del usuario."],
};

const calls: Array<{ command: string; args: InvokeArgs }> = [];
const handlers: Record<string, (args: InvokeArgs) => unknown> = {
  bootstrap: () => structuredClone(emptyBootstrap),
  list_library: () => structuredClone(emptyLibrary),
  list_mcps: () => [],
  list_skills: () => [],
  list_features: () => [],
  workspace_status: () => [],
  context_runtime_status: () => [],
  get_settings: () => structuredClone(settings),
  save_settings: (args) => Object.assign(settings, args?.settings ?? {}),
};

declare global {
  interface Window {
    openconfUiSandbox?: {
      calls: typeof calls;
      settings: typeof settings;
    };
  }
}

if (typeof window !== "undefined") {
  window.openconfUiSandbox = { calls, settings };
}

export async function invoke<T>(command: string, args?: InvokeArgs): Promise<T> {
  calls.push({ command, args });
  const handler = handlers[command];
  if (!handler) {
    const message = `Modo navegador: el comando Tauri "${command}" no está simulado.`;
    console.warn(message);
    throw new Error(message);
  }
  return handler(args) as T;
}
