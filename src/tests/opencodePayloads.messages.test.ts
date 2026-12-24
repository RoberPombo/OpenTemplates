// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  toQueuedMessage,
  toQueuedMessages,
  toRawSessionSummaries,
  toServerEvent,
  toSessionAsset,
  toSessionAssetList,
  toSessionMessages,
  toSessionRevert,
  toSessionTransfer,
} from "../data/opencodePayloads";
import { toChatMessages } from "../domain/chat/messages";
import { toSessionUsage } from "../domain/chat/usage";
// Caracterización del estrechado de payloads en la frontera con opencode.

describe("toSessionMessages", () => {
  test("mapea mensajes de usuario y asistente con contenido, modelo y consumo", () => {
    const messages = toSessionMessages([
      { type: "user", id: "u1", text: "hola", time: { created: 1 } },
      {
        type: "assistant",
        id: "a1",
        time: { created: 2, completed: 30 },
        model: { providerID: "anthropic", id: "claude" },
        agent: "build",
        cost: 0.02,
        tokens: { input: 10, output: 5, cache: { read: 3, write: 2 } },
        content: [
          { type: "text", text: "respuesta" },
          {
            type: "tool",
            id: "t1",
            name: "bash",
            state: { status: "completed", input: { command: "ls" } },
          },
        ],
      },
    ]);

    expect(messages[0]).toMatchObject({
      type: "user",
      id: "u1",
      text: "hola",
      time: { created: 1, completed: undefined },
    });
    expect(messages[1]).toMatchObject({
      type: "assistant",
      id: "a1",
      model: { providerID: "anthropic", id: "claude" },
      agent: "build",
      cost: 0.02,
      tokens: { input: 10, output: 5, cache: { read: 3, write: 2 } },
    });
    expect(messages[1]?.content?.[1]?.state?.input).toEqual({ command: "ls" });

    // El mapeo de dominio produce el mismo resultado que antes del estrechado.
    expect(toChatMessages(messages)).toMatchObject([
      { id: "u1", role: "user", text: "hola", created: 1 },
      {
        id: "a1",
        role: "assistant",
        text: "respuesta",
        model: { providerID: "anthropic", id: "claude" },
        agent: "build",
        completed: 30,
      },
    ]);
    expect(toSessionUsage(messages, { cost: 0.5 })).toMatchObject({
      cost: 0.5,
      input: 10,
      output: 5,
      cacheRead: 3,
      cacheWrite: 2,
    });
  });

  test("descarta mensajes sin id y tolera contenido incompleto", () => {
    expect(toSessionMessages([null, { type: "user" }, { id: "a1", content: "texto" }])).toEqual([
      expect.objectContaining({ id: "a1", content: [] }),
    ]);
    expect(toSessionMessages(undefined)).toEqual([]);
  });
});

describe("toSessionTransfer", () => {
  test("conserva info y mensajes con id y tipo", () => {
    expect(
      toSessionTransfer({
        info: { id: "ses_1", title: "Hola", location: { directory: "/tmp/demo" }, cost: 1 },
        messages: [
          { id: "msg_1", type: "user", text: "hola" },
          { id: "msg_2", type: "assistant", content: [] },
        ],
      }),
    ).toEqual({
      info: { id: "ses_1", title: "Hola", location: { directory: "/tmp/demo" }, cost: 1 },
      messages: [
        { id: "msg_1", type: "user", text: "hola" },
        { id: "msg_2", type: "assistant", content: [] },
      ],
    });
  });

  test("descarta mensajes sin id o tipo y tolera un payload vacío", () => {
    expect(
      toSessionTransfer({
        info: { id: "ses_1" },
        messages: [{ type: "user" }, { id: "msg_2" }, "basura"],
      }).messages,
    ).toEqual([]);
    expect(toSessionTransfer(null)).toEqual({
      info: { id: "", title: undefined, location: undefined },
      messages: [],
    });
  });
});

describe("toRawSessionSummaries", () => {
  test("conserva el estado archivado de `time.archived` o `archived`", () => {
    const [a, b, c] = toRawSessionSummaries([
      { id: "s1", title: "Activa", time: { created: 1, updated: 2 } },
      { id: "s2", title: "Archivada", time: { created: 1, updated: 2, archived: 5 } },
      { id: "s3", title: "Archivada", archived: true, time: { created: 1, updated: 2 } },
    ]);
    expect(a?.archived).toBe(false);
    expect(b?.archived).toBe(true);
    expect(c?.archived).toBe(true);
    expect(b?.time?.archived).toBe(5);
  });

  test("conserva la metadata opaca de la sesión", () => {
    const metadata = { "opentemplates.profile": { id: "backend", name: "Backend" } };
    const [session] = toRawSessionSummaries([{ id: "s1", title: "Chat", metadata }]);
    expect(session?.metadata).toEqual(metadata);
  });
});

describe("assets de sesión (session.asset)", () => {
  const info = {
    id: "a1",
    sessionID: "s1",
    messageID: "m1",
    source: "tool",
    type: "image",
    mime: "image/png",
    name: "grafico.png",
    key: "tool:image",
    blobID: "blob-1",
    bytes: 2048,
    size: { width: 640, height: 480 },
    time: { created: 100, updated: 200 },
  };

  test("mapea data, cursor.next y counts; descarta entradas inválidas", () => {
    const page = toSessionAssetList({
      data: [
        info,
        { id: "sin-sesion", type: "image" },
        { id: "tipo-raro", sessionID: "s1", type: "holograma" },
        { id: "d1", sessionID: "s1", type: "document", mime: "text/plain", text: "hola" },
      ],
      cursor: { next: "  c2  " },
      counts: { image: 3, video: 0, audio: 1, document: 2 },
    });
    expect(page.nextCursor).toBe("c2");
    expect(page.counts).toEqual({ image: 3, video: 0, audio: 1, document: 2 });
    expect(page.data).toHaveLength(2);
    expect(page.data[0]).toMatchObject({
      id: "a1",
      sessionID: "s1",
      type: "image",
      mime: "image/png",
      name: "grafico.png",
      blobID: "blob-1",
      bytes: 2048,
      width: 640,
      height: 480,
      created: 100,
      updated: 200,
    });
    expect(page.data[1]).toMatchObject({
      id: "d1",
      source: "tool",
      type: "document",
      blobID: null,
      text: "hola",
      created: 0,
    });
  });

  test("un payload inválido o sin cursor/counts devuelve una página vacía tolerante", () => {
    expect(toSessionAssetList(null)).toEqual({ data: [], nextCursor: null, counts: null });
    expect(toSessionAssetList({ data: "no-es-lista" })).toEqual({
      data: [],
      nextCursor: null,
      counts: null,
    });
    expect(toSessionAssetList({ data: [info], cursor: { next: "" } })).toMatchObject({
      nextCursor: null,
      counts: null,
    });
    expect(toSessionAsset(null)).toBeNull();
    expect(
      toSessionAsset({ id: "x", sessionID: "s1", type: "video", source: "generated" }),
    ).toMatchObject({ type: "video", source: "generated", mime: "application/octet-stream" });
  });

  test("toServerEvent adjunta el asset estrechado en added/updated y el id en removed", () => {
    const added = toServerEvent({
      type: "session.asset.added",
      data: { sessionID: "s1", asset: info },
    });
    expect(added.sessionAsset).toMatchObject({
      action: "added",
      asset: { id: "a1", type: "image", blobID: "blob-1" },
    });

    const updated = toServerEvent({
      type: "session.asset.updated",
      data: { sessionID: "s1", asset: { ...info, name: "otro.png" } },
    });
    expect(updated.sessionAsset?.action).toBe("updated");
    expect(updated.sessionAsset?.asset.name).toBe("otro.png");

    const removed = toServerEvent({
      type: "session.asset.removed",
      data: { sessionID: "s1", assetID: "a1" },
    });
    expect(removed.sessionAssetRemoved).toEqual({ sessionID: "s1", assetID: "a1" });

    expect(
      toServerEvent({ type: "session.asset.added", data: { asset: null } }).sessionAsset,
    ).toBeUndefined();
    expect(
      toServerEvent({ type: "session.asset.removed", data: { sessionID: "s1" } })
        .sessionAssetRemoved,
    ).toBeUndefined();
  });
});

describe("toQueuedMessages y eventos de session.inbox", () => {
  const item = {
    id: "msg_1",
    sessionID: "s1",
    type: "user",
    delivery: "steer",
    payload: { text: "sigue con esto" },
    time: { created: 10 },
  };

  test("mapea los pendientes de usuario y descarta lo inválido", () => {
    expect(
      toQueuedMessages([
        item,
        { ...item, id: "msg_2", delivery: "queue", payload: { text: "en cola" } },
        { ...item, id: "msg_3", type: "compaction", payload: {} },
        { ...item, id: "msg_4", delivery: "otra" },
        { ...item, id: "msg_5", payload: { text: "   " } },
        { ...item, id: undefined },
        null,
      ]),
    ).toEqual([
      { id: "msg_1", text: "sigue con esto", delivery: "steer" },
      { id: "msg_2", text: "en cola", delivery: "queue" },
    ]);

    expect(toQueuedMessage({ ...item, type: "synthetic" })).toBeNull();
    expect(toQueuedMessage(null)).toBeNull();
    expect(toQueuedMessages(null)).toEqual([]);
  });

  test("recibe el item de enqueued con el inboxID del evento", () => {
    const event = toServerEvent({
      type: "session.inbox.enqueued",
      data: {
        sessionID: "s1",
        inboxID: "msg_9",
        item: {
          type: "user",
          delivery: "steer",
          payload: { text: "mensaje" },
        },
      },
    });
    expect(event.inboxEnqueued).toEqual({
      sessionID: "s1",
      item: { id: "msg_9", text: "mensaje", delivery: "steer" },
    });

    expect(
      toServerEvent({
        type: "session.inbox.enqueued",
        data: { sessionID: "s1", inboxID: "msg_9", item: { type: "user" } },
      }).inboxEnqueued,
    ).toBeUndefined();
  });

  test("delivered, cancelled y delivery.changed se estrechan con sessionID", () => {
    const delivered = toServerEvent({
      type: "session.inbox.delivered",
      data: { sessionID: "s1", inboxID: "msg_9" },
    });
    expect(delivered.inboxRemoved).toEqual({ sessionID: "s1", id: "msg_9" });

    const cancelled = toServerEvent({
      type: "session.inbox.cancelled",
      data: { sessionID: "s1", inboxID: "msg_9" },
    });
    expect(cancelled.inboxRemoved).toEqual({ sessionID: "s1", id: "msg_9" });

    const changed = toServerEvent({
      type: "session.inbox.delivery.changed",
      data: { sessionID: "s1", inboxID: "msg_9", delivery: "queue" },
    });
    expect(changed.inboxDelivery).toEqual({
      sessionID: "s1",
      id: "msg_9",
      delivery: "queue",
    });

    expect(
      toServerEvent({ type: "session.inbox.delivered", data: { sessionID: "s1" } }).inboxRemoved,
    ).toBeUndefined();
    expect(
      toServerEvent({
        type: "session.inbox.delivery.changed",
        data: { sessionID: "s1", inboxID: "msg_9", delivery: "otra" },
      }).inboxDelivery,
    ).toBeUndefined();
  });
});

describe("revert de conversación", () => {
  test("toSessionRevert acepta el revert directo o anidado y descarta inválidos", () => {
    expect(toSessionRevert({ messageID: "u1", files: [] })).toEqual({ messageID: "u1" });
    expect(toSessionRevert({ data: { messageID: "u2" } })).toEqual({ messageID: "u2" });
    expect(toSessionRevert({ revert: { messageID: "u3" } })).toEqual({ messageID: "u3" });
    expect(toSessionRevert(null)).toBeNull();
    expect(toSessionRevert({ messageID: "" })).toBeNull();
  });

  test("toServerEvent estrecha staged, cleared y committed", () => {
    const staged = toServerEvent({
      type: "session.revert.staged",
      data: { sessionID: "s1", revert: { messageID: "u1" } },
    });
    expect(staged.revertStaged).toEqual({ sessionID: "s1", messageID: "u1" });

    const cleared = toServerEvent({
      type: "session.revert.cleared",
      data: { sessionID: "s1" },
    });
    expect(cleared.revertCleared).toEqual({ sessionID: "s1" });

    const committed = toServerEvent({
      type: "session.revert.committed",
      data: { sessionID: "s1", to: "u1" },
    });
    expect(committed.revertCommitted).toEqual({ sessionID: "s1", to: "u1" });

    expect(
      toServerEvent({ type: "session.revert.staged", data: { sessionID: "s1" } }).revertStaged,
    ).toBeUndefined();
    expect(
      toServerEvent({ type: "session.revert.cleared", data: {} }).revertCleared,
    ).toBeUndefined();
    expect(
      toServerEvent({ type: "session.revert.committed", data: {} }).revertCommitted,
    ).toBeUndefined();
  });
});
