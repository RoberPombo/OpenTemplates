import { describe, expect, test } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { useChatRevert } from "../useChatRevert";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import { makeFakeClient, type FakeClientOptions } from "../../../tests/fakes";

function setup(options: FakeClientOptions = {}, sessionId: string | null = "s1") {
  const { client } = makeFakeClient(options);
  const view = renderHook(
    ({ id }: { id: string | null }) =>
      useChatRevert({ client: client as unknown as ChatServer, sessionId: id }),
    { initialProps: { id: sessionId } },
  );
  return { client, ...view };
}

describe("useChatRevert", () => {
  test("carga el corte que el servidor ya tuviera marcado", async () => {
    const { client, result } = setup({ revertMessageID: "u2" });
    await waitFor(() => expect(result.current.revertMessageID).toBe("u2"));
    expect(client.session.get).toHaveBeenCalledWith({ sessionID: "s1" });
  });

  test("sin corte marcado o con session.get nulo queda sin rebobinar", async () => {
    const { result } = setup();
    await waitFor(() => expect(result.current.revertMessageID).toBeNull());
  });

  test("al cambiar de sesión limpia el corte y consulta la nueva", async () => {
    const { client, result, rerender } = setup({ revertMessageID: "u2" });
    await waitFor(() => expect(result.current.revertMessageID).toBe("u2"));

    rerender({ id: null });
    expect(result.current.revertMessageID).toBeNull();

    rerender({ id: "s2" });
    await waitFor(() => expect(client.session.get).toHaveBeenCalledWith({ sessionID: "s2" }));
  });

  test("stage envía files:false y fija el corte devuelto", async () => {
    const { client, result } = setup();
    await waitFor(() => expect(result.current.revertMessageID).toBeNull());

    await act(async () => {
      expect(await result.current.stageRevert("u1")).toBe(true);
    });
    expect(client.session.revert.stage).toHaveBeenCalledWith({
      sessionID: "s1",
      messageID: "u1",
      files: false,
    });
    expect(result.current.revertMessageID).toBe("u1");
    expect(result.current.revertError).toBeNull();
  });

  test("stage fallido expone el error y no marca corte", async () => {
    const { result } = setup({ revertStageError: new Error("sin soporte") });
    await waitFor(() => expect(result.current.revertMessageID).toBeNull());

    await act(async () => {
      expect(await result.current.stageRevert("u1")).toBe(false);
    });
    expect(result.current.revertMessageID).toBeNull();
    expect(result.current.revertError).toBe("sin soporte");
  });

  test("clear y commit llaman al servidor y limpian el corte", async () => {
    const { client, result } = setup({ revertMessageID: "u1" });
    await waitFor(() => expect(result.current.revertMessageID).toBe("u1"));

    await act(async () => {
      expect(await result.current.clearRevert()).toBe(true);
    });
    expect(client.session.revert.clear).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(result.current.revertMessageID).toBeNull();

    await act(async () => {
      expect(await result.current.stageRevert("u2")).toBe(true);
      expect(await result.current.commitRevert()).toBe(true);
    });
    expect(client.session.revert.commit).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(result.current.revertMessageID).toBeNull();
  });

  test("los eventos mandan sobre la carga inicial de session.get", async () => {
    const { result } = setup({ revertMessageID: "u1" });
    await waitFor(() => expect(result.current.revertMessageID).toBe("u1"));

    act(() => result.current.markStaged("u2"));
    expect(result.current.revertMessageID).toBe("u2");
    act(() => result.current.markCleared());
    expect(result.current.revertMessageID).toBeNull();
  });
});
