import { describe, expect, test, vi } from "vitest";
import { AddMcpCatalogSource } from "../usecases/AddMcpCatalogSource";
import { RemoveMcpCatalogSource } from "../usecases/RemoveMcpCatalogSource";
import { RestoreDefaultMcpCatalogSources } from "../usecases/RestoreDefaultMcpCatalogSources";
import { ScanMcpCatalogSource } from "../usecases/ScanMcpCatalogSource";
import { InstallCatalogMcps } from "../usecases/InstallCatalogMcps";
import type {
  McpCatalogEntry,
  McpCatalogInstallOutcome,
  McpCatalogSource,
} from "../catalog/mcpCatalog";
import type { McpCatalogGateway } from "../repositories/McpCatalogGateway";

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

function gateway(overrides: Partial<McpCatalogGateway> = {}) {
  const saved: McpCatalogSource[][] = [];
  const outcome: McpCatalogInstallOutcome = {
    results: [{ id: "deepwiki", status: "installed" }],
    notice: null,
  };
  const fake: McpCatalogGateway = {
    sources: vi.fn(async () => [source()]),
    save: vi.fn(async (items: McpCatalogSource[]) => {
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

describe("AddMcpCatalogSource", () => {
  test("valida, añade y persiste la lista completa", async () => {
    const { fake } = gateway();
    const result = await new AddMcpCatalogSource(fake).execute([source()], {
      name: "Mía",
      url: "https://example.com/mcp.json",
    });
    expect(result.source).toMatchObject({
      name: "Mía",
      url: "https://example.com/mcp.json",
    });
    expect(result.sources).toHaveLength(2);
    expect(fake.save).toHaveBeenCalledWith(result.sources);
  });
});

describe("RemoveMcpCatalogSource", () => {
  test("quita solo la fuente indicada y persiste", async () => {
    const { fake } = gateway();
    const next = await new RemoveMcpCatalogSource(fake).execute(
      [source(), source({ id: "otra", url: "https://x.dev/c.json" })],
      "otra",
    );
    expect(next).toHaveLength(1);
    expect(fake.save).toHaveBeenCalledWith([source()]);
  });

  test("si no existe no persiste", async () => {
    const { fake } = gateway();
    const current = [source()];
    await expect(new RemoveMcpCatalogSource(fake).execute(current, "no-existe")).resolves.toBe(
      current,
    );
    expect(fake.save).not.toHaveBeenCalled();
  });
});

describe("RestoreDefaultMcpCatalogSources", () => {
  test("pide la integrada y la guarda", async () => {
    const { fake } = gateway();
    await expect(new RestoreDefaultMcpCatalogSources(fake).execute()).resolves.toHaveLength(1);
    expect(fake.restoreDefaults).toHaveBeenCalled();
  });
});

describe("ScanMcpCatalogSource", () => {
  test("delega en el gateway", async () => {
    const items = [entry()];
    const { fake } = gateway({ scan: vi.fn(async () => items) });
    await expect(new ScanMcpCatalogSource(fake).execute(source())).resolves.toEqual(items);
  });
});

describe("InstallCatalogMcps", () => {
  test("deduplica y aplica la política con los tokens", async () => {
    const { fake, outcome } = gateway();
    const result = await new InstallCatalogMcps(fake).execute(
      [entry(), entry(), entry({ id: "context7" })],
      "overwrite",
      { context7: "abc" },
    );
    expect(result).toBe(outcome);
    expect(fake.install).toHaveBeenCalledWith([entry(), entry({ id: "context7" })], "overwrite", {
      context7: "abc",
    });
  });

  test("un token obligatorio ausente bloquea antes de tocar el gateway", async () => {
    const { fake } = gateway();
    const required = entry({
      id: "context7",
      name: "Context7",
      auth: { type: "token", header: "Authorization", optional: false },
    });
    await expect(new InstallCatalogMcps(fake).execute([required], "skip")).rejects.toThrow(
      /Falta el token de «Context7»/,
    );
    expect(fake.install).not.toHaveBeenCalled();
  });

  test("sin selección no llama al gateway", async () => {
    const { fake } = gateway();
    await expect(new InstallCatalogMcps(fake).execute([], "skip")).resolves.toEqual({
      results: [],
      notice: null,
    });
    expect(fake.install).not.toHaveBeenCalled();
  });
});
