import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { PluginCatalogSection } from "../settings/PluginCatalogSection";
import type {
  PluginCatalogEntry,
  PluginCatalogSource,
  PluginInstallResult,
} from "../../../domain/catalog/pluginCatalog";

const defaults: PluginCatalogSource[] = [
  { id: "default", name: "Catálogo integrado", url: null, addedAt: 1 },
];

function entry(overrides: Partial<PluginCatalogEntry> = {}): PluginCatalogEntry {
  return {
    id: "notify",
    name: "Notify",
    description: "Avisos del sistema",
    packageSpec: "opencode-notify",
    homepage: "https://www.npmjs.com/package/opencode-notify",
    categories: ["notificaciones"],
    sourceId: "default",
    installed: false,
    ...overrides,
  };
}

function setup(
  options: {
    sources?: PluginCatalogSource[];
    scanned?: PluginCatalogEntry[];
    installs?: PluginInstallResult[];
    notice?: string | null;
    confirm?: boolean;
    onRestartWorkspace?: () => Promise<void>;
  } = {},
) {
  const sources = options.sources ?? defaults;
  const scanned = options.scanned ?? [entry()];
  const installs = options.installs ?? [{ id: "notify", status: "installed" }];
  const pluginCatalog = {
    sources: vi.fn(async () => sources),
    save: vi.fn(async (items: PluginCatalogSource[]) => items),
    restoreDefaults: vi.fn(async () => sources),
    scan: vi.fn(async () => scanned),
    install: vi.fn(async () => ({ results: installs, notice: options.notice ?? null })),
  };
  const confirm = { confirm: vi.fn(async () => options.confirm ?? true) };
  const root = new CompositionRoot({
    pluginCatalog: pluginCatalog as never,
    confirm,
    preview: { openExternal: vi.fn(async () => undefined) } as never,
  });
  const onLibraryChanged = vi.fn(async () => undefined);
  const onRestartWorkspace = options.onRestartWorkspace ?? vi.fn(async () => undefined);
  render(
    <AppProvider root={root}>
      <PluginCatalogSection
        onLibraryChanged={onLibraryChanged}
        onRestartWorkspace={onRestartWorkspace}
      />
    </AppProvider>,
  );
  return { pluginCatalog, confirm, onLibraryChanged, onRestartWorkspace };
}

describe("PluginCatalogSection", () => {
  test("lista fuentes, escanea, instala y ofrece reiniciar el workspace", async () => {
    const user = userEvent.setup();
    const { pluginCatalog, onLibraryChanged, onRestartWorkspace } = setup();

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));

    await screen.findByRole("checkbox", { name: "Notify" });
    expect(screen.getByText("Avisos del sistema")).toBeInTheDocument();
    expect(screen.getByText("opencode-notify")).toBeInTheDocument();
    expect(screen.getByText(/código de terceros/)).toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Notify" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    await waitFor(() => expect(pluginCatalog.install).toHaveBeenCalled());
    expect(pluginCatalog.install).toHaveBeenCalledWith([entry()], "skip");
    expect(onLibraryChanged).toHaveBeenCalled();
    expect(screen.getByRole("status")).toHaveTextContent("notify: instalado");

    await user.click(screen.getByRole("button", { name: "Reiniciar workspace" }));
    await waitFor(() => expect(onRestartWorkspace).toHaveBeenCalled());
  });

  test("añade una fuente por URL", async () => {
    const user = userEvent.setup();
    const added: PluginCatalogSource = {
      id: "example-com-plugins-json",
      name: "Mía",
      url: "https://example.com/plugins.json",
      addedAt: 2,
    };
    const { pluginCatalog } = setup();
    pluginCatalog.save.mockResolvedValue([...defaults, added]);

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Añadir fuente…" }));
    await user.type(
      screen.getByLabelText("URL de la fuente de plugins"),
      "https://example.com/plugins.json",
    );
    await user.type(screen.getByLabelText("Nombre de la fuente"), "Mía");
    await user.click(screen.getByRole("button", { name: "Añadir fuente" }));

    await screen.findByRole("button", { name: /Mía/ });
    expect(pluginCatalog.save).toHaveBeenCalledWith([
      ...defaults,
      expect.objectContaining({
        id: "example-com-plugins-json",
        url: "https://example.com/plugins.json",
        name: "Mía",
      }),
    ]);
    expect(screen.getByText(/Fuente «Mía» añadida/)).toBeInTheDocument();
  });

  test("con un plugin ya instalado pregunta y puede sobrescribir", async () => {
    const user = userEvent.setup();
    const { confirm, pluginCatalog } = setup({
      scanned: [entry({ installed: true })],
      installs: [{ id: "notify", status: "overwritten" }],
      confirm: true,
    });

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "Notify" });
    await user.click(screen.getByRole("checkbox", { name: "Notify" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    await waitFor(() => expect(confirm.confirm).toHaveBeenCalled());
    expect(confirm.confirm).toHaveBeenCalledWith(
      expect.stringContaining("ya están"),
      expect.objectContaining({ confirmLabel: "Sobrescribir" }),
    );
    expect(pluginCatalog.install).toHaveBeenCalledWith([entry({ installed: true })], "overwrite");
  });

  test("muestra el aviso de copia del JSONC", async () => {
    const user = userEvent.setup();
    const { pluginCatalog } = setup({
      notice: "Copia de seguridad en /tmp/opencode.jsonc.bak.",
    });

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "Notify" });
    await user.click(screen.getByRole("checkbox", { name: "Notify" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    expect(await screen.findByText(/Copia de seguridad en/)).toBeInTheDocument();
    expect(pluginCatalog.install).toHaveBeenCalled();
  });
});
