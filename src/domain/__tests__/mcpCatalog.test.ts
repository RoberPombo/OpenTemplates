import { describe, expect, test } from "vitest";
import {
  applyMcpCatalogToken,
  buildMcpCatalogSource,
  installedMcpCatalogIds,
  mcpCatalogAuthLabel,
  mcpCatalogEntryEndpoint,
  mcpCatalogInstallLabel,
  missingMcpCatalogToken,
  normalizeMcpCatalogSourceUrl,
  normalizeMcpServerName,
  parseMcpCatalogFile,
  searchMcpCatalogEntries,
  uniqueMcpCatalogSourceId,
  validateMcpCatalogConfig,
  type McpCatalogEntry,
  type McpCatalogSource,
} from "../catalog/mcpCatalog";

function source(overrides: Partial<McpCatalogSource> = {}): McpCatalogSource {
  return {
    id: "default",
    name: "Catálogo integrado",
    url: null,
    addedAt: 1,
    ...overrides,
  };
}

function entry(overrides: Partial<McpCatalogEntry> = {}): McpCatalogEntry {
  return {
    id: "deepwiki",
    name: "DeepWiki",
    description: "Pregunta sobre repos",
    homepage: "https://deepwiki.com",
    categories: ["documentación"],
    auth: { type: "none" },
    config: { type: "remote", url: "https://mcp.deepwiki.com/mcp" },
    sourceId: "default",
    installed: false,
    ...overrides,
  };
}

describe("catálogo de MCPs — nombres y config", () => {
  test("acepta nombres de servidor seguros y rechaza espacios o «..»", () => {
    expect(normalizeMcpServerName(" context7 ")).toBe("context7");
    expect(normalizeMcpServerName("mi_mcp-2")).toBe("mi_mcp-2");
    expect(normalizeMcpServerName("con espacio")).toBeNull();
    expect(normalizeMcpServerName("a..b")).toBeNull();
    expect(normalizeMcpServerName("x".repeat(65))).toBeNull();
  });

  test("valida remoto con http(s) y local con comando no vacío", () => {
    expect(validateMcpCatalogConfig({ type: "remote", url: "https://x.dev/mcp" })).toEqual({
      ok: true,
    });
    expect(validateMcpCatalogConfig({ type: "remote", url: "file:///tmp/x" }).ok).toBe(false);
    expect(validateMcpCatalogConfig({ type: "remote" }).ok).toBe(false);
    expect(validateMcpCatalogConfig({ type: "local", command: ["npx", "-y", "pkg"] })).toEqual({
      ok: true,
    });
    expect(validateMcpCatalogConfig({ type: "local", command: [] }).ok).toBe(false);
    expect(validateMcpCatalogConfig({ type: "otro" }).ok).toBe(false);
  });

  test("normaliza URLs de fuente y rechaza esquemas que no sean http(s)", () => {
    expect(normalizeMcpCatalogSourceUrl(" https://example.com/c.json ")).toBe(
      "https://example.com/c.json",
    );
    expect(normalizeMcpCatalogSourceUrl("ftp://example.com/c.json")).toBeNull();
    expect(normalizeMcpCatalogSourceUrl("no-es-una-url")).toBeNull();
  });
});

describe("catálogo de MCPs — JSON de fuente", () => {
  test("parsea una fuente válida con auth none y token", () => {
    const parsed = parseMcpCatalogFile({
      version: 1,
      mcps: [
        {
          id: "deepwiki",
          name: "DeepWiki",
          description: "Docs",
          homepage: "https://deepwiki.com",
          categories: ["github"],
          auth: { type: "none" },
          config: { type: "remote", url: "https://mcp.deepwiki.com/mcp" },
        },
        {
          id: "context7",
          name: "Context7",
          auth: {
            type: "token",
            header: "Authorization",
            prefix: "Bearer ",
            optional: true,
            helpUrl: "https://context7.com/dashboard",
          },
          config: { type: "remote", url: "https://mcp.context7.com/mcp" },
        },
      ],
    });
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.entries).toHaveLength(2);
    expect(parsed.entries[1].auth).toEqual({
      type: "token",
      header: "Authorization",
      prefix: "Bearer ",
      optional: true,
      helpUrl: "https://context7.com/dashboard",
    });
  });

  test("rechaza versión distinta, duplicados y configs inválidas", () => {
    expect(parseMcpCatalogFile({ version: 2, mcps: [] }).ok).toBe(false);
    expect(parseMcpCatalogFile({ version: 1 }).ok).toBe(false);
    expect(
      parseMcpCatalogFile({
        version: 1,
        mcps: [
          { id: "a", name: "A", config: { type: "remote", url: "https://a.dev/mcp" } },
          { id: "a", name: "B", config: { type: "remote", url: "https://b.dev/mcp" } },
        ],
      }).ok,
    ).toBe(false);
    expect(
      parseMcpCatalogFile({
        version: 1,
        mcps: [{ id: "a", name: "A", config: { type: "remote", url: "ftp://a.dev/mcp" } }],
      }).ok,
    ).toBe(false);
    expect(
      parseMcpCatalogFile({
        version: 1,
        mcps: [{ id: "con espacio", name: "A", config: { type: "remote", url: "https://a.dev" } }],
      }).ok,
    ).toBe(false);
  });

  test("el JSON de fuente exige coincidencia exacta de version 1", () => {
    expect(parseMcpCatalogFile(null).ok).toBe(false);
    expect(parseMcpCatalogFile({ version: "1", mcps: [] }).ok).toBe(false);
  });
});

describe("catálogo de MCPs — fuentes", () => {
  test("construye la fuente con URL normalizada, host como nombre e id único", () => {
    const built = buildMcpCatalogSource(
      { name: "", url: " https://example.com/catalog.json " },
      [source()],
      42,
    );
    expect(built).toEqual({
      id: "example-com-catalog-json",
      name: "example.com",
      url: "https://example.com/catalog.json",
      addedAt: 42,
    });
    expect(uniqueMcpCatalogSourceId("https://x.dev/a.json", ["x-dev-a-json"])).toBe(
      "x-dev-a-json-2",
    );
  });

  test("rechaza una URL duplicada o inválida", () => {
    const added = source({ id: "otra", url: "https://example.com/catalog.json" });
    expect(() =>
      buildMcpCatalogSource({ name: "X", url: "https://example.com/catalog.json" }, [added]),
    ).toThrow(/ya está/);
    expect(() => buildMcpCatalogSource({ name: "X", url: "file:///tmp/x" }, [])).toThrow(/URL/);
  });
});

describe("catálogo de MCPs — búsqueda y estado", () => {
  test("busca por nombre, descripción, categoría y endpoint", () => {
    const items = [
      entry(),
      entry({
        id: "playwright",
        name: "Playwright",
        description: "Navegador",
        categories: ["navegador"],
        config: { type: "local", command: ["npx", "-y", "@playwright/mcp@latest"] },
      }),
    ];
    expect(searchMcpCatalogEntries(items, "deepwiki")).toHaveLength(1);
    expect(searchMcpCatalogEntries(items, "navegador")).toHaveLength(1);
    expect(searchMcpCatalogEntries(items, "mcp.deepwiki.com")).toHaveLength(1);
    expect(searchMcpCatalogEntries(items, "  ")).toHaveLength(2);
  });

  test("detecta instalados y describe endpoint, auth y resultado", () => {
    const items = [entry({ installed: true }), entry({ id: "otro" })];
    expect(installedMcpCatalogIds(items)).toEqual(new Set(["deepwiki"]));
    expect(mcpCatalogEntryEndpoint(entry())).toBe("https://mcp.deepwiki.com/mcp");
    expect(
      mcpCatalogEntryEndpoint(entry({ config: { type: "local", command: ["npx", "-y", "pkg"] } })),
    ).toBe("npx -y pkg");
    expect(mcpCatalogAuthLabel({ type: "none" })).toBe("sin auth");
    expect(mcpCatalogAuthLabel({ type: "token", header: "Authorization" })).toBe(
      "token · Authorization",
    );
    expect(mcpCatalogInstallLabel({ id: "a", status: "installed" })).toBe("instalado");
    expect(mcpCatalogInstallLabel({ id: "a", status: "overwritten" })).toBe("sobrescrito");
    expect(mcpCatalogInstallLabel({ id: "a", status: "skipped" })).toBe("omitido");
    expect(mcpCatalogInstallLabel({ id: "a", status: "error" })).toBe("error");
  });
});

describe("catálogo de MCPs — token", () => {
  const withToken = entry({
    id: "context7",
    auth: {
      type: "token",
      header: "Authorization",
      prefix: "Bearer ",
      optional: false,
    },
  });

  test("aplica el token al header sin mutar la entrada", () => {
    const config = applyMcpCatalogToken(withToken, " abc ");
    expect(config.headers).toEqual({ Authorization: "Bearer abc" });
    expect(withToken.config.headers).toBeUndefined();
  });

  test("conserva headers existentes y distingue token obligatorio de opcional", () => {
    const withHeaders = entry({
      config: {
        type: "remote",
        url: "https://x.dev/mcp",
        headers: { "X-Otra": "1" },
      },
      auth: { type: "token", header: "Authorization", prefix: "Token " },
    });
    expect(applyMcpCatalogToken(withHeaders, "abc").headers).toEqual({
      "X-Otra": "1",
      Authorization: "Token abc",
    });
    expect(missingMcpCatalogToken(withToken, "")).toBe(true);
    expect(missingMcpCatalogToken(withToken, "abc")).toBe(false);
    expect(
      missingMcpCatalogToken(
        entry({ auth: { type: "token", header: "Authorization", optional: true } }),
        "",
      ),
    ).toBe(false);
  });
});
