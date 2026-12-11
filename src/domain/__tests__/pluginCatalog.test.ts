import { describe, expect, test } from "vitest";
import {
  buildPluginCatalogSource,
  installedPluginCatalogIds,
  normalizePluginCatalogId,
  normalizePluginCatalogSourceUrl,
  normalizePluginPackageSpec,
  parsePluginCatalogFile,
  pluginCatalogInstallLabel,
  searchPluginCatalogEntries,
  uniquePluginCatalogSourceId,
  type PluginCatalogEntry,
  type PluginCatalogSource,
} from "../catalog/pluginCatalog";

function source(overrides: Partial<PluginCatalogSource> = {}): PluginCatalogSource {
  return {
    id: "default",
    name: "Catálogo integrado",
    url: null,
    addedAt: 1,
    ...overrides,
  };
}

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

describe("catálogo de plugins — ids y package specs", () => {
  test("acepta ids seguros y rechaza espacios", () => {
    expect(normalizePluginCatalogId(" helicone-session ")).toBe("helicone-session");
    expect(normalizePluginCatalogId("mi_plugin-2")).toBe("mi_plugin-2");
    expect(normalizePluginCatalogId("con espacio")).toBeNull();
    expect(normalizePluginCatalogId("a/b")).toBeNull();
    expect(normalizePluginCatalogId("x".repeat(81))).toBeNull();
  });

  test("acepta npm, scoped, versión y git; rechaza flags y espacios", () => {
    expect(normalizePluginPackageSpec("opencode-notify")).toBe("opencode-notify");
    expect(normalizePluginPackageSpec("@scope/opencode-plugin@1.2.3")).toBe(
      "@scope/opencode-plugin@1.2.3",
    );
    expect(normalizePluginPackageSpec("github:owner/repo#main")).toBe("github:owner/repo#main");
    expect(normalizePluginPackageSpec("-oops")).toBeNull();
    expect(normalizePluginPackageSpec("con espacio")).toBeNull();
    expect(normalizePluginPackageSpec("x".repeat(301))).toBeNull();
  });

  test("normaliza URLs de fuente y rechaza esquemas que no sean http(s)", () => {
    expect(normalizePluginCatalogSourceUrl(" https://example.com/p.json ")).toBe(
      "https://example.com/p.json",
    );
    expect(normalizePluginCatalogSourceUrl("ftp://example.com/p.json")).toBeNull();
    expect(normalizePluginCatalogSourceUrl("no-es-url")).toBeNull();
  });
});

describe("catálogo de plugins — JSON de fuente", () => {
  test("parsea una fuente válida", () => {
    const parsed = parsePluginCatalogFile({
      version: 1,
      plugins: [
        {
          id: "notify",
          name: "Notify",
          description: "Avisos",
          package: "opencode-notify",
          homepage: "https://www.npmjs.com/package/opencode-notify",
          categories: ["notificaciones"],
        },
        {
          id: "wakatime",
          name: "WakaTime",
          package: "opencode-wakatime",
        },
      ],
    });
    expect(parsed.ok).toBe(true);
    if (!parsed.ok) return;
    expect(parsed.entries).toHaveLength(2);
    expect(parsed.entries[0].packageSpec).toBe("opencode-notify");
    expect(parsed.entries[1].categories).toEqual([]);
  });

  test("rechaza versión distinta, ids o packages duplicados y package inválido", () => {
    expect(parsePluginCatalogFile({ version: 2, plugins: [] }).ok).toBe(false);
    expect(parsePluginCatalogFile({ version: 1 }).ok).toBe(false);
    expect(
      parsePluginCatalogFile({
        version: 1,
        plugins: [
          { id: "a", name: "A", package: "opencode-a" },
          { id: "a", name: "B", package: "opencode-b" },
        ],
      }).ok,
    ).toBe(false);
    expect(
      parsePluginCatalogFile({
        version: 1,
        plugins: [
          { id: "a", name: "A", package: "opencode-a" },
          { id: "b", name: "B", package: "opencode-a" },
        ],
      }).ok,
    ).toBe(false);
    expect(
      parsePluginCatalogFile({
        version: 1,
        plugins: [{ id: "a", name: "A", package: "-oops" }],
      }).ok,
    ).toBe(false);
  });
});

describe("catálogo de plugins — fuentes", () => {
  test("construye la fuente con URL normalizada, host como nombre e id único", () => {
    const built = buildPluginCatalogSource(
      { name: "", url: " https://example.com/plugins.json " },
      [source()],
      42,
    );
    expect(built).toEqual({
      id: "example-com-plugins-json",
      name: "example.com",
      url: "https://example.com/plugins.json",
      addedAt: 42,
    });
    expect(uniquePluginCatalogSourceId("https://x.dev/a.json", ["x-dev-a-json"])).toBe(
      "x-dev-a-json-2",
    );
  });

  test("rechaza una URL duplicada o inválida", () => {
    const added = source({ id: "otra", url: "https://example.com/plugins.json" });
    expect(() =>
      buildPluginCatalogSource({ name: "X", url: "https://example.com/plugins.json" }, [added]),
    ).toThrow(/ya está/);
    expect(() => buildPluginCatalogSource({ name: "X", url: "file:///tmp/x" }, [])).toThrow(/URL/);
  });
});

describe("catálogo de plugins — búsqueda y estado", () => {
  test("busca por nombre, descripción, categoría y package", () => {
    const items = [
      entry(),
      entry({
        id: "wakatime",
        name: "WakaTime",
        description: "Tiempo",
        packageSpec: "opencode-wakatime",
        categories: ["productividad"],
      }),
    ];
    expect(searchPluginCatalogEntries(items, "notify")).toHaveLength(1);
    expect(searchPluginCatalogEntries(items, "productividad")).toHaveLength(1);
    expect(searchPluginCatalogEntries(items, "opencode-wakatime")).toHaveLength(1);
    expect(searchPluginCatalogEntries(items, "  ")).toHaveLength(2);
  });

  test("detecta instalados y etiqueta los resultados", () => {
    const items = [entry({ installed: true }), entry({ id: "otro" })];
    expect(installedPluginCatalogIds(items)).toEqual(new Set(["notify"]));
    expect(pluginCatalogInstallLabel({ id: "a", status: "installed" })).toBe("instalado");
    expect(pluginCatalogInstallLabel({ id: "a", status: "overwritten" })).toBe("sobrescrito");
    expect(pluginCatalogInstallLabel({ id: "a", status: "skipped" })).toBe("omitido");
    expect(pluginCatalogInstallLabel({ id: "a", status: "error" })).toBe("error");
  });
});
