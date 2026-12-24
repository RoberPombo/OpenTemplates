// @vitest-environment node
import { beforeEach, describe, expect, test, vi } from "vitest";
import type { SessionLogLine } from "../domain/chat/logs";

const { makeMock, logMock } = vi.hoisted(() => ({
  makeMock: vi.fn(),
  logMock: vi.fn(),
}));

vi.mock("@opencode/client", () => ({
  OpenCode: { make: makeMock },
}));

import { createChatGateway } from "../data/OpencodeChatGateway";
import type { ServerInfo } from "../types";

const server: ServerInfo = {
  workspaceId: "w1",
  baseUrl: "http://127.0.0.1:4096",
  password: "secreto",
  port: 4096,
  pid: 42,
};

function gateway() {
  makeMock.mockReturnValue({ experimental: { session: { log: logMock } } });
  return createChatGateway(server);
}

async function collect(iterable: AsyncIterable<SessionLogLine>) {
  const lines: SessionLogLine[] = [];
  for await (const line of iterable) lines.push(line);
  return lines;
}

beforeEach(() => {
  logMock.mockReset();
  makeMock.mockReset();
});

describe("OpencodeChatGateway — session.log", () => {
  test("abre el stream con follow, reenvía after y estrecha cada elemento", async () => {
    const signal = new AbortController().signal;
    logMock.mockImplementation(async function* () {
      yield {
        id: "evt_1",
        created: 1000,
        type: "session.execution.started",
        durable: { aggregateID: "ses_1", seq: 4, version: 1 },
        data: { sessionID: "ses_1" },
      };
      yield { type: "log.synced", aggregateID: "ses_1", seq: 4 };
      yield { type: "evento.desconocido", created: 2000, data: {} };
      yield { foo: "sin tipo" };
    });

    const lines = await collect(
      gateway().session.log({ sessionID: "ses_1", after: 3, follow: true, signal }),
    );

    expect(logMock).toHaveBeenCalledWith(
      { sessionID: "ses_1", after: 3, follow: true },
      { signal },
    );
    expect(lines.map((line) => line.type)).toEqual([
      "session.execution.started",
      "log.synced",
      "evento.desconocido",
    ]);
    expect(lines[0]).toMatchObject({ level: "info", seq: 4, message: "Ejecución iniciada" });
    expect(lines[2]).toMatchObject({ level: "info", message: "evento.desconocido" });
  });

  test("al abortar deja de entregar elementos y no propaga el AbortError", async () => {
    const controller = new AbortController();
    logMock.mockImplementation(async function* () {
      yield { id: "evt_1", created: 1000, type: "session.execution.started" };
      yield { id: "evt_2", created: 2000, type: "session.execution.succeeded" };
    });

    const stream = gateway().session.log({
      sessionID: "ses_1",
      follow: true,
      signal: controller.signal,
    });
    const iterator = stream[Symbol.asyncIterator]();
    const first = await iterator.next();
    expect(first.value?.id).toBe("evt_1");

    controller.abort();
    const next = await iterator.next();
    expect(next.done).toBe(true);
  });

  test("abortar con el stream en curso termina sin error", async () => {
    const controller = new AbortController();
    logMock.mockImplementation(async function* () {
      yield { id: "evt_1", created: 1000, type: "session.execution.started" };
      controller.abort();
      throw new Error("abortado");
    });

    const lines = await collect(
      gateway().session.log({ sessionID: "ses_1", follow: true, signal: controller.signal }),
    );
    expect(lines.map((line) => line.id)).toEqual(["evt_1"]);
  });

  test("propaga errores reales del stream", async () => {
    logMock.mockImplementation(async function* () {
      yield { id: "evt_1", created: 1000, type: "session.execution.started" };
      throw new Error("servidor caído");
    });

    await expect(
      collect(gateway().session.log({ sessionID: "ses_1", follow: true })),
    ).rejects.toThrow("servidor caído");
  });
});
