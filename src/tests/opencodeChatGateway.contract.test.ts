// @vitest-environment node
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { ServerInfo } from "../types";

const { makeMock, sdkRef } = vi.hoisted(() => ({
  makeMock: vi.fn(),
  sdkRef: { current: null as unknown },
}));

vi.mock("@opencode/client", () => ({
  OpenCode: {
    make: (...args: unknown[]) => {
      makeMock(...args);
      return sdkRef.current;
    },
  },
}));

import { createChatGateway } from "../data/OpencodeChatGateway";
import { REDACTED_PATH, REDACTED_SECRET } from "../domain/chat/transfer";

const server: ServerInfo = {
  workspaceId: "w1",
  baseUrl: "http://127.0.0.1:4096",
  password: "secreto",
  port: 4096,
  pid: 42,
};

function makeSdk() {
  const session = {
    create: vi.fn(async (input: unknown) => ({ id: "s-new", input })),
    get: vi.fn(async () => ({
      projectID: "p1",
      cost: 0.5,
      tokens: { input: 10, output: 4 },
      outcome: "succeeded",
      time: { idle: 123 },
      agent: "build",
      metadata: { perfil: "x" },
      revert: { messageID: "msg-1" },
    })),
    diff: vi.fn(async () => [
      { file: "a.ts", status: "modified", additions: 2, deletions: 1, patch: "@@" },
    ]),
    stats: vi.fn(async () => ({
      range: { from: 1, to: 2 },
      sessions: 3,
      prompts: 4,
      tokens: { input: 10, output: 5 },
      cost: 0.25,
    })),
    prompt: vi.fn(async () => ({
      id: "i1",
      type: "user",
      payload: { text: "hola" },
      delivery: "queue",
    })),
    command: vi.fn(async () => "command-ok"),
    interrupt: vi.fn(async () => "interrupt-ok"),
    switchModel: vi.fn(async () => "model-ok"),
    switchAgent: vi.fn(async () => "agent-ok"),
    update: vi.fn(async () => "update-ok"),
    remove: vi.fn(async () => "remove-ok"),
    export: vi.fn(async () => ({
      info: {
        id: "s1",
        title: "Sesión /home/ana/private",
        location: { directory: "/home/ana/project" },
      },
      messages: [
        {
          id: "m1",
          type: "user",
          text: "clave sk-abcdefghijklmnopqrstuvwxyz",
          authorization: "Bearer token",
        },
      ],
    })),
    import: vi.fn(async () => ({ id: "imported-id" })),
    fork: vi.fn(async () => ({ id: "fork-id" })),
    revert: {
      stage: vi.fn(async (input: { messageID: string }) => ({ messageID: input.messageID })),
      clear: vi.fn(async () => "clear-ok"),
      commit: vi.fn(async () => "commit-ok"),
    },
    list: vi.fn(async () => ({
      data: [
        {
          id: "s1",
          title: "Uno",
          cost: 1,
          tokens: { input: 2, output: 3 },
          time: { created: 10, updated: 20 },
        },
      ],
    })),
    inbox: {
      list: vi.fn(async () => [
        { id: "in-1", type: "user", payload: { text: "pendiente" }, delivery: "steer" },
      ]),
      cancel: vi.fn(async () => "inbox-cancel"),
      update: vi.fn(async () => "inbox-update"),
    },
    form: {
      list: vi.fn(async () => ({
        data: [{ id: "f1", sessionID: "s1", title: "Pregunta", fields: [] }],
      })),
      reply: vi.fn(async () => "form-reply"),
      cancel: vi.fn(async () => "form-cancel"),
    },
  };

  const sdk = {
    session,
    experimental: {
      session: {
        contextUsage: vi.fn(async () => ({
          sessionID: "s1",
          throughSeq: 5,
          window: { measured: 100, limit: 1000, lastOutput: 1, lastReasoning: 1 },
        })),
        contextRaw: vi.fn(async () => ({
          sessionID: "s1",
          throughSeq: 5,
          measuredPrompt: 100,
          parts: [{ index: 0, slot: "system", wire: "system", text: "hola" }],
        })),
        log: vi.fn(async function* () {
          yield {
            id: "evt_1",
            created: 1000,
            type: "session.execution.started",
            durable: { aggregateID: "s1", seq: 1 },
            data: { sessionID: "s1" },
          };
        }),
        asset: vi.fn(async () => ({
          data: [
            {
              id: "asset-1",
              sessionID: "s1",
              messageID: "m1",
              type: "image",
              source: "user",
              mime: "image/png",
              blobID: "blob-1",
            },
          ],
          cursor: { next: "c2" },
          counts: { image: 1, video: 0, audio: 0, document: 0 },
        })),
      },
      blob: {
        content: vi.fn(async () => new Uint8Array([1, 2, 3])),
      },
      mcp: {
        connect: vi.fn(async () => "connect-ok"),
        disconnect: vi.fn(async () => "disconnect-ok"),
      },
      generate: {
        decisions: vi.fn(async () => ({
          answers: [{ type: "choice", name: "goal_state", choice: "done" }],
        })),
        text: vi.fn(async () => ({ text: "resumen" })),
      },
    },
    message: {
      list: vi.fn(async () => ({
        data: [{ id: "m1", type: "user", text: "hola" }],
        cursor: { previous: null, next: "c2" },
      })),
    },
    project: {
      list: vi.fn(async () => [{ id: "p1", canonical: "/tmp/demo" }]),
    },
    worktree: {
      list: vi.fn(async () => [{ directory: "/tmp/wt" }]),
      create: vi.fn(async () => ({ directory: "/tmp/wt/new" })),
      remove: vi.fn(async () => "remove-wt-ok"),
    },
    model: {
      list: vi.fn(async () => ({
        data: [{ providerID: "anthropic", id: "claude", name: "Claude" }],
      })),
      default: vi.fn(async () => ({ data: { providerID: "anthropic", id: "claude" } })),
    },
    agent: {
      list: vi.fn(async () => ({ data: [{ id: "build", name: "Build" }] })),
    },
    command: {
      list: vi.fn(async () => ({ data: [{ name: "review", description: "Revisa" }] })),
    },
    skill: {
      list: vi.fn(async () => ({ data: [{ id: "s1", name: "Skill", description: "Hace algo" }] })),
    },
    vcs: {
      get: vi.fn(async () => ({ data: { branch: { current: "main" } } })),
      status: vi.fn(async () => ({
        data: [{ file: "a.ts", status: "added", additions: 1, deletions: 0 }],
      })),
      diff: vi.fn(async () => ({
        data: [{ file: "a.ts", status: "modified", additions: 1, deletions: 1, patch: "x" }],
      })),
    },
    file: {
      list: vi.fn(async () => ({ data: [{ path: "a.ts", type: "file" }] })),
      find: vi.fn(async () => ({ data: [{ path: "b.ts", type: "file" }] })),
      read: vi.fn(async () => new TextEncoder().encode("contenido")),
    },
    usage: {
      limits: vi.fn(async () => ({
        data: {
          go: {
            rolling: { percent: 10, resetsAt: 5 },
            weekly: null,
            monthly: null,
          },
          budgets: [],
        },
      })),
    },
    permission: {
      list: vi.fn(async () => ({
        data: [{ id: "perm-1", sessionID: "s1", action: "bash", resources: ["ls"] }],
      })),
      reply: vi.fn(async () => "permission-reply"),
    },
    mcp: {
      list: vi.fn(async () => ({
        data: [{ name: "server", status: { status: "connected" } }],
      })),
      add: vi.fn(async () => "mcp-add"),
      remove: vi.fn(async () => "mcp-remove"),
    },
    location: { reload: vi.fn(async () => "location-reload") },
    event: {
      subscribe: vi.fn(async function* () {
        yield { type: "permission.asked", data: { id: "p1", sessionID: "s1", action: "bash" } };
      }),
    },
  };
  return sdk;
}

sdkRef.current = makeSdk();
let sdk = sdkRef.current as ReturnType<typeof makeSdk>;
let gateway = createChatGateway(server);

beforeEach(() => {
  sdk = makeSdk();
  sdkRef.current = sdk;
  makeMock.mockReset();
  gateway = createChatGateway(server);
});

describe("createChatGateway — configuración del SDK", () => {
  test("configura baseUrl, auth básica y fetch con caché ETag", () => {
    expect(makeMock).toHaveBeenCalledTimes(1);
    const config = makeMock.mock.calls[0]?.[0] as {
      baseUrl: string;
      headers: { authorization: string };
      fetch: unknown;
    };
    expect(config.baseUrl).toBe(server.baseUrl);
    expect(config.headers.authorization).toBe(`Basic ${btoa("opencode:secreto")}`);
    expect(typeof config.fetch).toBe("function");
  });
});

describe("createChatGateway — sesión", () => {
  test("crea, actualiza y elimina delegando en el SDK", async () => {
    await expect(
      gateway.session.create({
        location: { directory: "/tmp/demo" },
        title: "T",
        parentID: "s-parent",
        metadata: { "opentemplates.delegation": { id: "del-1" } },
      }),
    ).resolves.toEqual({
      id: "s-new",
      input: {
        location: { directory: "/tmp/demo" },
        title: "T",
        parentID: "s-parent",
        metadata: { "opentemplates.delegation": { id: "del-1" } },
      },
    });
    expect(sdk.session.create).toHaveBeenCalledWith({
      location: { directory: "/tmp/demo" },
      title: "T",
      parentID: "s-parent",
      metadata: { "opentemplates.delegation": { id: "del-1" } },
    });
    await expect(gateway.session.command({ sessionID: "s1", name: "x", text: "y" })).resolves.toBe(
      "command-ok",
    );
    await expect(gateway.session.interrupt({ sessionID: "s1" })).resolves.toBe("interrupt-ok");
    await expect(
      gateway.session.switchModel({ sessionID: "s1", model: { providerID: "p", id: "m" } }),
    ).resolves.toBe("model-ok");
    await expect(gateway.session.switchAgent({ sessionID: "s1", agent: "build" })).resolves.toBe(
      "agent-ok",
    );
    await expect(gateway.session.update({ sessionID: "s1", title: "Nuevo" })).resolves.toBe(
      "update-ok",
    );
    await expect(gateway.session.remove({ sessionID: "s1" })).resolves.toBe("remove-ok");
    await expect(gateway.session.fork({ sessionID: "s1", before: "m1" })).resolves.toEqual({
      id: "fork-id",
    });
  });

  test("session.get estrecha tokens, estado, metadata y revert; tolera campos ausentes", async () => {
    await expect(gateway.session.get({ sessionID: "s1" })).resolves.toEqual({
      projectID: "p1",
      cost: 0.5,
      tokens: { input: 10, output: 4 },
      outcome: "succeeded",
      idle: true,
      agent: "build",
      metadata: { perfil: "x" },
      revertMessageID: "msg-1",
    });

    sdk.session.get.mockResolvedValueOnce({ revert: { messageID: 123 } } as never);
    await expect(gateway.session.get({ sessionID: "s2" })).resolves.toEqual({
      projectID: undefined,
      cost: undefined,
      tokens: { input: 0, output: 0 },
      outcome: null,
      idle: false,
      agent: null,
      metadata: null,
      revertMessageID: null,
    });
  });

  test("session.diff, stats y prompt mapean payloads del servidor", async () => {
    await expect(gateway.session.diff({ sessionID: "s1" })).resolves.toEqual({
      data: [{ file: "a.ts", additions: 2, deletions: 1, status: "modified", patch: "@@" }],
    });
    await expect(gateway.session.stats({ timezone: "UTC", tools: "none" })).resolves.toEqual({
      data: expect.objectContaining({
        range: { from: 1, to: 2 },
        sessions: 3,
        prompts: 4,
        cost: 0.25,
      }),
    });
    await expect(
      gateway.session.prompt({ sessionID: "s1", text: "hola", delivery: "queue" }),
    ).resolves.toEqual({ id: "i1", text: "hola", delivery: "queue" });
    expect(sdk.session.prompt).toHaveBeenCalledWith({
      sessionID: "s1",
      text: "hola",
      delivery: "queue",
    });
  });

  test("export pide siempre crudo al servidor y sanea en dominio salvo sanitize=false", async () => {
    const sanitized = await gateway.session.export({ sessionID: "s1" });
    expect(sdk.session.export).toHaveBeenCalledWith({ sessionID: "s1", sanitize: false });
    expect(sanitized.info.title).toBe(`Sesión ${REDACTED_PATH}`);
    expect(sanitized.info.location).toEqual({ directory: REDACTED_PATH });
    expect(sanitized.messages[0]).toMatchObject({
      id: "m1",
      type: "user",
      authorization: REDACTED_SECRET,
    });
    expect(sanitized.messages[0]?.text).toContain(REDACTED_SECRET);
    expect(sanitized.messages[0]?.text).not.toContain("sk-abcdefghij");

    const raw = await gateway.session.export({ sessionID: "s1", sanitize: false });
    expect(raw.info.location).toEqual({ directory: "/home/ana/project" });
    expect(raw.messages[0]?.authorization).toBe("Bearer token");
  });

  test("import devuelve solo el id y mantiene el contrato de entrada", async () => {
    const input = {
      info: { id: "s-new", title: "Importada" },
      messages: [],
      location: { directory: "/tmp/demo" },
    };
    await expect(gateway.session.import(input)).resolves.toEqual({ id: "imported-id" });
    expect(sdk.session.import).toHaveBeenCalledWith(input);
  });

  test("revert delega stage/clear/commit y estrecha el resultado de stage", async () => {
    await expect(
      gateway.session.revert.stage({ sessionID: "s1", messageID: "m1", files: false }),
    ).resolves.toEqual({ messageID: "m1" });
    await gateway.session.revert.clear({ sessionID: "s1" });
    await gateway.session.revert.commit({ sessionID: "s1" });
    expect(sdk.session.revert.stage).toHaveBeenCalledWith({
      sessionID: "s1",
      messageID: "m1",
      files: false,
    });
    expect(sdk.session.revert.clear).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(sdk.session.revert.commit).toHaveBeenCalledWith({ sessionID: "s1" });
  });

  test("list mapea solo campos de resumen de sesión", async () => {
    await expect(gateway.session.list({ directory: "/tmp/demo" })).resolves.toEqual({
      data: [
        {
          id: "s1",
          title: "Uno",
          cost: 1,
          tokens: { input: 2, output: 3 },
          time: { created: 10, updated: 20, archived: undefined },
          archived: false,
          metadata: undefined,
        },
      ],
    });
  });

  test("contextUsage y contextRaw toleran fallos y mapean cuando responden", async () => {
    await expect(gateway.session.contextUsage({ sessionID: "s1" })).resolves.toEqual(
      expect.objectContaining({ sessionID: "s1", throughSeq: 5 }),
    );
    await expect(gateway.session.contextRaw({ sessionID: "s1" })).resolves.toEqual(
      expect.objectContaining({ sessionID: "s1", measuredPrompt: 100 }),
    );

    sdk.experimental.session.contextUsage.mockRejectedValueOnce(new Error("404"));
    sdk.experimental.session.contextRaw.mockRejectedValueOnce(new Error("404"));
    await expect(gateway.session.contextUsage({ sessionID: "s1" })).resolves.toBeNull();
    await expect(gateway.session.contextRaw({ sessionID: "s1" })).resolves.toBeNull();
  });

  test("log reenvía query sin signal y cancela si el signal ya está abortado", async () => {
    const lines = [];
    for await (const line of gateway.session.log({ sessionID: "s1", follow: true })) {
      lines.push(line);
    }
    expect(sdk.experimental.session.log).toHaveBeenCalledWith(
      { sessionID: "s1", follow: true },
      undefined,
    );
    expect(lines.map((line) => line.type)).toEqual(["session.execution.started"]);

    const controller = new AbortController();
    controller.abort();
    const aborted = [];
    for await (const line of gateway.session.log({
      sessionID: "s1",
      follow: true,
      signal: controller.signal,
    })) {
      aborted.push(line);
    }
    expect(aborted).toEqual([]);
  });

  test("inbox lista, actualiza y cancela con los argumentos del contrato", async () => {
    await expect(gateway.inbox.list({ sessionID: "s1" })).resolves.toEqual([
      { id: "in-1", text: "pendiente", delivery: "steer" },
    ]);
    await gateway.inbox.update({ sessionID: "s1", inboxID: "in-1", delivery: "queue" });
    await gateway.inbox.cancel({ sessionID: "s1", inboxID: "in-1" });
    expect(sdk.session.inbox.update).toHaveBeenCalledWith({
      sessionID: "s1",
      inboxID: "in-1",
      delivery: "queue",
    });
    expect(sdk.session.inbox.cancel).toHaveBeenCalledWith({ sessionID: "s1", inboxID: "in-1" });
  });
});

describe("createChatGateway — mensajes, proyecto, worktree y catálogos", () => {
  test("message.list mapea mensajes y conserva el cursor", async () => {
    const page = await gateway.message.list({ sessionID: "s1" });
    expect(page.cursor).toEqual({ previous: null, next: "c2" });
    expect(page.data).toHaveLength(1);
    expect(page.data[0]).toMatchObject({ id: "m1", type: "user", text: "hola" });
  });

  test("project y worktree mapean a las formas del dominio", async () => {
    await expect(gateway.project.list()).resolves.toEqual({
      data: [{ id: "p1", canonical: "/tmp/demo" }],
    });
    await expect(gateway.worktree.list({ projectID: "p1" })).resolves.toEqual({
      data: [{ directory: "/tmp/wt" }],
    });
    await expect(gateway.worktree.create({ projectID: "p1", name: "nueva" })).resolves.toEqual({
      directory: "/tmp/wt/new",
    });
    await gateway.worktree.remove({ projectID: "p1", directory: "/tmp/wt", force: false });
  });

  test("modelos, agentes, comandos y skills se estrechan en la frontera", async () => {
    const models = await gateway.model.list({ location: { directory: "/tmp/demo" } });
    expect(models.data[0]).toMatchObject({ providerID: "anthropic", id: "claude", name: "Claude" });
    await expect(gateway.model.default({ location: { directory: "/tmp/demo" } })).resolves.toEqual({
      data: { providerID: "anthropic", id: "claude" },
    });
    await expect(gateway.agent.list({ location: { directory: "/tmp/demo" } })).resolves.toEqual({
      data: [{ id: "build", name: "Build" }],
    });
    await expect(gateway.command.list({ location: { directory: "/tmp/demo" } })).resolves.toEqual({
      data: [{ name: "review", description: "Revisa" }],
    });
    await expect(gateway.skill.list({ location: { directory: "/tmp/demo" } })).resolves.toEqual({
      data: [{ id: "s1", name: "Skill", description: "Hace algo" }],
    });
  });
});

describe("createChatGateway — vcs, ficheros, assets y uso", () => {
  test("vcs y file list/find/read mapean al modelo de cambios y árbol", async () => {
    const location = { directory: "/tmp/demo" };
    await expect(gateway.vcs.get({ location })).resolves.toEqual({
      data: { branch: { current: "main" } },
    });
    await expect(gateway.vcs.status({ location })).resolves.toEqual({
      data: [{ file: "a.ts", additions: 1, deletions: 0, status: "added" }],
    });
    await expect(gateway.vcs.diff({ location, mode: "working" })).resolves.toEqual({
      data: [{ file: "a.ts", additions: 1, deletions: 1, status: "modified", patch: "x" }],
    });
    await expect(gateway.file.list({ location, path: "" })).resolves.toEqual({
      data: [{ path: "a.ts", type: "file" }],
    });
    await expect(gateway.file.find({ location, query: "b" })).resolves.toEqual({
      data: [{ path: "b.ts", type: "file" }],
    });
    await expect(gateway.file.read({ location, path: "a.ts" })).resolves.toEqual({
      data: { kind: "text", text: "contenido", bytes: 9, truncated: false },
    });
  });

  test("assets listan con cursor y descargan contenido por blobID", async () => {
    const page = await gateway.asset.list({ sessionID: "s1" });
    expect(page.nextCursor).toBe("c2");
    expect(page.data[0]).toMatchObject({ id: "asset-1", type: "image", blobID: "blob-1" });
    await expect(gateway.asset.content({ blobID: "blob-1" })).resolves.toEqual(
      new Uint8Array([1, 2, 3]),
    );
  });

  test("usage.limits estrecha el payload", async () => {
    await expect(gateway.usage.limits()).resolves.toEqual({
      data: expect.objectContaining({
        go: expect.objectContaining({
          rolling: { percent: 10, resetsAt: 5 },
          weekly: null,
          monthly: null,
        }),
      }),
    });
  });
});

describe("createChatGateway — permisos, formularios, mcp, generate, location y eventos", () => {
  test("permission list/reply y form list/reply/cancel", async () => {
    await expect(gateway.permission.list({ sessionID: "s1" })).resolves.toEqual({
      data: [
        {
          id: "perm-1",
          sessionID: "s1",
          action: "bash",
          resources: ["ls"],
          save: [],
          message: undefined,
          metadata: undefined,
          source: undefined,
        },
      ],
    });
    await gateway.permission.reply({
      sessionID: "s1",
      requestID: "perm-1",
      decision: "once",
    });
    expect(sdk.permission.reply).toHaveBeenCalledWith({
      sessionID: "s1",
      requestID: "perm-1",
      decision: "once",
    });
    await expect(gateway.form.list({ sessionID: "s1" })).resolves.toEqual({
      data: [
        {
          id: "f1",
          sessionID: "s1",
          title: "Pregunta",
          fields: [],
          metadata: undefined,
        },
      ],
    });
    await gateway.form.reply({
      sessionID: "s1",
      formID: "f1",
      answer: { f1: "valor" },
    });
    await gateway.form.cancel({ sessionID: "s1", formID: "f1", message: "cancelado" });
    expect(sdk.session.form.reply).toHaveBeenCalledWith({
      sessionID: "s1",
      formID: "f1",
      answer: { f1: "valor" },
    });
  });

  test("mcp lista, añade, quita y conecta/desconecta en caliente", async () => {
    await expect(gateway.mcp.list({ location: { directory: "/tmp/demo" } })).resolves.toEqual({
      data: [{ name: "server", state: "connected", error: undefined, title: undefined }],
    });
    const input = {
      server: "server",
      config: { type: "local", command: ["x"] },
      location: { directory: "/tmp/demo" },
    };
    await gateway.mcp.add(input);
    await gateway.mcp.remove({ server: "server", location: input.location });
    await gateway.mcp.connect({ server: "server", location: input.location });
    await gateway.mcp.disconnect({ server: "server", location: input.location });
    expect(sdk.mcp.add).toHaveBeenCalledWith(input);
    expect(sdk.experimental.mcp.connect).toHaveBeenCalledWith({
      server: "server",
      location: input.location,
    });
    expect(sdk.experimental.mcp.disconnect).toHaveBeenCalledWith({
      server: "server",
      location: input.location,
    });
  });

  test("generate decisions/text, location.reload y eventos estrechados", async () => {
    await expect(
      gateway.generate.decisions({
        model: { providerID: "opencode", id: "jev" },
        input: [{ type: "text", text: "evalúa" }],
        questions: [
          {
            type: "choice",
            name: "goal_state",
            instructions: "Evalúa",
            choices: [{ value: "continue", description: "Seguir" }],
          },
        ],
      }),
    ).resolves.toEqual({
      data: expect.objectContaining({ verdict: "done", confidence: null, error: null }),
    });
    await expect(gateway.generate.text({ prompt: "resume" })).resolves.toEqual({
      text: "resumen",
    });
    await expect(gateway.location.reload()).resolves.toBe("location-reload");

    const events = [];
    for await (const event of gateway.event.subscribe()) events.push(event);
    expect(events[0]).toMatchObject({
      type: "permission.asked",
      permission: { id: "p1", sessionID: "s1", action: "bash" },
    });
  });
});
