import { describe, expect, test, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { useSessionLogs } from "../useSessionLogs";
import type { SessionLogLine } from "../../../domain/chat/logs";
import type { ChatServer, SessionLogStreamInput } from "../../../domain/repositories/ChatGateway";
import { makeFakeClient } from "../../../tests/fakes";

function logLine(id: string, overrides: Partial<SessionLogLine> = {}): SessionLogLine {
  return {
    id,
    type: "session.execution.started",
    level: "info",
    message: id,
    at: 1_700_000_000_000,
    seq: null,
    ...overrides,
  };
}

type ControlledStream = {
  iterable: AsyncIterable<SessionLogLine>;
  push: (line: SessionLogLine) => void;
  finish: () => void;
  fail: (error: unknown) => void;
  aborted: () => boolean;
};

function controlledStream(input: SessionLogStreamInput): ControlledStream {
  const queue: SessionLogLine[] = [];
  let notify: (() => void) | null = null;
  let finished = false;
  let failure: unknown;
  let aborted = input.signal?.aborted ?? false;
  input.signal?.addEventListener("abort", () => {
    aborted = true;
    finished = true;
    notify?.();
  });
  const iterable = (async function* () {
    for (;;) {
      if (failure) throw failure;
      if (queue.length > 0) {
        yield queue.shift() as SessionLogLine;
        continue;
      }
      if (finished) return;
      await new Promise<void>((resolve) => {
        notify = resolve;
      });
      notify = null;
    }
  })();
  return {
    iterable,
    push(line) {
      if (finished) return;
      queue.push(line);
      notify?.();
    },
    finish() {
      finished = true;
      notify?.();
    },
    fail(error) {
      failure = error;
      finished = true;
      notify?.();
    },
    aborted: () => aborted,
  };
}

function setup(
  options: {
    sessionId?: string | null;
    limit?: number;
    stream?: (input: SessionLogStreamInput) => AsyncIterable<SessionLogLine>;
  } = {},
) {
  const calls: SessionLogStreamInput[] = [];
  const streams: ControlledStream[] = [];
  const stream =
    options.stream ??
    ((input: SessionLogStreamInput) => {
      const controlled = controlledStream(input);
      streams.push(controlled);
      return controlled.iterable;
    });
  const { client } = makeFakeClient({
    sessionLogStream: (input) => {
      calls.push(input);
      return stream(input);
    },
  });
  const initialId = options.sessionId === undefined ? "s1" : options.sessionId;
  const view = renderHook(
    ({ id }: { id: string | null }) =>
      useSessionLogs({
        client: client as unknown as ChatServer,
        sessionId: id,
        limit: options.limit,
      }),
    { initialProps: { id: initialId } },
  );
  return { client, calls, streams, ...view };
}

describe("useSessionLogs", () => {
  test("abre el stream con follow y añade líneas en orden", async () => {
    const { calls, streams, result } = setup();
    await waitFor(() => expect(calls).toHaveLength(1));
    expect(calls[0]).toMatchObject({ sessionID: "s1", follow: true });
    expect(calls[0]?.signal).toBeInstanceOf(AbortSignal);

    act(() => {
      streams[0]?.push(logLine("a", { seq: 1 }));
      streams[0]?.push(logLine("b", { seq: 2 }));
    });

    await waitFor(() => expect(result.current.lines.map((line) => line.id)).toEqual(["a", "b"]));
    expect(result.current.status).toBe("streaming");
  });

  test("respeta el tope del ring buffer", async () => {
    const { streams, result } = setup({ limit: 2 });
    await waitFor(() => expect(streams).toHaveLength(1));

    act(() => {
      streams[0]?.push(logLine("a"));
      streams[0]?.push(logLine("b"));
      streams[0]?.push(logLine("c"));
    });

    await waitFor(() => expect(result.current.lines.map((line) => line.id)).toEqual(["b", "c"]));
  });

  test("pausar aborta el stream y seguir reconecta con after desde la última secuencia", async () => {
    const { calls, streams, result } = setup();
    await waitFor(() => expect(streams).toHaveLength(1));
    act(() => streams[0]?.push(logLine("a", { seq: 10 })));
    await waitFor(() => expect(result.current.lines).toHaveLength(1));

    act(() => result.current.pause());
    expect(result.current.status).toBe("paused");
    expect(result.current.paused).toBe(true);
    expect(streams[0]?.aborted()).toBe(true);
    expect(calls).toHaveLength(1);

    act(() => result.current.follow());
    await waitFor(() => expect(calls).toHaveLength(2));
    expect(calls[1]).toMatchObject({ sessionID: "s1", follow: true, after: 10 });
    expect(calls[1]?.signal?.aborted).toBe(false);
    expect(result.current.lines.map((line) => line.id)).toEqual(["a"]);

    act(() => streams[1]?.push(logLine("b", { seq: 11 })));
    await waitFor(() => expect(result.current.lines.map((line) => line.id)).toEqual(["a", "b"]));
  });

  test("al cambiar de sesión limpia el buffer y aborta el stream anterior", async () => {
    const { calls, streams, result, rerender } = setup();
    await waitFor(() => expect(streams).toHaveLength(1));
    act(() => streams[0]?.push(logLine("vieja")));
    await waitFor(() => expect(result.current.lines).toHaveLength(1));

    rerender({ id: "s2" });
    await waitFor(() => expect(calls).toHaveLength(2));
    expect(calls[1]).toMatchObject({ sessionID: "s2", follow: true });
    expect(calls[1]?.after).toBeUndefined();
    expect(streams[0]?.aborted()).toBe(true);
    expect(result.current.lines).toEqual([]);

    act(() => streams[1]?.push(logLine("nueva")));
    await waitFor(() => expect(result.current.lines.map((line) => line.id)).toEqual(["nueva"]));
  });

  test("un error se muestra legible y no reconecta solo; seguir reintenta a mano", async () => {
    const { calls, streams, result } = setup();
    await waitFor(() => expect(streams).toHaveLength(1));

    act(() => streams[0]?.fail(new Error("servidor caído")));
    await waitFor(() => expect(result.current.status).toBe("error"));
    expect(result.current.error).toBe("servidor caído");
    expect(calls).toHaveLength(1);

    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(calls).toHaveLength(1);

    act(() => result.current.follow());
    await waitFor(() => expect(calls).toHaveLength(2));
    expect(result.current.error).toBeNull();
  });

  test("un cierre natural no provoca reconexiones y desmontar aborta el stream", async () => {
    const { calls, streams, result, unmount } = setup();
    await waitFor(() => expect(streams).toHaveLength(1));
    act(() => streams[0]?.finish());
    await waitFor(() => expect(result.current.status).toBe("ended"));
    expect(calls).toHaveLength(1);

    unmount();
    expect(streams[0]?.aborted()).toBe(true);
  });

  test("desmontar con el stream abierto lo aborta", async () => {
    const { streams, unmount } = setup();
    await waitFor(() => expect(streams).toHaveLength(1));
    expect(streams[0]?.aborted()).toBe(false);
    unmount();
    expect(streams[0]?.aborted()).toBe(true);
  });

  test("sin sesión no abre el stream", async () => {
    const { client, result } = setup({ sessionId: null });
    expect(result.current.status).toBe("idle");
    expect(result.current.lines).toEqual([]);
    expect(vi.mocked((client as unknown as ChatServer).session.log)).not.toHaveBeenCalled();
  });
});
