// @vitest-environment jsdom
import { beforeEach, describe, expect, test, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import {
  TauriBootstrapGateway,
  TauriContextsGateway,
  TauriFeatureGateway,
  TauriGitGateway,
  TauriIssueGateway,
  TauriLibraryGateway,
  TauriMcpCatalogGateway,
  TauriModelCatalogGateway,
  TauriPluginCatalogGateway,
  TauriPreviewGateway,
  TauriProfileGateway,
  TauriPullRequestGateway,
  TauriRepoGateway,
  TauriResourcesGateway,
  TauriSettingsGateway,
  TauriSkillCatalogGateway,
  TauriWorkspaceGateway,
} from "../data/TauriGateways";
import type { CreateWorkspaceInput, ProfileManifest, Subprofile } from "../types";
import type { Feature } from "../domain/features/model";
import type {
  FeatureArtifact,
  FeatureProfileStatus,
  FeatureRunnerInfo,
} from "../domain/features/coordinator";
import type { FeatureDeletePreview, FeatureDeleteOutcome } from "../domain/features/deletion";
import type { FeatureProvisionOutcome } from "../domain/features/provision";
import type { McpCatalogEntry, McpCatalogSource } from "../domain/catalog/mcpCatalog";
import type { PluginCatalogEntry, PluginCatalogSource } from "../domain/catalog/pluginCatalog";
import type { SkillCatalogSource } from "../domain/catalog/skillCatalog";
import type { GitStatusRaw } from "../domain/workspace/git";
import type { GhStatus, PullRequestCheck, PullRequestInfo } from "../domain/workspace/pullRequest";
import type { GitHubIssue } from "../domain/features/issue";
import type { PreviewProbe } from "../domain/preview/preview";
import type { PreviewProxySession } from "../domain/preview/element";
import type { FeatureAgentsScope } from "../domain/repositories/FeatureGateway";

const rawGit: GitStatusRaw = {
  branch: "main",
  upstream: "origin/main",
  aheadBehind: "2\t1",
  remote: "origin",
  mainBranch: "main",
  porcelain: " M a.ts\0?? b.ts\0",
  numstat: "1\t2\ta.ts\0",
  untrackedStats: [{ path: "b.ts", additions: 3, binary: false }],
};

beforeEach(() => {
  invoke.mockReset();
});

describe("TauriWorkspaceGateway y RepoGateway", () => {
  test("todos los comandos del workspace reenvían argumentos y resultados", async () => {
    const gateway = new TauriWorkspaceGateway();
    const createInput = {
      name: "Demo",
      repoId: "r1",
      projectPath: null,
      profileId: null,
      mode: "worktree",
      branch: null,
      base: null,
      worktreePath: null,
      useExistingBranch: false,
      fetch: false,
      mcpNames: [],
      skills: [],
      model: null,
    } satisfies CreateWorkspaceInput;
    const updateInput = {
      id: "w1",
      mcpNames: ["mcp"],
      skills: [{ id: "s1", path: "/tmp/s" }],
      model: "anthropic/claude",
      experimentalTodo: true,
      experimentalFullCodemode: false,
      experimentalSessionAsset: true,
    };
    invoke.mockResolvedValue({ ok: true });
    await gateway.create(createInput);
    await gateway.update(updateInput);
    await gateway.setDisabled({ id: "w1", disabledMcps: ["m"], disabledSkills: ["s"] });
    await gateway.reapplyProfile("w1");
    await gateway.updateProfile("w1");
    await gateway.worktreeMd("w1");
    await gateway.saveWorktreeMd("w1", "# md");
    await gateway.delete("w1", { removeWorktree: true, force: true, deleteDb: true });
    await gateway.delete("w1");
    await gateway.start("w1");
    await gateway.startProfile("w1", "p1");
    await gateway.stop("w1");
    await gateway.status();
    await gateway.worktreeStatus("w1");
    await gateway.repair("w1");
    await gateway.log("w1");
    await gateway.log("w1", 50);
    expect(invoke.mock.calls).toEqual([
      ["create_workspace", { input: createInput }],
      ["update_workspace", updateInput],
      ["set_workspace_disabled", { id: "w1", disabledMcps: ["m"], disabledSkills: ["s"] }],
      ["reapply_profile", { id: "w1" }],
      ["update_workspace_profile", { id: "w1" }],
      ["worktree_md", { id: "w1" }],
      ["save_worktree_md", { id: "w1", content: "# md" }],
      ["delete_workspace", { id: "w1", removeWorktree: true, force: true, deleteDb: true }],
      [
        "delete_workspace",
        { id: "w1", removeWorktree: undefined, force: undefined, deleteDb: undefined },
      ],
      ["start_workspace", { id: "w1" }],
      ["start_profile", { workspaceId: "w1", profileId: "p1" }],
      ["stop_workspace", { id: "w1" }],
      ["workspace_status"],
      ["worktree_status", { id: "w1" }],
      ["repair_workspace", { id: "w1" }],
      ["workspace_log", { id: "w1", lines: 200 }],
      ["workspace_log", { id: "w1", lines: 50 }],
    ]);
  });

  test("RepoGateway y BootstrapGateway", async () => {
    invoke.mockResolvedValue(undefined);
    const repos = new TauriRepoGateway();
    await repos.list();
    await repos.add("/repo");
    await repos.refresh("r1");
    await repos.setProfile("r1", "p1");
    await repos.setProfile("r1", null);
    await repos.remove("r1");
    await new TauriBootstrapGateway().bootstrap();
    expect(invoke.mock.calls).toEqual([
      ["list_repos"],
      ["add_repo", { path: "/repo" }],
      ["refresh_repo", { id: "r1" }],
      ["update_repo_profile", { id: "r1", profileId: "p1" }],
      ["update_repo_profile", { id: "r1", profileId: null }],
      ["remove_repo", { id: "r1" }],
      ["bootstrap"],
    ]);
  });
});

describe("TauriGitGateway, PullRequest e Issue", () => {
  test("git status/stage/unstage construyen GitStatus y diff respeta staged", async () => {
    const gateway = new TauriGitGateway();
    invoke.mockResolvedValue(rawGit);
    const status = await gateway.status("/repo");
    expect(status).toMatchObject({ branch: "main", upstream: "origin/main", ahead: 2, behind: 1 });
    expect(status.files.map((file) => file.path)).toEqual(["a.ts", "b.ts"]);
    await gateway.stage("/repo", ["a.ts"]);
    await gateway.unstage("/repo", ["a.ts"]);

    invoke.mockResolvedValueOnce("diff");
    await expect(gateway.stagedDiff("/repo")).resolves.toBe("diff");
    expect(invoke).toHaveBeenCalledWith("git_diff", { projectPath: "/repo", staged: true });

    await gateway.commit("/repo", "feat: algo");
    await gateway.push("/repo", { branch: "feat/x", setUpstream: true, remote: "origin" });
    await gateway.commits("/repo", "main", 10);
    await gateway.commits("/repo", "main");
    await gateway.mergeWorktree("/dst", "/src", "main");
    await gateway.mergeWorktree("/dst", "/src");
    expect(invoke).toHaveBeenCalledWith("git_commit", {
      projectPath: "/repo",
      message: "feat: algo",
    });
    expect(invoke).toHaveBeenCalledWith("git_push", {
      projectPath: "/repo",
      branch: "feat/x",
      setUpstream: true,
    });
    expect(invoke).toHaveBeenCalledWith("git_commits", {
      projectPath: "/repo",
      base: "main",
      limit: 10,
    });
    expect(invoke).toHaveBeenCalledWith("git_commits", {
      projectPath: "/repo",
      base: "main",
      limit: null,
    });
    expect(invoke).toHaveBeenCalledWith("git_merge_worktree", {
      destination: "/dst",
      source: "/src",
      base: "main",
    });
    expect(invoke).toHaveBeenCalledWith("git_merge_worktree", {
      destination: "/dst",
      source: "/src",
      base: null,
    });
  });

  test("PullRequestGateway crea el PR devolviendo {url} y IssueGateway lista con opciones", async () => {
    const pr = new TauriPullRequestGateway();
    invoke.mockResolvedValue(undefined);
    await pr.status();
    await pr.view("/repo");
    await pr.checks("/repo");
    invoke.mockResolvedValueOnce("https://github.com/acme/app/pull/1");
    await expect(
      pr.create("/repo", { base: "main", head: "feat", title: "T", body: "B" }),
    ).resolves.toEqual({ url: "https://github.com/acme/app/pull/1" });
    expect(invoke).toHaveBeenCalledWith("gh_pr_create", {
      input: { projectPath: "/repo", base: "main", head: "feat", title: "T", body: "B" },
    });

    const issues = new TauriIssueGateway();
    invoke.mockResolvedValue(undefined);
    await issues.status();
    await issues.list("/repo", { search: "bug", limit: 20 });
    await issues.list("/repo");
    expect(invoke).toHaveBeenCalledWith("gh_issue_list", {
      projectPath: "/repo",
      search: "bug",
      limit: 20,
    });
    expect(invoke).toHaveBeenCalledWith("gh_issue_list", {
      projectPath: "/repo",
      search: null,
      limit: null,
    });
  });
});

describe("TauriProfileGateway y TauriModelCatalogGateway", () => {
  test("todos los comandos de perfiles, AGENTS.md y subperfiles", async () => {
    const profiles = new TauriProfileGateway();
    invoke.mockResolvedValue(undefined);
    const manifest = { id: "p1", name: "Perfil" } as ProfileManifest;
    const subprofile = { id: "sp1", name: "Sub" } as Subprofile;
    await profiles.list();
    await profiles.save(manifest);
    await profiles.duplicate("origen", manifest);
    await profiles.delete("p1");
    await profiles.agentsMd("p1");
    await profiles.saveAgentsMd("p1", "repo md");
    await profiles.globalAgentsMd("p1");
    await profiles.saveGlobalAgentsMd("p1", "global md");
    await profiles.machineAgentsMd();
    await profiles.saveMachineAgentsMd("machine md");
    await profiles.repoAgentsMd("r1");
    await profiles.saveRepoAgentsMd("r1", "repo md");
    await profiles.listSubprofiles();
    await profiles.saveSubprofile(subprofile);
    await profiles.deleteSubprofile("sp1");
    expect(invoke.mock.calls).toEqual([
      ["list_profiles"],
      ["save_profile", { manifest }],
      ["duplicate_profile", { sourceId: "origen", manifest }],
      ["delete_profile", { id: "p1" }],
      ["profile_agents_md", { id: "p1" }],
      ["save_profile_agents_md", { id: "p1", content: "repo md" }],
      ["profile_global_agents_md", { id: "p1" }],
      ["save_profile_global_agents_md", { id: "p1", content: "global md" }],
      ["machine_agents_md"],
      ["save_machine_agents_md", { content: "machine md" }],
      ["repo_agents_md", { repoId: "r1" }],
      ["save_repo_agents_md", { repoId: "r1", content: "repo md" }],
      ["list_subprofiles"],
      ["save_subprofile", { subprofile }],
      ["delete_subprofile", { id: "sp1" }],
    ]);
  });

  test("ModelCatalogGateway lista proveedores", async () => {
    const models = new TauriModelCatalogGateway();
    invoke.mockResolvedValueOnce(["anthropic", "openai"]);
    await expect(models.providers()).resolves.toEqual(["anthropic", "openai"]);
    expect(invoke).toHaveBeenCalledWith("list_provider_ids");
  });
});

describe("Contexts, Settings, Library y Resources", () => {
  test("ContextsGateway cubre candidatos, borrado, runtime y lease", async () => {
    const contexts = new TauriContextsGateway();
    invoke.mockResolvedValue(undefined);
    await contexts.candidates();
    await contexts.delete(["h1", "h2"]);
    await contexts.runtime();
    await contexts.lease({
      contextHash: "h1",
      leaseId: "l1",
      reason: "chat",
      active: true,
    });
    expect(invoke.mock.calls).toEqual([
      ["context_candidates"],
      ["delete_contexts", { hashes: ["h1", "h2"] }],
      ["context_runtime_status"],
      ["context_lease_set", { contextHash: "h1", leaseId: "l1", reason: "chat", active: true }],
    ]);
  });

  test("Settings, Library y Resources", async () => {
    invoke.mockResolvedValue(undefined);
    const settings = new TauriSettingsGateway();
    await settings.get();
    await settings.save({} as never);
    const library = new TauriLibraryGateway();
    await library.library();
    await library.mcps();
    await library.skills();
    await library.skills("/repo");
    const resources = new TauriResourcesGateway();
    await resources.usage();
    await resources.usage(42);
    expect(invoke.mock.calls).toEqual([
      ["get_settings"],
      ["save_settings", { settings: {} }],
      ["list_library"],
      ["list_mcps"],
      ["list_skills", { projectPath: null }],
      ["list_skills", { projectPath: "/repo" }],
      ["resources", { pid: null }],
      ["resources", { pid: 42 }],
    ]);
  });
});

describe("Catálogos de skills, MCP y plugins", () => {
  test("SkillCatalogGateway", async () => {
    const catalog = new TauriSkillCatalogGateway();
    const source: SkillCatalogSource = {
      id: "openai",
      name: "OpenAI",
      repo: "openai/skills",
      subpath: null,
      addedAt: 1,
    };
    invoke.mockResolvedValue(undefined);
    await catalog.sources();
    await catalog.save([source]);
    await catalog.restoreDefaults();
    await catalog.scan(source);
    await catalog.install(source, ["a"], "overwrite");
    expect(invoke.mock.calls).toEqual([
      ["skill_catalog_sources"],
      ["save_skill_catalog_sources", { sources: [source] }],
      ["restore_skill_catalog_sources"],
      ["skill_catalog_scan", { source }],
      ["skill_catalog_install", { source, subpaths: ["a"], policy: "overwrite" }],
    ]);
  });

  test("McpCatalogGateway y PluginCatalogGateway", async () => {
    const mcp = new TauriMcpCatalogGateway();
    const mcpSource: McpCatalogSource = { id: "default", name: "Default", url: null, addedAt: 1 };
    const mcpEntry = { id: "e1" } as McpCatalogEntry;
    invoke.mockResolvedValue(undefined);
    await mcp.sources();
    await mcp.save([mcpSource]);
    await mcp.restoreDefaults();
    await mcp.scan(mcpSource);
    await mcp.install([mcpEntry], "skip", { e1: "token" });

    const plugins = new TauriPluginCatalogGateway();
    const pluginSource: PluginCatalogSource = {
      id: "default",
      name: "Default",
      url: null,
      addedAt: 1,
    };
    const pluginEntry = { id: "p1" } as PluginCatalogEntry;
    await plugins.sources();
    await plugins.save([pluginSource]);
    await plugins.restoreDefaults();
    await plugins.scan(pluginSource);
    await plugins.install([pluginEntry], "overwrite");

    expect(invoke.mock.calls).toEqual([
      ["mcp_catalog_sources"],
      ["save_mcp_catalog_sources", { sources: [mcpSource] }],
      ["restore_mcp_catalog_sources"],
      ["mcp_catalog_scan", { source: mcpSource }],
      ["mcp_catalog_install", { entries: [mcpEntry], policy: "skip", tokens: { e1: "token" } }],
      ["plugin_catalog_sources"],
      ["save_plugin_catalog_sources", { sources: [pluginSource] }],
      ["restore_plugin_catalog_sources"],
      ["plugin_catalog_scan", { source: pluginSource }],
      ["plugin_catalog_install", { entries: [pluginEntry], policy: "overwrite" }],
    ]);
  });
});

describe("TauriPreviewGateway", () => {
  test("probe, openExternal, startElementPicker y stopElementPicker", async () => {
    const preview = new TauriPreviewGateway();
    invoke.mockResolvedValue(undefined);
    await preview.probe("http://localhost:3000");
    await preview.openExternal("https://example.com");
    await preview.startElementPicker("http://localhost:3000", "tauri://localhost");
    await preview.stopElementPicker("tok-1");
    expect(invoke.mock.calls).toEqual([
      ["preview_probe", { url: "http://localhost:3000" }],
      ["open_external", { url: "https://example.com" }],
      ["preview_proxy_start", { url: "http://localhost:3000", appOrigin: "tauri://localhost" }],
      ["preview_proxy_stop", { token: "tok-1" }],
    ]);
  });
});

describe("TauriFeatureGateway", () => {
  test("todos los comandos de features y runners", async () => {
    const features = new TauriFeatureGateway();
    const feature = { id: "feat-1" } as Feature;
    invoke.mockResolvedValue(undefined);
    await features.list();
    await features.bootstrapCandidates("r1");
    await features.save(feature);
    await features.deletePreview("feat-1");
    await features.delete("feat-1", true);
    await features.provision("feat-1");
    await features.artifacts("feat-1");
    await features.writeArtifact("feat-1", "BRIEF.md", "# brief");
    await features.startRunner("feat-1", "coord");
    await features.startRunner("feat-1", null);
    await features.startStepRunner("feat-1", "step-1", "p1");
    await features.runnerStatus("feat-1");
    await features.profileStatus("feat-1");
    await features.updateTargetProfile("feat-1", "t1");
    await features.updateTargetProfile("feat-1", null);
    await features.stopRunner("feat-1");
    await features.instructions("feat-1");
    await features.saveInstructions("feat-1", "instrucciones");
    await features.saveAgentsLayer("feat-1", "root", "t1", "agents");
    expect(invoke.mock.calls).toEqual([
      ["list_features"],
      ["detect_bootstrap_candidates", { repoId: "r1" }],
      ["save_feature", { feature }],
      ["feature_delete_preview", { id: "feat-1" }],
      ["delete_feature", { id: "feat-1", forceDirty: true }],
      ["provision_feature", { id: "feat-1" }],
      ["feature_artifacts", { id: "feat-1" }],
      ["write_feature_artifact", { id: "feat-1", name: "BRIEF.md", content: "# brief" }],
      ["start_feature_runner", { featureId: "feat-1", profileId: "coord" }],
      ["start_feature_runner", { featureId: "feat-1", profileId: null }],
      ["start_feature_step_runner", { featureId: "feat-1", stepId: "step-1", profileId: "p1" }],
      ["feature_runner_status", { featureId: "feat-1" }],
      ["feature_profile_status", { featureId: "feat-1" }],
      ["update_feature_target_profile", { featureId: "feat-1", targetId: "t1" }],
      ["update_feature_target_profile", { featureId: "feat-1", targetId: null }],
      ["stop_feature_runner", { featureId: "feat-1" }],
      ["feature_instructions", { featureId: "feat-1" }],
      ["save_feature_instructions", { featureId: "feat-1", content: "instrucciones" }],
      [
        "save_feature_agents_layer",
        { featureId: "feat-1", scope: "root", targetId: "t1", content: "agents" },
      ],
    ]);
  });

  test("los resultados se propagan sin transformación", async () => {
    const features = new TauriFeatureGateway();
    const artifact: FeatureArtifact = { name: "BRIEF.md", content: "# brief" };
    const runner: FeatureRunnerInfo = {
      featureId: "feat-1",
      profileId: "coord",
      directory: "/tmp/demo",
      contextHash: "h",
      server: {
        workspaceId: "feat-1",
        baseUrl: "http://127.0.0.1:1",
        password: "pw",
        port: 1,
        pid: 2,
      },
      warnings: [],
    };
    const status: FeatureProfileStatus = {
      targetId: "t1",
      name: "Web",
      profileId: "p1",
      currentRevision: 1,
      frozenRevision: 1,
      subprofileId: null,
      subprofileCurrent: null,
      subprofileFrozen: null,
      pending: false,
    };
    const preview: FeatureDeletePreview = {
      featureId: "feat-1",
      name: "Demo",
      directory: "/data/features/feat-1",
      worktrees: [],
      warnings: [],
    };
    const outcome: FeatureDeleteOutcome = {
      featureDeleted: true,
      removedWorktrees: [],
      removedBranches: [],
      keptBranches: [],
      errors: [],
      warnings: [],
    };
    const provision = { ok: true } as unknown as FeatureProvisionOutcome;
    const scope: FeatureAgentsScope = "global";

    invoke.mockResolvedValueOnce(undefined); // save
    invoke.mockResolvedValueOnce([artifact]);
    await features.save({ id: "feat-1" } as Feature);
    await expect(features.artifacts("feat-1")).resolves.toEqual([artifact]);
    invoke.mockResolvedValueOnce(runner);
    await expect(features.startRunner("feat-1", "coord")).resolves.toBe(runner);
    invoke.mockResolvedValueOnce([status]);
    await expect(features.profileStatus("feat-1")).resolves.toEqual([status]);
    invoke.mockResolvedValueOnce(preview);
    await expect(features.deletePreview("feat-1")).resolves.toBe(preview);
    invoke.mockResolvedValueOnce(outcome);
    await expect(features.delete("feat-1", false)).resolves.toBe(outcome);
    invoke.mockResolvedValueOnce(provision);
    await expect(features.provision("feat-1")).resolves.toBe(provision);
    invoke.mockResolvedValueOnce(runner);
    await expect(features.runnerStatus("feat-1")).resolves.toBe(runner);
    invoke.mockResolvedValueOnce(status);
    await expect(features.updateTargetProfile("feat-1", "t1")).resolves.toBe(status);
    invoke.mockResolvedValueOnce("instrucciones");
    await expect(features.instructions("feat-1")).resolves.toBe("instrucciones");
    invoke.mockResolvedValueOnce({ id: "feat-1" } as Feature);
    await expect(features.saveInstructions("feat-1", "x")).resolves.toEqual({ id: "feat-1" });
    invoke.mockResolvedValueOnce({ id: "feat-1" } as Feature);
    await expect(features.saveAgentsLayer("feat-1", scope, null, "y")).resolves.toEqual({
      id: "feat-1",
    });
    await expect(features.writeArtifact("feat-1", "NOTES.md", "n")).resolves.toBeUndefined();
    expect(invoke).toHaveBeenCalledWith("save_feature_agents_layer", {
      featureId: "feat-1",
      scope: "global",
      targetId: null,
      content: "y",
    });
  });
});

describe("Otros tipos de resultados del adaptador", () => {
  test("Git, PR e Issue devuelven los payloads del comando", async () => {
    const git = new TauriGitGateway();
    invoke.mockResolvedValueOnce({ oid: "abc" });
    await expect(git.commit("/repo", "msg")).resolves.toEqual({ oid: "abc" });
    const pr = new TauriPullRequestGateway();
    const info = { number: 1 } as PullRequestInfo;
    const checks: PullRequestCheck[] = [];
    const ghStatus: GhStatus = {
      installed: true,
      authenticated: true,
      version: "2.0.0",
      message: null,
      docsUrl: "https://cli.github.com",
    };
    invoke.mockResolvedValueOnce(ghStatus);
    await expect(pr.status()).resolves.toBe(ghStatus);
    invoke.mockResolvedValueOnce(info);
    await expect(pr.view("/repo")).resolves.toBe(info);
    invoke.mockResolvedValueOnce(checks);
    await expect(pr.checks("/repo")).resolves.toEqual(checks);
    const issues = new TauriIssueGateway();
    const issue = { number: 2 } as GitHubIssue;
    invoke.mockResolvedValueOnce(ghStatus);
    await expect(issues.status()).resolves.toBe(ghStatus);
    invoke.mockResolvedValueOnce([issue]);
    await expect(issues.list("/repo")).resolves.toEqual([issue]);
  });

  test("PreviewGateway propaga los payloads de probe y sesión del selector", async () => {
    const preview = new TauriPreviewGateway();
    const probe: PreviewProbe = {
      ok: true,
      status: 200,
      title: null,
      error: null,
      frameBlocked: false,
      verified: true,
    };
    const session: PreviewProxySession = {
      baseUrl: "http://localhost:3000",
      token: "t",
      proxyOrigin: "http://localhost:3001",
      nonce: "n",
    };
    invoke.mockResolvedValueOnce(probe);
    await expect(preview.probe("http://localhost:3000")).resolves.toBe(probe);
    invoke.mockResolvedValueOnce(session);
    await expect(
      preview.startElementPicker("http://localhost:3000", "tauri://localhost"),
    ).resolves.toBe(session);
  });
});
