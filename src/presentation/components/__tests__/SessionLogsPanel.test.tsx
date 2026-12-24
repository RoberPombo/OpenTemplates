import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { SessionLogsPanel } from "../SessionLogsPanel";
import type { SessionLogLine } from "../../../domain/chat/logs";
import type { ChatServer, SessionLogStreamInput } from "../../../domain/repositories/ChatGateway";
import { makeFakeClient } from "../../../tests/fakes";

function logLine(id: string, overrides: Partial<SessionLogLine> = {}): SessionLogLine {
  return {
    id,
    type: "session.execution.started",
    level: "info",
    message: id,
    at: new Date(2026, 11, 24, 9, 5, 7).getTime(),
    seq: null,
    ...overrides,
  };
}

function openStream(linesByCall: SessionLogLine[][]) {
  const calls: SessionLogStreamInput[] = [];
  const aborted: boolean[] = [];
  function stream(input: SessionLogStreamInput) {
    const index = calls.length;
    calls.push(input);
    aborted[index] = input.signal?.aborted ?? false;
    input.signal?.addEventListener("abort", () => {
      aborted[index] = true;
    });
    const lines = linesByCall[index] ?? [];
    return (async function* () {
      for (const line of lines) {
        if (input.signal?.aborted) return;
        yield line;
      }
      if (input.signal?.aborted) return;
      await new Promise<void>((resolve) => {
        input.signal?.addEventListener("abort", () => resolve(), { once: true });
      });
    })();
  }
  return { calls, aborted, stream };
}

function setup(
  sessionId: string | null = "s1",
  options: Parameters<typeof makeFakeClient>[0] = {},
) {
  const { client } = makeFakeClient(options);
  render(<SessionLogsPanel client={client as unknown as ChatServer} sessionId={sessionId} />);
  return { client };
}

describe("SessionLogsPanel", () => {
  test("sin sesión muestra el estado vacío y no abre el stream", () => {
    const { client } = setup(null);
    expect(
      screen.getByText("Sin sesión activa. Abre o crea una sesión para ver sus logs."),
    ).toBeInTheDocument();
    expect(screen.getByRole("button", { name: "Pausar" })).toBeDisabled();
    expect(vi.mocked((client as unknown as ChatServer).session.log)).not.toHaveBeenCalled();
  });

  test("pinta las líneas con hora, nivel y mensaje", async () => {
    setup("s1", {
      sessionLogs: {
        s1: [
          logLine("a", { message: "Ejecución iniciada", seq: 1 }),
          logLine("b", {
            type: "session.step.failed",
            level: "error",
            message: "Paso fallido: boom",
            seq: 2,
          }),
        ],
      },
    });

    expect(await screen.findByText("Ejecución iniciada")).toBeInTheDocument();
    expect(screen.getByText("Paso fallido: boom")).toBeInTheDocument();
    expect(screen.getAllByText("09:05:07")).toHaveLength(2);
    expect(screen.getByText("error")).toBeInTheDocument();
    await waitFor(() => expect(screen.getByText("Stream cerrado")).toBeInTheDocument());
    expect(screen.getByRole("button", { name: "Reconectar" })).toBeInTheDocument();
  });

  test("pausar aborta el stream y seguir reconecta con after", async () => {
    const user = userEvent.setup();
    const source = openStream([[logLine("a", { seq: 5 })]]);
    const { client } = setup("s1", { sessionLogStream: source.stream });

    expect(await screen.findByText("a")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Pausar" }));

    expect(await screen.findByRole("button", { name: "Seguir" })).toBeInTheDocument();
    expect(screen.getByText("En pausa")).toBeInTheDocument();
    expect(source.aborted[0]).toBe(true);

    await user.click(screen.getByRole("button", { name: "Seguir" }));
    await waitFor(() => expect(source.calls).toHaveLength(2));
    expect(source.calls[1]).toMatchObject({ sessionID: "s1", follow: true, after: 5 });
    expect(screen.getByRole("button", { name: "Pausar" })).toBeInTheDocument();
    expect(vi.mocked((client as unknown as ChatServer).session.log)).toHaveBeenCalledTimes(2);
  });

  test("un error se muestra legible y no reconecta solo", async () => {
    const user = userEvent.setup();
    const calls: SessionLogStreamInput[] = [];
    const { client } = setup("s1", {
      sessionLogStream: (input) => {
        calls.push(input);
        return {
          [Symbol.asyncIterator]() {
            return {
              next: async () => {
                throw new Error("sin conexión con el servidor");
              },
            };
          },
        };
      },
    });

    expect(await screen.findByRole("alert")).toHaveTextContent("sin conexión con el servidor");
    expect(screen.getByRole("button", { name: "Reconectar" })).toBeInTheDocument();
    expect(screen.getByText("No se pudieron cargar los logs.")).toBeInTheDocument();
    expect(calls).toHaveLength(1);

    await new Promise((resolve) => setTimeout(resolve, 20));
    expect(calls).toHaveLength(1);

    await user.click(screen.getByRole("button", { name: "Reconectar" }));
    await waitFor(() => expect(calls).toHaveLength(2));
    expect(vi.mocked((client as unknown as ChatServer).session.log)).toHaveBeenCalledTimes(2);
  });
});
