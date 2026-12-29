import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { ProfileEditorDialog } from "../settings/ProfileEditorDialog";
import type { Library, ProfileManifest, Repo } from "../../../types";

const baseProfile: ProfileManifest = {
  id: "p1",
  name: "Plantilla",
  description: "Perfil base",
  version: 2,
  agents: ["a1"],
  skills: ["s1"],
  mcps: ["mcp-a"],
  directMcps: [],
  commands: [],
  plugins: ["plugin-a"],
  pluginPackages: [],
  models: ["anthropic/claude", "openai/gpt"],
  model: "anthropic/claude",
  permissions: [],
  providerDiscovery: {},
  agentFilters: {},
  createdAt: 1,
  updatedAt: 1,
};

const library: Library = {
  agents: [
    { id: "a1", name: "Agente 1", description: "Global", path: "/a1", source: "global" },
    { id: "a2", name: "Agente 2", description: "Extra", path: "/a2", source: "global" },
  ],
  commands: [],
  plugins: [
    { id: "plugin-a", name: "Plugin A", description: "Plugin", path: "/p", source: "global" },
  ],
  skills: [{ id: "s1", name: "Skill 1", description: "Skill", path: "/s1", source: "global" }],
  mcps: [{ name: "mcp-a", config: { url: "http://a" }, source: "global" }],
};

const repos: Repo[] = [
  {
    id: "r1",
    name: "Repo Uno",
    path: "/repo-1",
    remote: null,
    provider: "github",
    mainBranch: "main",
    profileId: "p1",
    createdAt: 0,
    updatedAt: 0,
  },
  {
    id: "r2",
    name: "Repo Dos",
    path: "/repo-2",
    remote: null,
    provider: "github",
    mainBranch: "main",
    profileId: "p1",
    createdAt: 0,
    updatedAt: 0,
  },
];

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

function setup(
  options: {
    profile?: ProfileManifest | null;
    profiles?: ProfileManifest[];
    repos?: Repo[];
    agentsMd?: (id: string) => Promise<string>;
    globalAgentsMd?: (id: string) => Promise<string>;
    machineAgentsMd?: () => Promise<string>;
    repoAgentsMd?: (id: string) => Promise<string>;
    save?: (manifest: ProfileManifest) => Promise<ProfileManifest>;
    deleteProfile?: () => Promise<void>;
    confirm?: boolean;
    modelList?: () => Promise<unknown[]>;
    modelProviders?: () => Promise<string[]>;
  } = {},
) {
  const profile = options.profile === undefined ? baseProfile : options.profile;
  const profiles = options.profiles ?? (profile ? [profile] : []);
  const profilesGateway = {
    save: vi.fn(options.save ?? (async (manifest: ProfileManifest) => manifest)),
    delete: vi.fn(options.deleteProfile ?? (async () => undefined)),
    agentsMd: vi.fn(options.agentsMd ?? (async (id: string) => `# perfil repo ${id}`)),
    globalAgentsMd: vi.fn(options.globalAgentsMd ?? (async () => "# perfil global")),
    machineAgentsMd: vi.fn(options.machineAgentsMd ?? (async () => "# máquina")),
    saveAgentsMd: vi.fn(async () => ""),
    saveGlobalAgentsMd: vi.fn(async () => ""),
    saveMachineAgentsMd: vi.fn(async () => undefined),
    repoAgentsMd: vi.fn(options.repoAgentsMd ?? (async (id: string) => `# repo ${id}`)),
    saveRepoAgentsMd: vi.fn(async () => undefined),
  };
  const modelCatalog = {
    list: vi.fn(
      options.modelList ??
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
            inputModalities: ["text"],
            outputModalities: ["text"],
          },
        ]),
    ),
    providers: vi.fn(options.modelProviders ?? (async () => ["ollama"])),
  };
  const root = new CompositionRoot({
    profiles: profilesGateway as never,
    modelCatalog: modelCatalog as never,
    confirm: { confirm: vi.fn(async () => options.confirm ?? true) },
  });
  const onSaved = vi.fn();
  const onDeleted = vi.fn();
  const onLibraryChanged = vi.fn();
  const onClose = vi.fn();
  render(
    <AppProvider root={root}>
      <ProfileEditorDialog
        profile={profile}
        profiles={profiles}
        library={library}
        repos={options.repos ?? repos}
        onSaved={onSaved}
        onDeleted={onDeleted}
        onLibraryChanged={onLibraryChanged}
        onClose={onClose}
      />
    </AppProvider>,
  );
  return { root, profilesGateway, modelCatalog, onSaved, onDeleted, onLibraryChanged, onClose };
}

describe("ProfileEditorDialog — AGENTS.md", () => {
  test("carga, cambia de repo y persiste global, máquina y repo editados", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onSaved } = setup();

    expect(await screen.findByLabelText("Nombre")).toHaveValue("Plantilla");
    await user.click(screen.getByRole("tab", { name: "AGENTS.md" }));

    const machine = (await screen.findByLabelText(
      "AGENTS.md global de la máquina",
    )) as HTMLTextAreaElement;
    await waitFor(() => expect(machine).toHaveValue("# máquina"));
    expect(await screen.findByLabelText("AGENTS.md del repo")).toHaveValue("# repo r1");

    await user.selectOptions(screen.getByLabelText("Proyecto"), "r2");
    await waitFor(() =>
      expect(screen.getByLabelText("AGENTS.md del repo")).toHaveValue("# repo r2"),
    );

    await user.clear(machine);
    await user.type(machine, "# nueva máquina");
    const repoMd = screen.getByLabelText("AGENTS.md del repo");
    await user.clear(repoMd);
    await user.type(repoMd, "# nuevo repo");
    const profileGlobal = screen.getByLabelText("Capa global del perfil");
    await user.clear(profileGlobal);
    await user.type(profileGlobal, "# capa global");
    const profileRepo = screen.getByLabelText("Capa del repo del perfil");
    await user.clear(profileRepo);
    await user.type(profileRepo, "# capa repo");

    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    expect(profilesGateway.saveAgentsMd).toHaveBeenCalledWith("p1", "# capa repo");
    expect(profilesGateway.saveGlobalAgentsMd).toHaveBeenCalledWith("p1", "# capa global");
    expect(profilesGateway.saveMachineAgentsMd).toHaveBeenCalledWith("# nueva máquina");
    expect(profilesGateway.saveRepoAgentsMd).toHaveBeenCalledWith("r2", "# nuevo repo");
    expect(profilesGateway.agentsMd).toHaveBeenCalledWith("p1");
    expect(profilesGateway.globalAgentsMd).toHaveBeenCalledWith("p1");
  });

  test("si los AGENTS.md fallan al cargar sigue permitiendo guardar vacío", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onSaved } = setup({
      agentsMd: async () => {
        throw new Error("sin perfil md");
      },
      globalAgentsMd: async () => {
        throw new Error("sin global");
      },
      machineAgentsMd: async () => {
        throw new Error("sin máquina");
      },
      repoAgentsMd: async () => {
        throw new Error("sin repo");
      },
    });

    await user.click(screen.getByRole("tab", { name: "AGENTS.md" }));
    await waitFor(() =>
      expect(screen.getByLabelText("AGENTS.md global de la máquina")).toBeEnabled(),
    );
    expect(screen.getByLabelText("AGENTS.md global de la máquina")).toHaveValue("");
    expect(screen.getByLabelText("AGENTS.md del repo")).toHaveValue("");
    expect(screen.getByLabelText("Capa global del perfil")).toHaveValue("");
    expect(screen.getByLabelText("Capa del repo del perfil")).toHaveValue("");

    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    expect(profilesGateway.saveMachineAgentsMd).not.toHaveBeenCalled();
    expect(profilesGateway.saveRepoAgentsMd).not.toHaveBeenCalled();
  });

  test("mientras carga marca el botón y muestra el aviso de carga", async () => {
    const agents = deferred<string>();
    const machine = deferred<string>();
    const { onSaved } = setup({
      agentsMd: () => agents.promise,
      globalAgentsMd: () => new Promise<string>(() => {}),
      machineAgentsMd: () => machine.promise,
    });

    expect(screen.getByText("Cargando AGENTS.md…")).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Guardar perfil" })).toBeDisabled();

    agents.resolve("# listo");
    machine.resolve("# máquina");

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Guardar perfil" })).toBeDisabled(),
    );
    expect(onSaved).not.toHaveBeenCalled();
  });
});

describe("ProfileEditorDialog — biblioteca, modelos y borrado", () => {
  test("alterna skills, plugins, MCP directo y filtros por agente y los guarda", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onSaved } = setup();

    await user.click(await screen.findByRole("tab", { name: "Skills" }));
    await user.click(screen.getByRole("checkbox", { name: "Skill 1" }));
    await user.click(screen.getByRole("checkbox", { name: "Skill 1" }));

    await user.click(screen.getByRole("tab", { name: "Plugins" }));
    await user.click(screen.getByRole("checkbox", { name: "Plugin A" }));
    await user.click(screen.getByRole("checkbox", { name: "Plugin A" }));

    await user.click(screen.getByRole("tab", { name: "MCPs" }));
    await user.click(screen.getByRole("checkbox", { name: "mcp-a" }));
    await user.click(screen.getByRole("checkbox", { name: "mcp-a" }));
    expect(screen.getByRole("button", { name: "Code Mode de mcp-a" })).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Code Mode de mcp-a" }));

    await user.click(screen.getByRole("tab", { name: "Agentes" }));
    await user.click(screen.getByRole("checkbox", { name: "Agente 2" }));
    await user.click(screen.getAllByRole("checkbox", { name: "skills s1" })[1] as HTMLElement);
    await user.click(screen.getAllByRole("checkbox", { name: "skills s1" })[1] as HTMLElement);
    await user.click(screen.getAllByRole("checkbox", { name: "mcps mcp-a" })[1] as HTMLElement);
    await user.click(screen.getAllByRole("button", { name: "Toda la base" })[0] as HTMLElement);

    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    expect(profilesGateway.save).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "p1",
        skills: ["s1"],
        plugins: ["plugin-a"],
        directMcps: ["mcp-a"],
        agents: ["a1", "a2"],
        agentFilters: { a2: { mcps: [] } },
      }),
    );
  });

  test("modelos: quita un chip y el catálogo caído muestra avisos tolerantes", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onSaved } = setup({
      modelList: async () => {
        throw new Error("catálogo roto");
      },
      modelProviders: async () => {
        throw new Error("proveedores rotos");
      },
    });

    await user.click(await screen.findByRole("tab", { name: "Modelos" }));
    expect(
      await screen.findByText(
        "No se pudo leer el catálogo de opencode; se conservan los modelos ya asignados.",
      ),
    ).toBeInTheDocument();
    expect(
      await screen.findByText("No se pudo leer la configuración global de opencode."),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Quitar openai/gpt" }));
    expect(screen.queryByRole("button", { name: "Quitar openai/gpt" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    expect(profilesGateway.save).toHaveBeenCalledWith(
      expect.objectContaining({ models: ["anthropic/claude"], model: "anthropic/claude" }),
    );
  });

  test("política de modelos: edita fase, agente y escalada y las guarda", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onSaved } = setup();

    await user.click(await screen.findByRole("tab", { name: "Modelos" }));
    await user.click(await screen.findByRole("combobox", { name: "Modelo para Implementación" }));
    await user.click(await screen.findByRole("option", { name: "gpt (openai)" }));
    await user.click(screen.getByRole("combobox", { name: "Modelo para agente a1" }));
    await user.click(await screen.findByRole("option", { name: "claude (anthropic)" }));
    await user.click(screen.getByRole("combobox", { name: "Modelo de escalada" }));
    await user.click(await screen.findByRole("option", { name: "gpt (openai)" }));

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Guardar perfil" })).toBeEnabled(),
    );
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    expect(profilesGateway.save).toHaveBeenCalledWith(
      expect.objectContaining({
        modelPolicy: {
          steps: { implement: "openai/gpt" },
          agents: { a1: "anthropic/claude" },
          escalation: "openai/gpt",
        },
      }),
    );
  });

  test("política de modelos: limpiar reglas omite modelPolicy al guardar", async () => {
    const user = userEvent.setup();
    const profile: ProfileManifest = {
      ...baseProfile,
      modelPolicy: {
        steps: { implement: "openai/gpt", verify: "anthropic/claude" },
        agents: { a1: "openai/gpt" },
        escalation: "openai/gpt",
      },
    };
    const { profilesGateway, onSaved } = setup({ profile });

    await user.click(await screen.findByRole("tab", { name: "Modelos" }));
    for (const name of [
      "Modelo para Implementación",
      "Modelo para Verificación",
      "Modelo para agente a1",
    ]) {
      await user.click(await screen.findByRole("combobox", { name }));
      await user.click(await screen.findByRole("option", { name: "Sin regla" }));
    }
    await user.click(screen.getByRole("combobox", { name: "Modelo de escalada" }));
    await user.click(await screen.findByRole("option", { name: "Sin escalada" }));

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Guardar perfil" })).toBeEnabled(),
    );
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    const saved = vi.mocked(profilesGateway.save).mock.calls[0]?.[0];
    expect(saved).not.toHaveProperty("modelPolicy");
  });

  test("política de modelos: descarta agentes ausentes y fases inválidas al guardar", async () => {
    const user = userEvent.setup();
    const profile: ProfileManifest = {
      ...baseProfile,
      modelPolicy: {
        agents: { fantasma: "openai/gpt" },
        steps: { antiguo: "openai/gpt" },
      },
    };
    const { profilesGateway, onSaved } = setup({ profile });

    await user.click(await screen.findByRole("tab", { name: "Modelos" }));
    await screen.findByRole("combobox", { name: "Modelo para Implementación" });
    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Guardar perfil" })).toBeEnabled(),
    );
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    const saved = vi.mocked(profilesGateway.save).mock.calls[0]?.[0];
    expect(saved).not.toHaveProperty("modelPolicy");
  });

  test("perfil antiguo sin política se guarda sin añadir modelPolicy", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onSaved } = setup();

    await waitFor(() =>
      expect(screen.getByRole("button", { name: "Guardar perfil" })).toBeEnabled(),
    );
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() => expect(onSaved).toHaveBeenCalledTimes(1));
    const saved = vi.mocked(profilesGateway.save).mock.calls[0]?.[0];
    expect(saved).not.toHaveProperty("modelPolicy");
  });

  test("borrar perfil pregunta y propaga el borrado", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onDeleted } = setup();
    await user.click(await screen.findByRole("button", { name: "Borrar perfil" }));
    await waitFor(() => expect(profilesGateway.delete).toHaveBeenCalledWith("p1"));
    expect(onDeleted).toHaveBeenCalledWith("p1");
  });

  test("cancelar el borrado no llama al puerto", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onDeleted } = setup({ confirm: false });
    await user.click(await screen.findByRole("button", { name: "Borrar perfil" }));
    await waitFor(() => expect(profilesGateway.delete).not.toHaveBeenCalled());
    expect(onDeleted).not.toHaveBeenCalled();
  });

  test("error al borrar queda visible y no invoca onDeleted", async () => {
    const user = userEvent.setup();
    const { profilesGateway, onDeleted } = setup({
      deleteProfile: async () => {
        throw new Error("perfil protegido");
      },
    });
    await user.click(await screen.findByRole("button", { name: "Borrar perfil" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("perfil protegido");
    expect(profilesGateway.delete).toHaveBeenCalledWith("p1");
    expect(onDeleted).not.toHaveBeenCalled();
  });

  test("error al guardar queda visible y no invoca onSaved", async () => {
    const user = userEvent.setup();
    const { onSaved } = setup({
      save: async () => {
        throw new Error("disco lleno");
      },
    });
    await user.click(await screen.findByRole("button", { name: "Guardar perfil" }));
    expect(await screen.findByRole("alert")).toHaveTextContent("disco lleno");
    expect(onSaved).not.toHaveBeenCalled();
  });

  test("perfil nuevo resuelve colisión de id y guarda con el id derivado", async () => {
    const user = userEvent.setup();
    const existing: ProfileManifest = { ...baseProfile, id: "perfil", name: "Perfil" };
    const { profilesGateway, onSaved } = setup({
      profile: null,
      profiles: [existing],
    });

    await user.type(screen.getByLabelText("Nombre"), "Perfil");
    await user.click(screen.getByRole("button", { name: "Guardar perfil" }));
    await waitFor(() =>
      expect(onSaved).toHaveBeenCalledWith(expect.objectContaining({ id: "perfil-2" })),
    );
    expect(profilesGateway.save).toHaveBeenCalledWith(
      expect.objectContaining({ id: "perfil-2", name: "Perfil" }),
    );
  });
});
