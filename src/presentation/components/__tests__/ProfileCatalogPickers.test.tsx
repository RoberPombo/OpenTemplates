import { useState } from "react";
import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import {
  McpCatalogPicker,
  PluginCatalogPicker,
  SkillCatalogPicker,
} from "../settings/ProfileCatalogPickers";
import type {
  CatalogInstallResult,
  CatalogSkill,
  SkillCatalogSource,
} from "../../../domain/catalog/skillCatalog";
import type {
  McpCatalogEntry,
  McpCatalogInstallOutcome,
  McpCatalogSource,
} from "../../../domain/catalog/mcpCatalog";
import type {
  PluginCatalogEntry,
  PluginCatalogSource,
} from "../../../domain/catalog/pluginCatalog";

const skillSources: SkillCatalogSource[] = [
  { id: "openai", name: "OpenAI Skills", repo: "openai/skills", subpath: null, addedAt: 1 },
  { id: "local", name: "Local", repo: "yo/skills", subpath: null, addedAt: 2 },
];

function skill(overrides: Partial<CatalogSkill> = {}): CatalogSkill {
  return {
    id: "alpha",
    name: "Alpha",
    description: "Primera skill",
    subpath: "skills/alpha",
    sourceId: "openai",
    repo: "openai/skills",
    installed: false,
    ...overrides,
  };
}

function SkillHarness({
  onChange,
  onInstalled,
}: {
  onChange?: (ids: string[]) => void;
  onInstalled?: () => void | Promise<void>;
}) {
  const [selected, setSelected] = useState<string[]>([]);
  return (
    <SkillCatalogPicker
      selected={selected}
      onChange={(ids) => {
        setSelected(ids);
        onChange?.(ids);
      }}
      onInstalled={onInstalled ?? (() => undefined)}
    />
  );
}

function setupSkill(
  options: {
    scan?: (source: SkillCatalogSource) => Promise<CatalogSkill[]>;
    install?: () => Promise<CatalogInstallResult[]>;
  } = {},
) {
  const skillCatalog = {
    sources: vi.fn(async () => skillSources),
    scan: vi.fn(
      options.scan ??
        (async () => [
          skill(),
          skill({
            id: "beta",
            name: "Beta",
            description: "Segunda skill",
            subpath: "skills/beta",
            installed: true,
          }),
        ]),
    ),
    install: vi.fn(
      options.install ??
        (async (): Promise<CatalogInstallResult[]> => [{ id: "alpha", status: "installed" }]),
    ),
  };
  const root = new CompositionRoot({ skillCatalog: skillCatalog as never });
  const onChange = vi.fn();
  const onInstalled = vi.fn();
  render(
    <AppProvider root={root}>
      <SkillHarness onChange={onChange} onInstalled={onInstalled} />
    </AppProvider>,
  );
  return { skillCatalog, onChange, onInstalled };
}

describe("SkillCatalogPicker", () => {
  test("lista fuentes, escanea, filtra, selecciona e instala una skill", async () => {
    const user = userEvent.setup();
    const { skillCatalog, onChange, onInstalled } = setupSkill();

    expect(screen.getByText("Catálogo de skills")).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByRole("option", { name: "OpenAI Skills" })).toBeInTheDocument(),
    );
    expect(screen.getByLabelText("Fuente del catálogo de skills")).toHaveValue("openai");
    expect(screen.getByText(/Elige una fuente y pulsa Escanear/)).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Escanear" }));
    expect(await screen.findByRole("checkbox", { name: "Alpha" })).toBeInTheDocument();
    expect(screen.getByText("Primera skill")).toBeInTheDocument();
    expect(screen.getByText("instalada")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Instalar" })).toBeInTheDocument();

    await user.type(screen.getByLabelText("Buscar skills en el catálogo"), "beta");
    expect(screen.queryByRole("checkbox", { name: "Alpha" })).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Beta" })).toBeInTheDocument();
    await user.clear(screen.getByLabelText("Buscar skills en el catálogo"));

    await user.click(screen.getByRole("checkbox", { name: "Alpha" }));
    expect(onChange).toHaveBeenLastCalledWith(["alpha"]);
    await user.click(screen.getByRole("checkbox", { name: "Alpha" }));
    expect(onChange).toHaveBeenLastCalledWith([]);

    await user.click(screen.getByRole("button", { name: "Instalar" }));
    await waitFor(() => expect(skillCatalog.install).toHaveBeenCalled());
    expect(skillCatalog.install).toHaveBeenCalledWith(skillSources[0], ["skills/alpha"], "skip");
    expect(onChange).toHaveBeenLastCalledWith(["alpha"]);
    expect(onInstalled).toHaveBeenCalledTimes(1);
    expect(await screen.findByText("«Alpha» instalada y añadida al perfil.")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Instalar" })).not.toBeInTheDocument();
  });

  test("muestra errores de escaneo e instalación y permite reintentar", async () => {
    const user = userEvent.setup();
    const scan = vi
      .fn<() => Promise<CatalogSkill[]>>()
      .mockRejectedValueOnce(new Error("red caída"))
      .mockResolvedValue([skill()]);
    const install = vi
      .fn<() => Promise<CatalogInstallResult[]>>()
      .mockRejectedValueOnce(new Error("permiso denegado"));
    const { skillCatalog } = setupSkill({ scan, install });

    await waitFor(() =>
      expect(screen.getByLabelText("Fuente del catálogo de skills")).toHaveValue("openai"),
    );
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    expect(await screen.findByText("red caída")).toBeInTheDocument();
    expect(screen.queryByRole("checkbox", { name: "Alpha" })).not.toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "Alpha" });
    await user.click(screen.getByRole("button", { name: "Instalar" }));
    expect(await screen.findByText("permiso denegado")).toBeInTheDocument();

    skillCatalog.install.mockResolvedValueOnce([
      { id: "alpha", status: "error", message: "destino ocupado" },
    ]);
    await user.click(screen.getByRole("button", { name: "Instalar" }));
    expect(await screen.findByText("destino ocupado")).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Alpha" })).not.toBeChecked();
  });

  test("cambiar de fuente limpia los resultados y el error de escaneo", async () => {
    const user = userEvent.setup();
    const { skillCatalog } = setupSkill();
    await waitFor(() =>
      expect(screen.getByLabelText("Fuente del catálogo de skills")).toHaveValue("openai"),
    );
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "Alpha" });

    await user.selectOptions(screen.getByLabelText("Fuente del catálogo de skills"), "local");
    expect(screen.queryByRole("checkbox", { name: "Alpha" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await waitFor(() => expect(skillCatalog.scan).toHaveBeenLastCalledWith(skillSources[1]));
  });

  test("sin fuentes deshabilita el escaneo y lo indica", async () => {
    const skillCatalog = {
      sources: vi.fn(async () => []),
      scan: vi.fn(async () => []),
      install: vi.fn(async () => []),
    };
    const root = new CompositionRoot({ skillCatalog: skillCatalog as never });
    render(
      <AppProvider root={root}>
        <SkillCatalogPicker selected={[]} onChange={vi.fn()} onInstalled={vi.fn()} />
      </AppProvider>,
    );
    expect(await screen.findByRole("option", { name: "Sin fuentes" })).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Escanear" })).toBeDisabled();
    await waitFor(() => expect(skillCatalog.sources).toHaveBeenCalled());
  });

  test("error al cargar fuentes queda visible", async () => {
    const skillCatalog = {
      sources: vi.fn(async () => {
        throw new Error("sin catálogo");
      }),
      scan: vi.fn(async () => []),
      install: vi.fn(async () => []),
    };
    const root = new CompositionRoot({ skillCatalog: skillCatalog as never });
    render(
      <AppProvider root={root}>
        <SkillCatalogPicker selected={[]} onChange={vi.fn()} onInstalled={vi.fn()} />
      </AppProvider>,
    );
    expect(await screen.findByText("sin catálogo")).toBeInTheDocument();
  });
});

const mcpSources: McpCatalogSource[] = [
  { id: "default", name: "Catálogo integrado", url: null, addedAt: 1 },
];

function mcpEntry(overrides: Partial<McpCatalogEntry> = {}): McpCatalogEntry {
  return {
    id: "deepwiki",
    name: "DeepWiki",
    description: "",
    homepage: null,
    categories: [],
    auth: { type: "none" },
    config: { type: "remote", url: "https://mcp.deepwiki.com/mcp" },
    sourceId: "default",
    installed: false,
    ...overrides,
  };
}

const mcpEntries: McpCatalogEntry[] = [
  mcpEntry(),
  mcpEntry({
    id: "context7",
    name: "Context7",
    description: "Documentación",
    auth: { type: "token", header: "Authorization", optional: false },
    config: { type: "remote", url: "https://context7.test/mcp" },
  }),
  mcpEntry({
    id: "optional",
    name: "Optional",
    description: "",
    auth: { type: "token", header: "Authorization", optional: true },
    config: { type: "local", command: ["npx", "server"] },
  }),
  mcpEntry({
    id: "installed",
    name: "Instalado",
    description: "Ya disponible",
    installed: true,
  }),
];

function McpHarness({
  onChange,
  onInstalled,
}: {
  onChange?: (ids: string[]) => void;
  onInstalled?: () => void | Promise<void>;
}) {
  const [selected, setSelected] = useState<string[]>([]);
  return (
    <McpCatalogPicker
      selected={selected}
      onChange={(ids) => {
        setSelected(ids);
        onChange?.(ids);
      }}
      onInstalled={onInstalled ?? (() => undefined)}
    />
  );
}

function setupMcp(
  options: {
    scan?: () => Promise<McpCatalogEntry[]>;
    install?: (
      entries: McpCatalogEntry[],
      policy: string,
      tokens: Record<string, string>,
    ) => Promise<McpCatalogInstallOutcome>;
  } = {},
) {
  const mcpCatalog = {
    sources: vi.fn(async () => mcpSources),
    scan: vi.fn(options.scan ?? (async () => mcpEntries)),
    install: vi.fn(
      options.install ??
        (async () => ({
          results: [{ id: "deepwiki", status: "installed" }],
          notice: null,
        })),
    ),
  };
  const root = new CompositionRoot({ mcpCatalog: mcpCatalog as never });
  const onChange = vi.fn();
  const onInstalled = vi.fn();
  render(
    <AppProvider root={root}>
      <McpHarness onChange={onChange} onInstalled={onInstalled} />
    </AppProvider>,
  );
  return { mcpCatalog, onChange, onInstalled };
}

describe("McpCatalogPicker", () => {
  test("escanea, muestra resumen, bloquea tokens obligatorios e instala entradas sin token", async () => {
    const user = userEvent.setup();
    const { mcpCatalog, onChange, onInstalled } = setupMcp();

    expect(screen.getByText("Catálogo de MCPs")).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByLabelText("Fuente del catálogo de MCPs")).toHaveValue("default"),
    );
    await user.click(screen.getByRole("button", { name: "Escanear" }));

    expect(await screen.findByRole("checkbox", { name: "DeepWiki" })).toBeInTheDocument();
    expect(screen.getByText("https://mcp.deepwiki.com/mcp")).toBeInTheDocument();
    expect(screen.getByText("Documentación")).toBeInTheDocument();
    expect(screen.getByText("npx server")).toBeInTheDocument();
    expect(screen.getByText("instalado")).toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Context7" })).toBeDisabled();
    expect(screen.getByText(/Requiere token: instálalo desde Biblioteca/)).toBeInTheDocument();

    await user.type(screen.getByLabelText("Buscar MCPs en el catálogo"), "context");
    expect(screen.queryByRole("checkbox", { name: "DeepWiki" })).not.toBeInTheDocument();
    expect(screen.getByRole("checkbox", { name: "Context7" })).toBeInTheDocument();
    await user.clear(screen.getByLabelText("Buscar MCPs en el catálogo"));

    const installButtons = screen.getAllByRole("button", { name: "Instalar" });
    expect(installButtons).toHaveLength(2);
    await user.click(installButtons[0] as HTMLElement);
    await waitFor(() => expect(mcpCatalog.install).toHaveBeenCalled());
    expect(mcpCatalog.install).toHaveBeenCalledWith([mcpEntries[0]], "skip", {});
    expect(onChange).toHaveBeenLastCalledWith(["deepwiki"]);
    expect(onInstalled).toHaveBeenCalledTimes(1);
    expect(
      await screen.findByText("«DeepWiki» instalado y añadido al perfil."),
    ).toBeInTheDocument();

    await user.click(screen.getByRole("checkbox", { name: "DeepWiki" }));
    expect(onChange).toHaveBeenLastCalledWith([]);
    await user.click(screen.getByRole("checkbox", { name: "Optional" }));
    expect(onChange).toHaveBeenLastCalledWith(["optional"]);
  });

  test("muestra errores de instrumentación y escaneo", async () => {
    const user = userEvent.setup();
    const scan = vi
      .fn<() => Promise<McpCatalogEntry[]>>()
      .mockRejectedValueOnce(new Error("catálogo caído"))
      .mockResolvedValue([mcpEntry()]);
    const install = vi
      .fn<() => Promise<McpCatalogInstallOutcome>>()
      .mockRejectedValueOnce(new Error("config bloqueada"))
      .mockResolvedValueOnce({
        results: [{ id: "deepwiki", status: "error", message: "servidor duplicado" }],
        notice: null,
      });
    const { mcpCatalog } = setupMcp({ scan, install });
    await waitFor(() =>
      expect(screen.getByLabelText("Fuente del catálogo de MCPs")).toHaveValue("default"),
    );

    await user.click(screen.getByRole("button", { name: "Escanear" }));
    expect(await screen.findByText("catálogo caído")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "DeepWiki" });
    await user.click(screen.getByRole("button", { name: "Instalar" }));
    expect(await screen.findByText("config bloqueada")).toBeInTheDocument();

    mcpCatalog.install.mockResolvedValueOnce({
      results: [{ id: "deepwiki", status: "error", message: "servidor duplicado" }],
      notice: null,
    });
    await user.click(screen.getByRole("button", { name: "Instalar" }));
    expect(await screen.findByText("servidor duplicado")).toBeInTheDocument();
  });
});

const pluginSources: PluginCatalogSource[] = [
  { id: "default", name: "Catálogo integrado", url: null, addedAt: 1 },
];

function pluginEntry(overrides: Partial<PluginCatalogEntry> = {}): PluginCatalogEntry {
  return {
    id: "notify",
    name: "Notify",
    description: "Avisos del sistema",
    packageSpec: "opencode-notify",
    homepage: null,
    categories: [],
    sourceId: "default",
    installed: false,
    ...overrides,
  };
}

function PluginHarness({ onChange }: { onChange?: (specs: string[]) => void }) {
  const [selected, setSelected] = useState<string[]>([]);
  return (
    <PluginCatalogPicker
      selected={selected}
      onChange={(specs) => {
        setSelected(specs);
        onChange?.(specs);
      }}
    />
  );
}

describe("PluginCatalogPicker", () => {
  test("escanea, filtra por package spec y alterna la selección", async () => {
    const user = userEvent.setup();
    const entries = [
      pluginEntry(),
      pluginEntry({
        id: "lint",
        name: "Lint",
        description: "",
        packageSpec: "@acme/lint@1.0.0",
        installed: true,
      }),
    ];
    const pluginCatalog = {
      sources: vi.fn(async () => pluginSources),
      scan: vi.fn(async () => entries),
    };
    const root = new CompositionRoot({ pluginCatalog: pluginCatalog as never });
    const onChange = vi.fn();
    render(
      <AppProvider root={root}>
        <PluginHarness onChange={onChange} />
      </AppProvider>,
    );

    expect(screen.getByText("Catálogo de plugins")).toBeInTheDocument();
    await waitFor(() =>
      expect(screen.getByLabelText("Fuente del catálogo de plugins")).toHaveValue("default"),
    );
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    expect(await screen.findByRole("checkbox", { name: "Notify" })).toBeInTheDocument();
    expect(screen.getByText("global")).toBeInTheDocument();
    expect(screen.getAllByText("@acme/lint@1.0.0").length).toBeGreaterThan(0);

    await user.type(screen.getByLabelText("Buscar plugins en el catálogo"), "acme");
    expect(screen.queryByRole("checkbox", { name: "Notify" })).not.toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Lint" }));
    expect(onChange).toHaveBeenLastCalledWith(["@acme/lint@1.0.0"]);
    await user.click(screen.getByRole("checkbox", { name: "Lint" }));
    expect(onChange).toHaveBeenLastCalledWith([]);
  });

  test("muestra errores de escaneo y fuentes vacías", async () => {
    const user = userEvent.setup();
    const pluginCatalog = {
      sources: vi.fn(async () => pluginSources),
      scan: vi
        .fn<() => Promise<PluginCatalogEntry[]>>()
        .mockRejectedValueOnce(new Error("índice inaccesible"))
        .mockResolvedValue([pluginEntry()]),
    };
    const root = new CompositionRoot({ pluginCatalog: pluginCatalog as never });
    render(
      <AppProvider root={root}>
        <PluginCatalogPicker selected={[]} onChange={vi.fn()} />
      </AppProvider>,
    );
    await waitFor(() =>
      expect(screen.getByLabelText("Fuente del catálogo de plugins")).toHaveValue("default"),
    );
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    expect(await screen.findByText("índice inaccesible")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    expect(await screen.findByRole("checkbox", { name: "Notify" })).toBeInTheDocument();
  });
});
