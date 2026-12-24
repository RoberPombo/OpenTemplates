import { describe, expect, test, vi } from "vitest";
import { act, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SettingsDialog, type SettingsSectionId } from "../SettingsDialog";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import type { Library, Repo, ProfileManifest } from "../../../types";

// Caracterización de las secciones de biblioteca del diálogo unificado con
// los puertos fake inyectados por CompositionRoot.

const repo: Repo = {
  id: "r1",
  name: "Repo",
  path: "/repo",
  remote: null,
  provider: "github",
  mainBranch: "main",
  createdAt: 0,
  updatedAt: 0,
};

const profile: ProfileManifest = {
  id: "plantilla",
  name: "Plantilla",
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

const library: Library = {
  agents: [
    { id: "a1", name: "Agente", description: "Agente global", path: "/a1", source: "global" },
  ],
  commands: [],
  plugins: [],
  skills: [{ id: "s1", name: "Skill", description: "Skill global", path: "/s1", source: "global" }],
  mcps: [{ name: "mcp-a", config: { url: "http://a" }, source: "global" }],
};

function setup(
  profiles: ProfileManifest[] = [profile],
  initialSection: SettingsSectionId = "repos",
  models?: () => Promise<Array<Record<string, unknown>>>,
  providers?: () => Promise<string[]>,
) {
  let stored = [...profiles];
  const reposList = vi.fn(async () => [repo]);
  const add = vi.fn(async () => repo);
  const refresh = vi.fn(async () => repo);
  const remove = vi.fn(async () => undefined);
  const save = vi.fn(async (manifest: ProfileManifest) => {
    const saved = { ...manifest };
    stored = [saved];
    return saved;
  });
  const saveAgentsMd = vi.fn(async () => "");
  const list = vi.fn(async () => stored);
  const deleteProfile = vi.fn(async () => undefined);
  const agentsMd = vi.fn(async () => "# AGENTS");
  const globalAgentsMd = vi.fn(async () => "# GLOBAL");
  const saveGlobalAgentsMd = vi.fn(async () => "");
  const machineAgentsMd = vi.fn(async () => "# GLOBAL REAL");
  const saveMachineAgentsMd = vi.fn(async () => undefined);
  const repoAgentsMd = vi.fn(async () => "# REPO REAL");
  const saveRepoAgentsMd = vi.fn(async () => undefined);
  const getSettings = vi.fn(async () => ({
    version: 2,
    worktreesRoot: "/wt",
    defaultProfileId: null,
    suspendInactiveContexts: true,
    contextIdleMinutes: 30,
  }));
  const saveSettings = vi.fn(async (settings: Record<string, unknown>) => settings);
  const lease = vi.fn(async () => undefined);
  const contextRuntime = vi.fn(async () => [
    {
      contextHash: "hash-suspendido",
      state: "suspended" as const,
      workspaces: ["w1"],
      features: [],
      lastActivityAt: 1,
      suspendedAt: 2,
      lastResumeMs: 123,
      lastFreedBytes: 4 * 1024 * 1024,
    },
  ]);
  const confirm = vi.fn(() => true);
  const pickDirectory = vi.fn(async () => "/nuevo/repo");
  const contextCandidate = {
    hash: "contexto-sin-uso",
    root: "/repo",
    sizeBytes: 2048,
    updatedAt: 0,
    staleWorkspaces: ["w-borrado"],
  };
  const contextCandidates = vi.fn(async () => [contextCandidate]);
  const deleteContexts = vi.fn(async (hashes: string[]) => ({
    deleted: hashes,
    skipped: [],
    errors: [],
    freedBytes: 2048,
  }));
  const listModels = vi.fn(
    models ??
      (async () => [
        {
          key: "anthropic/claude",
          providerID: "anthropic",
          id: "claude",
          name: "Claude",
          inputModalities: ["text"],
          outputModalities: ["text"],
        },
        {
          key: "openai/gpt",
          providerID: "openai",
          id: "gpt",
          name: "GPT",
          inputModalities: ["text", "image"],
          outputModalities: ["text"],
        },
      ]),
  );

  const listProviders = vi.fn(providers ?? (async () => ["ollama"]));
  const root = new CompositionRoot({
    repos: { list: reposList, add, refresh, remove } as never,
    profiles: {
      save,
      saveAgentsMd,
      saveGlobalAgentsMd,
      list,
      delete: deleteProfile,
      agentsMd,
      globalAgentsMd,
      machineAgentsMd,
      saveMachineAgentsMd,
      repoAgentsMd,
      saveRepoAgentsMd,
    } as never,
    settings: { get: getSettings, save: saveSettings } as never,
    modelCatalog: { list: listModels, providers: listProviders } as never,
    confirm: { confirm } as never,
    folderPicker: { pickDirectory } as never,
    contexts: {
      candidates: contextCandidates,
      delete: deleteContexts,
      runtime: contextRuntime,
      lease,
    } as never,
    library: {
      mcps: async () => library.mcps,
      skills: async () => library.skills,
    } as never,
    skillCatalog: { sources: async () => [] } as never,
    mcpCatalog: { sources: async () => [] } as never,
    pluginCatalog: { sources: async () => [] } as never,
  });

  const onReposChanged = vi.fn();
  const onProfilesChanged = vi.fn();
  const onWorktreesRootChanged = vi.fn();
  render(
    <AppProvider root={root}>
      <SettingsDialog
        workspace={null}
        client={null}
        repos={[repo]}
        profiles={profiles}
        library={library}
        workspaces={[]}
        worktreesRoot="/wt"
        defaultProfileId={null}
        onReposChanged={onReposChanged}
        onProfilesChanged={onProfilesChanged}
        onWorktreesRootChanged={onWorktreesRootChanged}
        initialSection={initialSection}
        onClose={vi.fn()}
      />
    </AppProvider>,
  );

  return {
    root,
    add,
    refresh,
    remove,
    listRepos: reposList,
    listModels,
    listProviders,
    save,
    saveAgentsMd,
    saveGlobalAgentsMd,
    list,
    deleteProfile,
    agentsMd,
    globalAgentsMd,
    machineAgentsMd,
    saveMachineAgentsMd,
    repoAgentsMd,
    saveRepoAgentsMd,
    getSettings,
    saveSettings,
    confirm,
    pickDirectory,
    contextCandidates,
    deleteContexts,
    contextRuntime,
    lease,
    onReposChanged,
    onProfilesChanged,
    onWorktreesRootChanged,
  };
}

describe("SettingsDialog — repos", () => {
  test("añadir repo usa el selector y recarga la lista", async () => {
    const user = userEvent.setup();
    const { add, listRepos, pickDirectory, onReposChanged } = setup();

    await user.click(screen.getByRole("button", { name: /Añadir repo/ }));

    expect(pickDirectory).toHaveBeenCalledWith("Elegir repositorio git");
    expect(add).toHaveBeenCalledWith("/nuevo/repo");
    await waitFor(() => expect(listRepos).toHaveBeenCalled());
    expect(onReposChanged).toHaveBeenCalledWith([repo]);
  });

  test("quitar repo pide confirmación y delega en el puerto", async () => {
    const user = userEvent.setup();
    const { remove, confirm, onReposChanged } = setup();

    await user.click(screen.getByRole("button", { name: "Quitar" }));

    expect(confirm).toHaveBeenCalledWith(expect.stringContaining("Repo"), expect.anything());
    expect(remove).toHaveBeenCalledWith("r1");
    expect(onReposChanged).toHaveBeenCalledWith([repo]);
  });
});

describe("SettingsDialog — perfiles", () => {
  test("la lista resume la configuración y abre el editor al editar", async () => {
    const user = userEvent.setup();
    setup([profile], "profiles");

    expect(screen.getByText("Plantilla")).toBeInTheDocument();
    expect(screen.getByText("0 agentes")).toBeInTheDocument();
    expect(screen.getByText("Code Mode")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Editar perfil Plantilla" }));

    expect(await screen.findByRole("dialog", { name: /Editar «Plantilla»/ })).toBeInTheDocument();
  });

  test("crea un perfil nuevo con id derivado del nombre y modelos normalizados", async () => {
    const user = userEvent.setup();
    const { save, saveAgentsMd, list, onProfilesChanged } = setup([profile], "profiles");

    await user.click(screen.getByRole("button", { name: /Nuevo perfil/ }));
    await user.type(screen.getByLabelText("Nombre"), "Backend review");
    await user.click(screen.getByRole("tab", { name: "Modelos" }));
    const models = await screen.findByRole("combobox", { name: "Modelos del perfil" });
    await user.click(models);
    await user.type(models, "claude");
    await user.click(await screen.findByRole("option", { name: /claude/ }));
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "backend-review",
        name: "Backend review",
        models: ["anthropic/claude"],
        model: null,
      }),
    );
    expect(saveAgentsMd).toHaveBeenCalledWith("backend-review", "");
    await waitFor(() => expect(list).toHaveBeenCalled());
    expect(onProfilesChanged).toHaveBeenCalledWith([
      expect.objectContaining({ id: "backend-review", name: "Backend review" }),
    ]);
  });

  test("mientras carga el catálogo el selector sigue disponible y muestra las opciones al llegar", async () => {
    const user = userEvent.setup();
    let resolveModels: (models: Array<Record<string, unknown>>) => void = () => {};
    const pending = new Promise<Array<Record<string, unknown>>>((resolve) => {
      resolveModels = resolve;
    });
    setup([profile], "profiles", () => pending);

    await user.click(screen.getByRole("button", { name: /Nuevo perfil/ }));
    await user.click(screen.getByRole("tab", { name: "Modelos" }));
    const models = await screen.findByRole("combobox", { name: "Modelos del perfil" });
    expect(models).toBeEnabled();
    await user.click(screen.getByRole("button", { name: "Mostrar opciones" }));
    expect(await screen.findByText("Cargando modelos…")).toBeInTheDocument();

    await act(async () => {
      resolveModels([
        {
          key: "opencode-go/muse-ember-1.1",
          providerID: "opencode-go",
          id: "muse-ember-1.1",
          name: "Muse Ember",
          inputModalities: ["text"],
          outputModalities: ["text"],
        },
      ]);
      await pending;
    });

    expect(
      await screen.findByRole("option", { name: /muse-ember-1.1 \(opencode-go\)/ }),
    ).toBeInTheDocument();
  });

  test("el selector de suscripción filtra los modelos disponibles", async () => {
    const user = userEvent.setup();
    setup([profile], "profiles");

    await user.click(screen.getByRole("button", { name: "Editar perfil Plantilla" }));
    await user.click(screen.getByRole("tab", { name: "Modelos" }));
    const subscription = await screen.findByRole("combobox", { name: "Suscripción" });
    await user.click(subscription);
    await user.click(await screen.findByRole("option", { name: "openai" }));

    const models = await screen.findByRole("combobox", { name: "Modelos del perfil" });
    await user.click(models);

    expect(await screen.findByRole("option", { name: /gpt \(openai\)/ })).toBeInTheDocument();
    expect(screen.queryByRole("option", { name: /claude/ })).not.toBeInTheDocument();
  });

  test("sin nombre muestra error y no guarda", async () => {
    const user = userEvent.setup();
    const { save } = setup([profile], "profiles");

    await user.click(screen.getByRole("button", { name: /Nuevo perfil/ }));
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    expect(screen.getByText("El perfil necesita un nombre.")).toBeInTheDocument();
    expect(save).not.toHaveBeenCalled();
  });

  test("editar un perfil muestra el AGENTS.md global real y guarda sus cambios", async () => {
    const user = userEvent.setup();
    const { saveMachineAgentsMd } = setup([profile], "profiles");

    await user.click(screen.getByRole("button", { name: "Editar perfil Plantilla" }));
    expect(await screen.findByLabelText("Nombre")).toHaveValue("Plantilla");
    await user.click(screen.getByRole("tab", { name: "AGENTS.md" }));

    const global = await screen.findByLabelText("AGENTS.md global de la máquina");
    expect(global).toHaveValue("# GLOBAL REAL");
    await user.clear(global);
    await user.type(global, "# GLOBAL NUEVO");
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    expect(saveMachineAgentsMd).toHaveBeenCalledWith("# GLOBAL NUEVO");
  });

  test("guardar guarda el recorte de skills por agente", async () => {
    const user = userEvent.setup();
    const conRoles: ProfileManifest = {
      ...profile,
      id: "roles",
      name: "Roles",
      agents: ["a1"],
      skills: ["s1"],
      mcps: ["mcp-a"],
    };
    const { save } = setup([conRoles], "profiles");

    await user.click(screen.getByRole("button", { name: "Editar perfil Roles" }));
    await user.click(screen.getByRole("tab", { name: "Agentes" }));
    expect(await screen.findByText("Qué ve cada agente")).toBeInTheDocument();
    await user.click(screen.getByLabelText("skills s1"));
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    expect(save).toHaveBeenCalledWith(
      expect.objectContaining({
        agentFilters: { a1: { skills: [] } },
      }),
    );
  });

  test("Code Mode y MCP directo se guardan en la config del perfil", async () => {
    const user = userEvent.setup();
    const conMcp: ProfileManifest = {
      ...profile,
      id: "con-mcp",
      name: "Con MCP",
      mcps: ["mcp-a"],
    };
    const { save } = setup([conMcp], "profiles");

    await user.click(screen.getByRole("button", { name: "Editar perfil Con MCP" }));
    await user.click(await screen.findByLabelText("Code Mode (execute)"));
    await user.click(screen.getByRole("tab", { name: "MCPs" }));
    await user.click(screen.getByRole("button", { name: "Code Mode de mcp-a" }));
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    await waitFor(() =>
      expect(save).toHaveBeenCalledWith(
        expect.objectContaining({
          directMcps: ["mcp-a"],
          permissions: [
            expect.objectContaining({ action: "execute", resource: "*", effect: "deny" }),
          ],
        }),
      ),
    );
  });

  test("configura el descubrimiento de un proveedor propio y lo guarda en el perfil", async () => {
    const user = userEvent.setup();
    const { save, listProviders } = setup([profile], "profiles");

    await user.click(screen.getByRole("button", { name: "Editar perfil Plantilla" }));
    await user.click(screen.getByRole("tab", { name: "Modelos" }));
    const select = await screen.findByRole("combobox", { name: "Descubrimiento de ollama" });
    expect(listProviders).toHaveBeenCalled();
    await user.click(select);
    await user.click(await screen.findByRole("option", { name: "OpenAI" }));
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    await waitFor(() =>
      expect(save).toHaveBeenCalledWith(
        expect.objectContaining({
          providerDiscovery: { ollama: "openai" },
        }),
      ),
    );
  });

  test("quitar el descubrimiento de un proveedor guardado limpia el mapa", async () => {
    const user = userEvent.setup();
    const conDiscovery: ProfileManifest = {
      ...profile,
      id: "con-discovery",
      name: "Con discovery",
      providerDiscovery: { ollama: "litellm" },
    };
    const { save } = setup([conDiscovery], "profiles");

    expect(screen.getByText("1 proveedor con descubrimiento")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Editar perfil Con discovery" }));
    await user.click(screen.getByRole("tab", { name: "Modelos" }));
    const select = await screen.findByRole("combobox", { name: "Descubrimiento de ollama" });
    await user.click(select);
    await user.click(await screen.findByRole("option", { name: "Sin descubrimiento" }));
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));

    await waitFor(() =>
      expect(save).toHaveBeenCalledWith(
        expect.objectContaining({
          providerDiscovery: {},
        }),
      ),
    );
  });

  test("los campos del editor de perfiles tienen nombre accesible", async () => {
    const user = userEvent.setup();
    setup([profile], "profiles");

    await user.click(screen.getByRole("button", { name: "Editar perfil Plantilla" }));
    expect(await screen.findByLabelText("Nombre")).toHaveValue("Plantilla");
    expect(screen.getByLabelText("Descripción")).toBeInTheDocument();
    expect(screen.getByLabelText("Revisión")).toHaveTextContent("v1");

    await user.click(screen.getByRole("tab", { name: "AGENTS.md" }));
    expect(screen.getByLabelText("AGENTS.md global de la máquina")).toBeInTheDocument();

    await user.click(screen.getByRole("tab", { name: "Modelos" }));
    expect(screen.getByRole("combobox", { name: "Modelos del perfil" })).toBeInTheDocument();
    expect(screen.getByRole("combobox", { name: "Modelo por defecto" })).toBeInTheDocument();
  });
});

describe("SettingsDialog — contextos", () => {
  test("lista candidatos y borra solo tras confirmar", async () => {
    const user = userEvent.setup();
    const { contextCandidates, deleteContexts, confirm } = setup([profile], "contexts");

    expect(await screen.findByLabelText("Borrar el contexto contexto-sin-uso")).toBeInTheDocument();
    expect(screen.getByText(/workspaces inexistentes: w-borrado/)).toBeInTheDocument();
    expect(screen.getByText(/se liberarán 2\.0 kB/)).toBeInTheDocument();
    expect(screen.getByText(/hash-suspendido/)).toBeInTheDocument();
    expect(screen.getByText(/liberó 4\.0 MB/)).toBeInTheDocument();
    expect(screen.getByText(/reanudación 123 ms/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Liberar 2.0 kB" }));

    expect(confirm).toHaveBeenCalledWith(expect.stringContaining("1 contexto"), expect.anything());
    expect(deleteContexts).toHaveBeenCalledWith(["contexto-sin-uso"]);
    expect(await screen.findByText(/Se liberaron 2\.0 kB en 1 contexto/)).toBeInTheDocument();
    await waitFor(() => expect(contextCandidates).toHaveBeenCalledTimes(2));
  });

  test("cancelar no borra ni recarga", async () => {
    const user = userEvent.setup();
    const { contextCandidates, deleteContexts, confirm } = setup([profile], "contexts");
    confirm.mockReturnValue(false);

    await user.click(await screen.findByRole("button", { name: "Liberar 2.0 kB" }));

    expect(deleteContexts).not.toHaveBeenCalled();
    expect(contextCandidates).toHaveBeenCalledTimes(1);
  });
});

describe("SettingsDialog — ajustes", () => {
  test("guardar la raíz de worktrees delega en settings y notifica la raíz resultante", async () => {
    const user = userEvent.setup();
    const { saveSettings, onWorktreesRootChanged } = setup([profile], "system");

    const input = screen.getByLabelText("Raíz de worktrees");
    await user.clear(input);
    await user.type(input, "/nuevo/wt");
    await user.click(screen.getByRole("button", { name: "Guardar ajustes" }));

    expect(saveSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        version: 2,
        worktreesRoot: "/nuevo/wt",
        defaultProfileId: null,
        suspendInactiveContexts: true,
        contextIdleMinutes: 30,
      }),
    );
    expect(onWorktreesRootChanged).toHaveBeenCalledWith("/nuevo/wt");
    expect(await screen.findByText("Ajustes guardados.")).toBeInTheDocument();
  });

  test("guarda la suspensión sin perder los demás ajustes", async () => {
    const user = userEvent.setup();
    const { saveSettings } = setup([profile], "system");

    const checkbox = await screen.findByLabelText("Suspender contextos inactivos");
    const minutes = screen.getByLabelText("Minutos sin actividad");
    await user.clear(minutes);
    await user.type(minutes, "45");
    await user.click(checkbox);
    await user.click(screen.getByRole("button", { name: "Guardar ajustes" }));

    expect(saveSettings).toHaveBeenCalledWith(
      expect.objectContaining({
        worktreesRoot: "/wt",
        suspendInactiveContexts: false,
        contextIdleMinutes: 45,
      }),
    );
  });
});
