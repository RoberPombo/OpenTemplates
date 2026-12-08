import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { McpCatalogSection } from "../settings/McpCatalogSection";
import type {
  McpCatalogEntry,
  McpCatalogSource,
  McpInstallResult,
} from "../../../domain/catalog/mcpCatalog";

const defaults: McpCatalogSource[] = [
  { id: "default", name: "Catálogo integrado", url: null, addedAt: 1 },
];

function entry(overrides: Partial<McpCatalogEntry> = {}): McpCatalogEntry {
  return {
    id: "deepwiki",
    name: "DeepWiki",
    description: "Pregunta sobre repositorios",
    homepage: "https://deepwiki.com",
    categories: ["documentación"],
    auth: { type: "none" },
    config: { type: "remote", url: "https://mcp.deepwiki.com/mcp" },
    sourceId: "default",
    installed: false,
    ...overrides,
  };
}

function setup(
  options: {
    sources?: McpCatalogSource[];
    scanned?: McpCatalogEntry[];
    installs?: McpInstallResult[];
    notice?: string | null;
    confirm?: boolean;
    onRestartWorkspace?: () => Promise<void>;
  } = {},
) {
  const sources = options.sources ?? defaults;
  const scanned = options.scanned ?? [entry()];
  const installs = options.installs ?? [{ id: "deepwiki", status: "installed" }];
  const mcpCatalog = {
    sources: vi.fn(async () => sources),
    save: vi.fn(async (items: McpCatalogSource[]) => items),
    restoreDefaults: vi.fn(async () => sources),
    scan: vi.fn(async () => scanned),
    install: vi.fn(async () => ({ results: installs, notice: options.notice ?? null })),
  };
  const confirm = { confirm: vi.fn(async () => options.confirm ?? true) };
  const root = new CompositionRoot({
    mcpCatalog: mcpCatalog as never,
    confirm,
    preview: { openExternal: vi.fn(async () => undefined) } as never,
  });
  const onLibraryChanged = vi.fn(async () => undefined);
  const onRestartWorkspace = options.onRestartWorkspace ?? vi.fn(async () => undefined);
  render(
    <AppProvider root={root}>
      <McpCatalogSection
        onLibraryChanged={onLibraryChanged}
        onRestartWorkspace={onRestartWorkspace}
      />
    </AppProvider>,
  );
  return { mcpCatalog, confirm, onLibraryChanged, onRestartWorkspace };
}

describe("McpCatalogSection", () => {
  test("lista fuentes, escanea, instala y ofrece reiniciar el workspace", async () => {
    const user = userEvent.setup();
    const { mcpCatalog, onLibraryChanged, onRestartWorkspace } = setup();

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));

    await screen.findByRole("checkbox", { name: "DeepWiki" });
    expect(screen.getByText("Pregunta sobre repositorios")).toBeInTheDocument();
    expect(screen.getByText("https://mcp.deepwiki.com/mcp")).toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "DeepWiki" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    await waitFor(() => expect(mcpCatalog.install).toHaveBeenCalled());
    expect(mcpCatalog.install).toHaveBeenCalledWith([entry()], "skip", {});
    expect(onLibraryChanged).toHaveBeenCalled();
    expect(screen.getByRole("status")).toHaveTextContent("deepwiki: instalado");

    await user.click(screen.getByRole("button", { name: "Reiniciar workspace" }));
    await waitFor(() => expect(onRestartWorkspace).toHaveBeenCalled());
  });

  test("pide el token obligatorio y lo pasa al instalar", async () => {
    const user = userEvent.setup();
    const context7 = entry({
      id: "context7",
      name: "Context7",
      description: "",
      homepage: null,
      categories: [],
      auth: { type: "token", header: "Authorization", optional: false },
      config: { type: "remote", url: "https://mcp.context7.com/mcp" },
    });
    const { mcpCatalog } = setup({
      scanned: [context7],
      installs: [{ id: "context7", status: "installed" }],
    });

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "Context7" });
    await user.click(screen.getByRole("checkbox", { name: "Context7" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    expect(await screen.findByText(/Falta el token de «Context7»/)).toBeInTheDocument();
    expect(mcpCatalog.install).not.toHaveBeenCalled();

    await user.type(screen.getByLabelText("Token de Context7"), "abc123");
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));
    await waitFor(() => expect(mcpCatalog.install).toHaveBeenCalled());
    expect(mcpCatalog.install).toHaveBeenCalledWith([context7], "skip", { context7: "abc123" });
  });

  test("añade una fuente por URL", async () => {
    const user = userEvent.setup();
    const added: McpCatalogSource = {
      id: "example-com-catalog-json",
      name: "Mía",
      url: "https://example.com/catalog.json",
      addedAt: 2,
    };
    const { mcpCatalog } = setup();
    mcpCatalog.save.mockResolvedValue([...defaults, added]);

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Añadir fuente…" }));
    await user.type(
      screen.getByLabelText("URL de la fuente de MCPs"),
      "https://example.com/catalog.json",
    );
    await user.type(screen.getByLabelText("Nombre de la fuente"), "Mía");
    await user.click(screen.getByRole("button", { name: "Añadir fuente" }));

    await screen.findByRole("button", { name: /Mía/ });
    expect(mcpCatalog.save).toHaveBeenCalledWith([
      ...defaults,
      expect.objectContaining({
        id: "example-com-catalog-json",
        url: "https://example.com/catalog.json",
        name: "Mía",
      }),
    ]);
    expect(screen.getByText(/Fuente «Mía» añadida/)).toBeInTheDocument();
  });

  test("con un MCP ya instalado pregunta y puede sobrescribir", async () => {
    const user = userEvent.setup();
    const { confirm, mcpCatalog } = setup({
      scanned: [entry({ installed: true })],
      installs: [{ id: "deepwiki", status: "overwritten" }],
      confirm: true,
    });

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "DeepWiki" });
    await user.click(screen.getByRole("checkbox", { name: "DeepWiki" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    await waitFor(() => expect(confirm.confirm).toHaveBeenCalled());
    expect(confirm.confirm).toHaveBeenCalledWith(
      expect.stringContaining("ya están"),
      expect.objectContaining({ confirmLabel: "Sobrescribir" }),
    );
    expect(mcpCatalog.install).toHaveBeenCalledWith([entry({ installed: true })], "overwrite", {});
  });

  test("muestra el aviso de copia del JSONC", async () => {
    const user = userEvent.setup();
    const { mcpCatalog } = setup({
      notice: "Copia de seguridad en /tmp/opencode.jsonc.bak.",
    });

    await screen.findByRole("button", { name: /Catálogo integrado/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "DeepWiki" });
    await user.click(screen.getByRole("checkbox", { name: "DeepWiki" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionados \(1\)/ }));

    expect(await screen.findByText(/Copia de seguridad en/)).toBeInTheDocument();
    expect(mcpCatalog.install).toHaveBeenCalled();
  });
});
