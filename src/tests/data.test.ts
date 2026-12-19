// @vitest-environment jsdom
import { beforeEach, describe, expect, test, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import {
  TauriBootstrapGateway,
  TauriLibraryGateway,
  TauriModelCatalogGateway,
  TauriRepoGateway,
  TauriResourcesGateway,
  TauriSettingsGateway,
  TauriProfileGateway,
  TauriSkillCatalogGateway,
  TauriMcpCatalogGateway,
  TauriPluginCatalogGateway,
  TauriWorkspaceGateway,
} from "../data/TauriGateways";
import { LocalStoragePreferences } from "../data/LocalStoragePreferences";
import { CompositionRoot } from "../CompositionRoot";
import type { ProfileManifest } from "../types";
import type { McpCatalogEntry } from "../domain/catalog/mcpCatalog";
import type { PluginCatalogEntry } from "../domain/catalog/pluginCatalog";
import { makeWorkspace } from "../tests/fakes";

beforeEach(() => {
  invoke.mockReset();
  localStorage.clear();
});

// Contrato de los adaptadores: se conservan los tests de mapeo de argumentos camelCase
// y de normalización de errores porque son comportamiento propio del adaptador, no una
// delegación 1:1. Los tests de simple reenvío (p. ej. un adaptador que solo llama
// a window.confirm) se retiraron: se rompen con cualquier refactor sin detectar un fallo real.
describe("TauriModelCatalogGateway", () => {
  test("comparte la carga del catálogo y permite reintentar si falla", async () => {
    const gateway = new TauriModelCatalogGateway();
    invoke.mockRejectedValueOnce(new Error("sin binario"));
    await expect(gateway.list()).rejects.toThrow("sin binario");

    const models = [
      {
        key: "opencode-go/muse-ember-1.1",
        providerID: "opencode-go",
        id: "muse-ember-1.1",
        name: "Muse Ember",
        inputModalities: ["text"],
        outputModalities: ["text"],
      },
    ];
    invoke.mockResolvedValue(models);
    const [first, second] = await Promise.all([gateway.list(), gateway.list()]);
    expect(first).toEqual(models);
    expect(second).toEqual(models);
    expect(await gateway.list()).toEqual(models);
    expect(invoke).toHaveBeenCalledTimes(2);
  });
});

describe("TauriGateways — mapeo de comandos y argumentos", () => {
  test("mapea llamadas del workspace a los comandos con args camelCase", async () => {
    invoke.mockResolvedValue(undefined);
    const gateway = new TauriWorkspaceGateway();
    await gateway.delete("w1", { removeWorktree: true, force: true });
    expect(invoke).toHaveBeenCalledWith("delete_workspace", {
      id: "w1",
      removeWorktree: true,
      force: true,
      deleteDb: undefined,
    });
    await gateway.start("w1");
    expect(invoke).toHaveBeenCalledWith("start_workspace", { id: "w1" });
    await gateway.log("w1");
    expect(invoke).toHaveBeenCalledWith("workspace_log", { id: "w1", lines: 200 });
  });

  test("repo/perfil/settings/library/resources/bootstrap", async () => {
    invoke.mockResolvedValue(null);
    await new TauriRepoGateway().add("/repo");
    expect(invoke).toHaveBeenCalledWith("add_repo", { path: "/repo" });
    await new TauriProfileGateway().saveAgentsMd("t1", "contenido");
    expect(invoke).toHaveBeenCalledWith("save_profile_agents_md", {
      id: "t1",
      content: "contenido",
    });
    const manifest = { id: "copia", name: "Copia" } as ProfileManifest;
    await new TauriProfileGateway().duplicate("origen", manifest);
    expect(invoke).toHaveBeenCalledWith("duplicate_profile", {
      sourceId: "origen",
      manifest,
    });
    await new TauriSettingsGateway().get();
    expect(invoke).toHaveBeenCalledWith("get_settings");
    await new TauriLibraryGateway().skills("/p");
    expect(invoke).toHaveBeenCalledWith("list_skills", { projectPath: "/p" });
    const catalog = new TauriSkillCatalogGateway();
    const source = {
      id: "openai",
      name: "OpenAI Skills",
      repo: "openai/skills",
      subpath: null,
      addedAt: 1,
    };
    await catalog.save([source]);
    expect(invoke).toHaveBeenCalledWith("save_skill_catalog_sources", { sources: [source] });
    await catalog.scan(source);
    expect(invoke).toHaveBeenCalledWith("skill_catalog_scan", { source });
    await catalog.install(source, ["skills/a"], "skip");
    expect(invoke).toHaveBeenCalledWith("skill_catalog_install", {
      source,
      subpaths: ["skills/a"],
      policy: "skip",
    });
    await catalog.restoreDefaults();
    expect(invoke).toHaveBeenCalledWith("restore_skill_catalog_sources");
    const mcpCatalog = new TauriMcpCatalogGateway();
    const mcpSource = { id: "default", name: "Catálogo integrado", url: null, addedAt: 1 };
    const mcpEntry = {
      id: "deepwiki",
      name: "DeepWiki",
      description: "",
      homepage: null,
      categories: [],
      auth: { type: "none" },
      config: { type: "remote", url: "https://mcp.deepwiki.com/mcp" },
      sourceId: "default",
      installed: false,
    } satisfies McpCatalogEntry;
    await mcpCatalog.save([mcpSource]);
    expect(invoke).toHaveBeenCalledWith("save_mcp_catalog_sources", { sources: [mcpSource] });
    await mcpCatalog.scan(mcpSource);
    expect(invoke).toHaveBeenCalledWith("mcp_catalog_scan", { source: mcpSource });
    await mcpCatalog.install([mcpEntry], "overwrite", { deepwiki: "abc" });
    expect(invoke).toHaveBeenCalledWith("mcp_catalog_install", {
      entries: [mcpEntry],
      policy: "overwrite",
      tokens: { deepwiki: "abc" },
    });
    await mcpCatalog.restoreDefaults();
    expect(invoke).toHaveBeenCalledWith("restore_mcp_catalog_sources");
    const pluginCatalog = new TauriPluginCatalogGateway();
    const pluginSource = { id: "default", name: "Catálogo integrado", url: null, addedAt: 1 };
    const pluginEntry = {
      id: "notify",
      name: "Notify",
      description: "",
      packageSpec: "opencode-notify",
      homepage: null,
      categories: [],
      sourceId: "default",
      installed: false,
    } satisfies PluginCatalogEntry;
    await pluginCatalog.save([pluginSource]);
    expect(invoke).toHaveBeenCalledWith("save_plugin_catalog_sources", {
      sources: [pluginSource],
    });
    await pluginCatalog.scan(pluginSource);
    expect(invoke).toHaveBeenCalledWith("plugin_catalog_scan", { source: pluginSource });
    await pluginCatalog.install([pluginEntry], "overwrite");
    expect(invoke).toHaveBeenCalledWith("plugin_catalog_install", {
      entries: [pluginEntry],
      policy: "overwrite",
    });
    await pluginCatalog.restoreDefaults();
    expect(invoke).toHaveBeenCalledWith("restore_plugin_catalog_sources");
    await new TauriResourcesGateway().usage(42);
    expect(invoke).toHaveBeenCalledWith("resources", { pid: 42 });
    await new TauriBootstrapGateway().bootstrap();
    expect(invoke).toHaveBeenCalledWith("bootstrap");
  });

  test("errores de transporte se normalizan a Error con mensaje legible", async () => {
    invoke.mockRejectedValue("comando roto");
    await expect(new TauriWorkspaceGateway().start("w1")).rejects.toThrow("comando roto");
    invoke.mockRejectedValue({ code: 500 });
    await expect(new TauriRepoGateway().list()).rejects.toThrow('{"code":500}');
  });
});

describe("LocalStoragePreferences", () => {
  test("get/set/remove sobre localStorage", () => {
    const preferences = new LocalStoragePreferences();
    expect(preferences.get("opentemplates:selected")).toBeNull();
    preferences.set("opentemplates:selected", "w1");
    expect(localStorage.getItem("opentemplates:selected")).toBe("w1");
    expect(preferences.get("opentemplates:selected")).toBe("w1");
    preferences.remove("opentemplates:selected");
    expect(preferences.get("opentemplates:selected")).toBeNull();
  });
});

describe("CompositionRoot", () => {
  // La política (confirmar y borrar) la cubre DeleteWorkspace en el dominio; aquí solo se
  // comprueba que el Composition Root inyecta los puertos sobrescritos y no otros.
  test("provideDeleteWorkspace cablea gateway y confirmación (sobrescribibles en tests)", async () => {
    const deleted: string[] = [];
    const root = new CompositionRoot({
      workspaces: {
        delete: async (id: string) => {
          deleted.push(id);
        },
      } as never,
      confirm: { confirm: async () => true },
    });
    const result = await root.provideDeleteWorkspace().execute(makeWorkspace());
    expect(result.deleted).toBe(true);
    expect(deleted).toEqual(["w1"]);
  });
});
