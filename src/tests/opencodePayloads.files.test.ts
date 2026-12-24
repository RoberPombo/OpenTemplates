// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  toFileChangeSummaries,
  toFileChanges,
  toFileContent,
  toFileTreeEntries,
  toMcpServerStatuses,
  toServerEvent,
  toTerminalInfo,
  toTerminalInfos,
  toTerminalTicket,
} from "../data/opencodePayloads";
// Caracterización del estrechado de payloads en la frontera con opencode.

describe("toFileChanges", () => {
  test("mapea la forma real de session.diff y vcs.diff", () => {
    const payload = [
      {
        file: "notas.txt",
        patch: "diff --git a/notas.txt b/notas.txt\n@@ -1 +1 @@\n-dos\n+dos cambiado\n",
        additions: 1,
        deletions: 1,
        status: "modified",
      },
      {
        file: "nuevo.txt",
        patch: "diff --git a/nuevo.txt b/nuevo.txt\n@@ -0,0 +1 @@\n+nuevo\n",
        additions: 1,
        deletions: 0,
        status: "added",
        more: true,
      },
    ];
    expect(toFileChanges(payload)).toEqual([
      {
        file: "notas.txt",
        patch: "diff --git a/notas.txt b/notas.txt\n@@ -1 +1 @@\n-dos\n+dos cambiado\n",
        additions: 1,
        deletions: 1,
        status: "modified",
      },
      {
        file: "nuevo.txt",
        patch: "diff --git a/nuevo.txt b/nuevo.txt\n@@ -0,0 +1 @@\n+nuevo\n",
        additions: 1,
        deletions: 0,
        status: "added",
        more: true,
      },
    ]);
  });
  test("descarta entradas sin fichero o con estado desconocido y rellena huecos", () => {
    expect(
      toFileChanges([
        null,
        { status: "added" },
        { file: "raro.txt", status: "renamed" },
        { file: "sin-contadores.txt", status: "deleted", patch: 4 },
      ]),
    ).toEqual([
      {
        file: "sin-contadores.txt",
        additions: 0,
        deletions: 0,
        status: "deleted",
        patch: "",
      },
    ]);
    expect(toFileChanges(undefined)).toEqual([]);
  });
  test("vcs.status comparte estado pero no arrastra el parche", () => {
    expect(
      toFileChangeSummaries([
        { file: "a.ts", additions: 2, deletions: 1, status: "modified" },
        { file: "b.ts", additions: 0, deletions: 3, status: "deleted" },
      ]),
    ).toEqual([
      { file: "a.ts", additions: 2, deletions: 1, status: "modified" },
      { file: "b.ts", additions: 0, deletions: 3, status: "deleted" },
    ]);
  });
});

describe("ficheros", () => {
  test("mapea los hijos de una carpeta y descarta entradas inválidas", () => {
    expect(
      toFileTreeEntries([
        { path: "src/", type: "directory" },
        { path: "README.md", type: "file" },
        null,
        { path: "raro", type: "socket" },
      ]),
    ).toEqual([
      { path: "src/", type: "directory" },
      { path: "README.md", type: "file" },
    ]);
  });
  test("decodifica el contenido de file.read", () => {
    const content = toFileContent(new TextEncoder().encode("hola\n"));
    expect(content).toMatchObject({ kind: "text", text: "hola\n", truncated: false });
    expect(toFileContent(new Uint8Array([0, 1]))).toMatchObject({
      kind: "binary",
      text: "",
    });
  });
});

describe("payloads de terminal", () => {
  test("estrecha el PTY del SDK y la lista de pty.list", () => {
    expect(
      toTerminalInfo({
        location: { directory: "/tmp/demo" },
        data: {
          id: "pty_1",
          title: "Terminal 1",
          command: "/usr/bin/bash",
          args: ["-l"],
          cwd: "/tmp/demo",
          status: "running",
          pid: 22,
        },
      }),
    ).toEqual({
      id: "pty_1",
      title: "Terminal 1",
      status: "running",
      cwd: "/tmp/demo",
      pid: 22,
      exitCode: undefined,
    });
    expect(toTerminalInfo({ status: "running" })).toBeNull();
    expect(
      toTerminalInfos({
        data: [{ id: "pty_1", status: "running", cwd: "/tmp/demo", pid: 1 }, { status: "running" }],
      }),
    ).toHaveLength(1);
  });

  test("acepta el ticket dentro del wrapper del SDK", () => {
    expect(toTerminalTicket({ location: {}, data: { ticket: "abc", expires_in: 60 } })).toEqual({
      ticket: "abc",
      expiresIn: 60,
    });
    expect(toTerminalTicket({ data: { ticket: "", expires_in: 60 } })).toBeNull();
    expect(toTerminalTicket({ ticket: "suelto" })).toEqual({ ticket: "suelto", expiresIn: 0 });
  });
});

describe("payloads de MCP", () => {
  test("aplana estado y error de mcp.list", () => {
    expect(
      toMcpServerStatuses({
        data: [
          { name: "context7", status: { status: "connected" } },
          { name: "postgres", status: { status: "failed", error: "process exited" } },
          { name: "oauth", status: { status: "needs_auth", error: "login" } },
          { name: "apagado", status: { status: "disabled" } },
          { status: { status: "connected" } },
        ],
      }),
    ).toEqual([
      { name: "context7", state: "connected", error: undefined, title: undefined },
      { name: "postgres", state: "failed", error: "process exited", title: undefined },
      { name: "oauth", state: "needs_auth", error: "login", title: undefined },
      { name: "apagado", state: "disabled", error: undefined, title: undefined },
    ]);
    expect(toMcpServerStatuses({ data: [{ name: "x", status: "needsAuth" }] })).toEqual([
      { name: "x", state: "needs_auth", error: undefined, title: undefined },
    ]);
  });

  test("mcp.status.changed se estrecha con el nombre del servidor", () => {
    expect(toServerEvent({ type: "mcp.status.changed", data: { server: "postgres" } })).toEqual({
      type: "mcp.status.changed",
      data: { server: "postgres" },
      mcp: { server: "postgres" },
    });
    expect(toServerEvent({ type: "mcp.status.changed", data: {} }).mcp).toBeUndefined();
  });
});
