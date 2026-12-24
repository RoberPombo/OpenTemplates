// @vitest-environment jsdom
import { beforeEach, describe, expect, test, vi } from "vitest";

const invoke = vi.fn();
vi.mock("@tauri-apps/api/core", () => ({ invoke: (...args: unknown[]) => invoke(...args) }));

import { api } from "../data/tauriCommands";

beforeEach(() => {
  invoke.mockReset();
  invoke.mockResolvedValue(undefined);
});

describe("api de comandos Tauri — argumentos por defecto y exports de sesión", () => {
  test("normaliza opcionales a null/undefined en los comandos con parámetros opcionales", async () => {
    await api.listSkills();
    await api.deleteWorkspace("w1");
    await api.gitCommits("/repo", "main");
    await api.resources();
    await api.workspaceLog("w1");
    expect(invoke.mock.calls).toEqual([
      ["list_skills", { projectPath: null }],
      [
        "delete_workspace",
        { id: "w1", removeWorktree: undefined, force: undefined, deleteDb: undefined },
      ],
      ["git_commits", { projectPath: "/repo", base: "main", limit: null }],
      ["resources", { pid: null }],
      ["workspace_log", { id: "w1", lines: 200 }],
    ]);
  });

  test("beginSessionFile, writeTextFile y readTextFile usan el ticket del comando nativo", async () => {
    invoke.mockResolvedValueOnce({ path: "/tmp/a.json", token: "tok" });
    await expect(api.beginSessionFile("write", "a.json", "json")).resolves.toEqual({
      path: "/tmp/a.json",
      token: "tok",
    });
    invoke.mockResolvedValueOnce(true);
    await api.writeTextFile("/tmp/a.json", "{}", false, "tok");
    invoke.mockResolvedValueOnce("contenido");
    await expect(api.readTextFile("/tmp/a.json", "tok")).resolves.toBe("contenido");
    expect(invoke.mock.calls.slice(1)).toEqual([
      ["write_text_file", { path: "/tmp/a.json", contents: "{}", overwrite: false, token: "tok" }],
      ["read_text_file", { path: "/tmp/a.json", token: "tok" }],
    ]);
  });
});
