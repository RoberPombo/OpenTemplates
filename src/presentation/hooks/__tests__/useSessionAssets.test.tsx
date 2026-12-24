import { describe, expect, test } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import { useSessionAssets, SESSION_ASSET_PAGE_SIZE } from "../useSessionAssets";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { SessionAsset, SessionAssetPage } from "../../../domain/chat/media";
import { makeFakeClient, type FakeClientOptions } from "../../../tests/fakes";

function asset(overrides: Partial<SessionAsset> = {}): SessionAsset {
  return {
    id: "a1",
    sessionID: "s1",
    messageID: "m1",
    source: "tool",
    type: "image",
    mime: "image/png",
    name: "captura.png",
    key: "k1",
    blobID: "b1",
    path: null,
    bytes: 100,
    width: 10,
    height: 10,
    durationMs: null,
    text: null,
    created: 100,
    updated: null,
    ...overrides,
  };
}

function setup(
  options: FakeClientOptions = {},
  input?: { enabled?: boolean; sessionId?: string | null },
) {
  const { client, hub } = makeFakeClient(options);
  const view = renderHook(
    ({ enabled, sessionId }: { enabled: boolean; sessionId: string | null }) =>
      useSessionAssets({
        client: client as unknown as ChatServer,
        sessionId,
        enabled,
      }),
    {
      initialProps: {
        enabled: input?.enabled ?? true,
        sessionId: input?.sessionId === undefined ? "s1" : input.sessionId,
      },
    },
  );
  return { client, hub, ...view };
}

describe("useSessionAssets — flag y carga", () => {
  test("con el flag apagado no lista ni abre suscripción", async () => {
    const { client, result, hub } = setup({ assets: [asset()] }, { enabled: false });

    await act(async () => {
      await Promise.resolve();
    });
    expect(client.asset.list).not.toHaveBeenCalled();
    expect(client.event.subscribe).not.toHaveBeenCalled();
    expect(hub.active).toBe(0);
    expect(result.current.assets).toEqual([]);
    expect(result.current.loading).toBe(false);
  });

  test("sin sesión activa no pide assets", async () => {
    const { client } = setup({ assets: [asset()] }, { sessionId: null });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.asset.list).not.toHaveBeenCalled();
  });

  test("carga la primera página con counts, orden y límite", async () => {
    const counts = { image: 2, video: 0, audio: 1, document: 0 };
    const pages: Record<string, SessionAssetPage> = {
      "": {
        data: [asset(), asset({ id: "a2", type: "audio", created: 90 })],
        nextCursor: null,
        counts,
      },
    };
    const { client, result } = setup({
      assetPage: (input) =>
        pages[input.cursor ?? ""] ?? { data: [], nextCursor: null, counts: null },
    });

    await waitFor(() => expect(result.current.assets).toHaveLength(2));
    expect(client.asset.list).toHaveBeenCalledWith({
      sessionID: "s1",
      counts: true,
      order: "desc",
      limit: SESSION_ASSET_PAGE_SIZE,
    });
    expect(result.current.counts).toEqual(counts);
    expect(result.current.nextCursor).toBeNull();
    expect(result.current.error).toBeNull();
    expect(result.current.loading).toBe(false);
  });

  test("pide la página siguiente con cursor y evita duplicados", async () => {
    const { client, result } = setup({
      assetPage: (input) =>
        input.cursor === "c2"
          ? {
              data: [asset({ id: "a1" }), asset({ id: "a3", type: "document" })],
              nextCursor: null,
              counts: null,
            }
          : {
              data: [asset({ id: "a1" }), asset({ id: "a2", type: "audio" })],
              nextCursor: "c2",
              counts: null,
            },
    });

    await waitFor(() => expect(result.current.assets).toHaveLength(2));
    expect(result.current.nextCursor).toBe("c2");

    await act(async () => {
      await result.current.loadMore();
    });

    expect(client.asset.list).toHaveBeenLastCalledWith({
      sessionID: "s1",
      counts: true,
      order: "desc",
      limit: SESSION_ASSET_PAGE_SIZE,
      cursor: "c2",
    });
    await waitFor(() =>
      expect(result.current.assets.map((item) => item.id)).toEqual(["a1", "a2", "a3"]),
    );
    expect(result.current.nextCursor).toBeNull();
  });

  test("filtrar por tipo reinicia la página y pasa `type` al servidor", async () => {
    const { client, result } = setup({
      assetPage: (input) => ({
        data: input.type?.includes("image") ? [asset()] : [asset(), asset({ id: "a2" })],
        nextCursor: null,
        counts: { image: 1, video: 0, audio: 0, document: 0 },
      }),
    });

    await waitFor(() => expect(result.current.assets).toHaveLength(2));
    act(() => result.current.setFilter("image"));

    await waitFor(() =>
      expect(client.asset.list).toHaveBeenLastCalledWith({
        sessionID: "s1",
        type: ["image"],
        counts: true,
        order: "desc",
        limit: SESSION_ASSET_PAGE_SIZE,
      }),
    );
    await waitFor(() => expect(result.current.assets.map((item) => item.id)).toEqual(["a1"]));
    expect(result.current.filter).toBe("image");
  });

  test("expone el error legible y permite reintentar", async () => {
    let fail = true;
    const { result } = setup({
      assetPage: () => {
        if (fail) throw new Error("sin endpoint de assets");
        return { data: [asset()], nextCursor: null, counts: null };
      },
    });

    await waitFor(() => expect(result.current.error).toBe("sin endpoint de assets"));
    expect(result.current.assets).toEqual([]);

    fail = false;
    await act(async () => {
      await result.current.refresh();
    });
    await waitFor(() => expect(result.current.assets).toHaveLength(1));
    expect(result.current.error).toBeNull();
  });
});

describe("useSessionAssets — eventos session.asset.*", () => {
  test("refresca solo ante eventos de assets de la sesión activa, sin sondear", async () => {
    const { client, hub, result } = setup({ assets: [asset()] });

    await waitFor(() => expect(result.current.assets).toHaveLength(1));
    await waitFor(() => expect(hub.active).toBe(1));
    expect(client.asset.list).toHaveBeenCalledTimes(1);

    act(() => {
      hub.push({
        type: "session.asset.added",
        data: { sessionID: "otra", asset: {} },
      });
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.asset.list).toHaveBeenCalledTimes(1);

    act(() => {
      hub.push({
        type: "session.asset.added",
        data: { sessionID: "s1", asset: { id: "a9", sessionID: "s1", type: "image" } },
      });
    });
    await waitFor(() => expect(client.asset.list).toHaveBeenCalledTimes(2));

    act(() => {
      hub.push({
        type: "session.asset.removed",
        data: { sessionID: "s1", assetID: "a1" },
      });
    });
    await waitFor(() => expect(client.asset.list).toHaveBeenCalledTimes(3));

    act(() => {
      hub.push({ type: "session.text.delta", data: { sessionID: "s1", delta: "hola" } });
    });
    await act(async () => {
      await Promise.resolve();
    });
    expect(client.asset.list).toHaveBeenCalledTimes(3);
  });
});
