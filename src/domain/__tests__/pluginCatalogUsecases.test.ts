import { describe, expect, test, vi } from "vitest";
import { AddPluginCatalogSource } from "../usecases/AddPluginCatalogSource";
import { RemovePluginCatalogSource } from "../usecases/RemovePluginCatalogSource";
import { RestoreDefaultPluginCatalogSources } from "../usecases/RestoreDefaultPluginCatalogSources";
import { ScanPluginCatalogSource } from "../usecases/ScanPluginCatalogSource";
import { InstallCatalogPlugins } from "../usecases/InstallCatalogPlugins";
import type {
  PluginCatalogEntry,
  PluginCatalogInstallOutcome,
  PluginCatalogSource,
} from "../catalog/pluginCatalog";
import type { PluginCatalogGateway } from "../repositories/PluginCatalogGateway";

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
    description: "",
    packageSpec: "opencode-notify",
    homepage: null,
    categories: [],
    sourceId: "default",
    installed: false,
    ...overrides,
  };
}

function gateway(overrides: Partial<PluginCatalogGateway> = {}) {
  const saved: PluginCatalogSource[][] = [];
  const outcome: PluginCatalogInstallOutcome = {
    results: [{ id: "notify", status: "installed" }],
    notice: null,
  };
  const fake: PluginCatalogGateway = {
    sources: vi.fn(async () => [source()]),
    save: vi.fn(async (items: PluginCatalogSource[]) => {
      saved.push(items);
      return items;
    }),
    restoreDefaults: vi.fn(async () => [source()]),
    scan: vi.fn(async () => []),
    install: vi.fn(async () => outcome),
    ...overrides,
  };
  return { fake, saved, outcome };
}

describe("AddPluginCatalogSource", () => {
  test("valida, añade y persiste la lista completa", async () => {
    const { fake } = gateway();
    const result = await new AddPluginCatalogSource(fake).execute([source()], {
      name: "Mía",
      url: "https://example.com/plugins.json",
    });
    expect(result.source).toMatchObject({
      name: "Mía",
      url: "https://example.com/plugins.json",
    });
    expect(result.sources).toHaveLength(2);
    expect(fake.save).toHaveBeenCalledWith(result.sources);
  });
});

describe("RemovePluginCatalogSource", () => {
  test("quita solo la fuente indicada y persiste", async () => {
    const { fake } = gateway();
    const next = await new RemovePluginCatalogSource(fake).execute(
      [source(), source({ id: "otra", url: "https://x.dev/p.json" })],
      "otra",
    );
    expect(next).toHaveLength(1);
    expect(fake.save).toHaveBeenCalledWith([source()]);
  });

  test("si no existe no persiste", async () => {
    const { fake } = gateway();
    const current = [source()];
    await expect(new RemovePluginCatalogSource(fake).execute(current, "no-existe")).resolves.toBe(
      current,
    );
    expect(fake.save).not.toHaveBeenCalled();
  });
});

describe("RestoreDefaultPluginCatalogSources", () => {
  test("pide la integrada y la guarda", async () => {
    const { fake } = gateway();
    await expect(new RestoreDefaultPluginCatalogSources(fake).execute()).resolves.toHaveLength(1);
    expect(fake.restoreDefaults).toHaveBeenCalled();
  });
});

describe("ScanPluginCatalogSource", () => {
  test("delega en el gateway", async () => {
    const items = [entry()];
    const { fake } = gateway({ scan: vi.fn(async () => items) });
    await expect(new ScanPluginCatalogSource(fake).execute(source())).resolves.toEqual(items);
  });
});

describe("InstallCatalogPlugins", () => {
  test("deduplica por package y aplica la política", async () => {
    const { fake, outcome } = gateway();
    const result = await new InstallCatalogPlugins(fake).execute(
      [entry(), entry(), entry({ id: "wakatime", packageSpec: "opencode-wakatime" })],
      "overwrite",
    );
    expect(result).toBe(outcome);
    expect(fake.install).toHaveBeenCalledWith(
      [entry(), entry({ id: "wakatime", packageSpec: "opencode-wakatime" })],
      "overwrite",
    );
  });

  test("sin selección no llama al gateway", async () => {
    const { fake } = gateway();
    await expect(new InstallCatalogPlugins(fake).execute([], "skip")).resolves.toEqual({
      results: [],
      notice: null,
    });
    expect(fake.install).not.toHaveBeenCalled();
  });
});
