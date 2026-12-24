import { beforeEach, describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { MediaPanel } from "../MediaPanel";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { SessionAsset, SessionAssetPage } from "../../../domain/chat/media";
import type { Workspace } from "../../../types";
import { makeFakeClient, makeWorkspace } from "../../../tests/fakes";

function asset(overrides: Partial<SessionAsset> = {}): SessionAsset {
  return {
    id: "a1",
    sessionID: "s1",
    messageID: "m1",
    source: "tool",
    type: "image",
    mime: "image/png",
    name: "foto.png",
    key: "k1",
    blobID: "b1",
    path: null,
    bytes: 1536,
    width: 800,
    height: 600,
    durationMs: null,
    text: null,
    created: 100,
    updated: null,
    ...overrides,
  };
}

function setup(
  options: {
    workspace?: Workspace;
    sessionId?: string | null;
    assets?: SessionAsset[];
    assetPage?: (input: {
      sessionID: string;
      type?: string[];
      cursor?: string;
    }) => SessionAssetPage;
    assetListError?: unknown;
    assetContents?: Record<string, Uint8Array>;
  } = {},
) {
  const { client, hub } = makeFakeClient({
    assets: options.assets,
    assetPage: options.assetPage,
    assetListError: options.assetListError,
    assetContents: options.assetContents,
  });
  const chat = client as unknown as ChatServer;
  const workspace = options.workspace ?? makeWorkspace({ experimentalSessionAsset: true });
  render(
    <MediaPanel
      client={chat}
      workspace={workspace}
      sessionId={options.sessionId === undefined ? "s1" : options.sessionId}
    />,
  );
  return { client, hub, workspace };
}

beforeEach(() => {
  Object.defineProperty(URL, "createObjectURL", {
    configurable: true,
    value: vi.fn(() => "blob:asset-content"),
  });
  Object.defineProperty(URL, "revokeObjectURL", {
    configurable: true,
    value: vi.fn(),
  });
});

describe("MediaPanel — flag y estados", () => {
  test("con el flag apagado explica cómo activarlo y no pide nada", async () => {
    const { client } = setup({
      workspace: makeWorkspace({ experimentalSessionAsset: false }),
      assets: [asset()],
    });

    expect(
      screen.getByText(/El panel de media está desactivado.*Ajustes → Experimental/),
    ).toBeInTheDocument();
    expect(client.asset.list).not.toHaveBeenCalled();
    expect(client.event.subscribe).not.toHaveBeenCalled();
  });

  test("sin sesión activa no pide assets", () => {
    const { client } = setup({ sessionId: null });
    expect(screen.getByText("Abre una sesión para ver sus assets.")).toBeInTheDocument();
    expect(client.asset.list).not.toHaveBeenCalled();
  });

  test("muestra el estado vacío cuando la sesión no tiene assets", async () => {
    setup({ assets: [] });
    expect(await screen.findByText("Sin media en esta sesión.")).toBeInTheDocument();
  });

  test("muestra el error legible y reintenta", async () => {
    const user = userEvent.setup();
    let fail = true;
    setup({
      assetPage: () => {
        if (fail) throw new Error("sin endpoint de assets");
        return { data: [asset({ name: "recuperada.png" })], nextCursor: null, counts: null };
      },
    });

    expect(await screen.findByRole("alert")).toHaveTextContent("sin endpoint de assets");
    fail = false;
    await user.click(screen.getByRole("button", { name: "Reintentar" }));
    expect(await screen.findByText("recuperada.png")).toBeInTheDocument();
    expect(screen.queryByRole("alert")).not.toBeInTheDocument();
  });
});

describe("MediaPanel — listado, grupos y filtros", () => {
  test("agrupa por tipo, pinta metadatos, miniatura y texto de documento", async () => {
    const { client } = setup({
      assets: [
        asset(),
        asset({
          id: "d1",
          type: "document",
          mime: "text/plain",
          name: "notas.txt",
          blobID: null,
          width: null,
          height: null,
          bytes: 20,
          text: "resumen del documento",
        }),
      ],
      assetContents: { b1: new Uint8Array([1, 2, 3]) },
    });

    expect(await screen.findByRole("region", { name: "Imágenes" })).toBeInTheDocument();
    expect(screen.getByRole("region", { name: "Documentos" })).toBeInTheDocument();
    expect(screen.getByText("foto.png")).toBeInTheDocument();
    expect(screen.getByText("image/png · 800×600 · 1.5 KB")).toBeInTheDocument();
    expect(screen.getByText("notas.txt")).toBeInTheDocument();
    expect(screen.getByText("resumen del documento")).toBeInTheDocument();
    const thumb = await screen.findByAltText("foto.png");
    expect(thumb).toHaveAttribute("src", "blob:asset-content");
    expect(client.asset.content).toHaveBeenCalledWith({ blobID: "b1" });
  });

  test("el filtro por tipo consulta al servidor con `type` y actualiza la lista", async () => {
    const user = userEvent.setup();
    const { client } = setup({
      assetPage: (input) => ({
        data: input.type?.includes("document")
          ? [asset({ id: "d1", type: "document", name: "informe.pdf", blobID: null })]
          : [asset(), asset({ id: "d1", type: "document", name: "informe.pdf", blobID: null })],
        nextCursor: null,
        counts: { image: 1, video: 0, audio: 0, document: 1 },
      }),
    });

    expect(await screen.findByText("foto.png")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: /^Documentos/ }));

    await waitFor(() =>
      expect(client.asset.list).toHaveBeenLastCalledWith(
        expect.objectContaining({ sessionID: "s1", type: ["document"] }),
      ),
    );
    await waitFor(() => expect(screen.queryByText("foto.png")).not.toBeInTheDocument());
    expect(screen.getByText("informe.pdf")).toBeInTheDocument();
  });

  test("amplía la imagen y abre texto largo de un documento", async () => {
    const user = userEvent.setup();
    const longText = "palabra ".repeat(80).trim();
    setup({
      assets: [
        asset(),
        asset({ id: "d1", type: "document", name: "largo.txt", blobID: null, text: longText }),
      ],
    });

    expect(await screen.findByAltText("foto.png")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Ampliar foto.png" }));
    expect(screen.getByAltText("Vista ampliada de foto.png")).toBeInTheDocument();

    await user.click(screen.getByRole("button", { name: "Ver texto de largo.txt" }));
    expect(screen.getByText(longText)).toBeInTheDocument();
  });

  test("carga más con el cursor y añade la página siguiente", async () => {
    const user = userEvent.setup();
    const { client } = setup({
      assetPage: (input) =>
        input.cursor === "c2"
          ? {
              data: [asset({ id: "a2", name: "segunda.png", created: 50 })],
              nextCursor: null,
              counts: { image: 2, video: 0, audio: 0, document: 0 },
            }
          : {
              data: [asset()],
              nextCursor: "c2",
              counts: { image: 2, video: 0, audio: 0, document: 0 },
            },
    });

    expect(await screen.findByText("foto.png")).toBeInTheDocument();
    await user.click(screen.getByRole("button", { name: "Cargar más" }));

    await waitFor(() =>
      expect(client.asset.list).toHaveBeenLastCalledWith(
        expect.objectContaining({ sessionID: "s1", cursor: "c2" }),
      ),
    );
    expect(await screen.findByText("segunda.png")).toBeInTheDocument();
    expect(screen.queryByRole("button", { name: "Cargar más" })).not.toBeInTheDocument();
  });

  test("abre un vídeo bajo demanda con su `blobID`", async () => {
    const user = userEvent.setup();
    const { client } = setup({
      assets: [
        asset({
          id: "v1",
          type: "video",
          mime: "video/mp4",
          name: "clip.mp4",
          blobID: "vblob",
          width: null,
          height: null,
          durationMs: 1500,
        }),
      ],
      assetContents: { vblob: new Uint8Array([4, 5, 6]) },
    });

    expect(await screen.findByText("clip.mp4")).toBeInTheDocument();
    expect(client.asset.content).not.toHaveBeenCalled();
    await user.click(screen.getByRole("button", { name: "Abrir clip.mp4" }));
    await waitFor(() => expect(client.asset.content).toHaveBeenCalledWith({ blobID: "vblob" }));
    const video = document.querySelector("video.media-video");
    expect(video).not.toBeNull();
    await waitFor(() => expect(video).toHaveAttribute("src", "blob:asset-content"));
  });
});
