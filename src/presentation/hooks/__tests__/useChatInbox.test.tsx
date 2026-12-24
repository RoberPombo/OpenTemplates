import { describe, expect, test } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { useChatInbox } from "../useChatInbox";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { QueuedMessage } from "../../../domain/chat/inbox";
import { makeFakeClient, type FakeClientOptions } from "../../../tests/fakes";

const pending: QueuedMessage = { id: "msg_1", text: "sigue por aquí", delivery: "steer" };
const queued: QueuedMessage = { id: "msg_2", text: "para luego", delivery: "queue" };

function setup(options: FakeClientOptions = {}, sessionId: string | null = "s1") {
  const { client } = makeFakeClient(options);
  const view = renderHook(
    ({ id }: { id: string | null }) =>
      useChatInbox({ client: client as unknown as ChatServer, sessionId: id }),
    { initialProps: { id: sessionId } },
  );
  return { client, ...view };
}

describe("useChatInbox", () => {
  test("carga los pendientes de la sesión", async () => {
    const { client, result } = setup({ inbox: [pending, queued] });
    await waitFor(() => expect(result.current.inbox).toEqual([pending, queued]));
    expect(client.inbox.list).toHaveBeenCalledWith({ sessionID: "s1" });
    expect(result.current.inboxError).toBeNull();
  });

  test("un servidor sin inbox deja la tira vacía sin error", async () => {
    const { result } = setup({ inboxListError: new Error("404") });
    await waitFor(() => expect(result.current.inbox).toEqual([]));
    expect(result.current.inboxError).toBeNull();
  });

  test("al cambiar de sesión limpia y carga la nueva", async () => {
    const { client, result, rerender } = setup({ inbox: [pending] });
    await waitFor(() => expect(result.current.inbox).toHaveLength(1));

    rerender({ id: null });
    expect(result.current.inbox).toEqual([]);
    expect(client.inbox.list).toHaveBeenCalledTimes(1);

    rerender({ id: "s2" });
    await waitFor(() => expect(client.inbox.list).toHaveBeenCalledWith({ sessionID: "s2" }));
  });

  test("los eventos del stream actualizan sin duplicar", async () => {
    const { result } = setup({ inbox: [pending] });
    await waitFor(() => expect(result.current.inbox).toHaveLength(1));

    act(() => result.current.upsertInboxItem({ ...pending, text: "actualizado" }));
    expect(result.current.inbox).toEqual([{ ...pending, text: "actualizado" }]);
    expect(result.current.hasInboxItem("msg_1")).toBe(true);
    expect(result.current.hasInboxItem("otro")).toBe(false);

    act(() => result.current.updateInboxDelivery("msg_1", "queue"));
    expect(result.current.inbox[0]?.delivery).toBe("queue");

    act(() => expect(result.current.removeInboxItem("msg_1")).toBe(true));
    expect(result.current.inbox).toEqual([]);
    act(() => expect(result.current.removeInboxItem("msg_1")).toBe(false));
  });

  test("cambia la entrega contra el servidor y refleja errores", async () => {
    const { client, result } = setup({ inbox: [pending] });
    await waitFor(() => expect(result.current.inbox).toHaveLength(1));

    await act(async () => {
      expect(await result.current.changeInboxDelivery("msg_1", "queue")).toBe(true);
    });
    expect(client.inbox.update).toHaveBeenCalledWith({
      sessionID: "s1",
      inboxID: "msg_1",
      delivery: "queue",
    });
    expect(result.current.inbox[0]?.delivery).toBe("queue");
    expect(result.current.inboxError).toBeNull();
  });

  test("un error al cambiar la entrega se expone sin tocar la tira", async () => {
    const { result } = setup({ inbox: [pending], inboxUpdateError: new Error("sin red") });
    await waitFor(() => expect(result.current.inbox).toHaveLength(1));

    await act(async () => {
      expect(await result.current.changeInboxDelivery("msg_1", "queue")).toBe(false);
    });
    expect(result.current.inbox[0]?.delivery).toBe("steer");
    expect(result.current.inboxError).toBe("sin red");
  });

  test("cancela un pendiente y lo quita de la tira", async () => {
    const { client, result } = setup({ inbox: [pending, queued] });
    await waitFor(() => expect(result.current.inbox).toHaveLength(2));

    await act(async () => {
      expect(await result.current.cancelInboxItem("msg_1")).toBe(true);
    });
    expect(client.inbox.cancel).toHaveBeenCalledWith({ sessionID: "s1", inboxID: "msg_1" });
    expect(result.current.inbox).toEqual([queued]);
  });

  test("un error al cancelar conserva el pendiente y lo expone", async () => {
    const { result } = setup({ inbox: [pending], inboxCancelError: new Error("no se pudo") });
    await waitFor(() => expect(result.current.inbox).toHaveLength(1));

    await act(async () => {
      expect(await result.current.cancelInboxItem("msg_1")).toBe(false);
    });
    expect(result.current.inbox).toEqual([pending]);
    expect(result.current.inboxError).toBe("no se pudo");
  });
});
