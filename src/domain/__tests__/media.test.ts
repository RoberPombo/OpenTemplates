// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  assetDisplayName,
  assetMeta,
  assetTextSnippet,
  eventTouchesSessionAssets,
  groupSessionAssets,
  resolveAssetCounts,
  summarizeAssetCounts,
  totalAssetCounts,
  type SessionAsset,
} from "../chat/media";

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

describe("assets de sesión — agrupación y metadatos", () => {
  test("agrupa por tipo en orden fijo y con los más recientes primero", () => {
    const items = [
      asset({ id: "doc-old", type: "document", name: "notas.md", created: 10 }),
      asset({ id: "img-new", name: "nueva.png", created: 30 }),
      asset({ id: "img-old", name: "vieja.png", created: 20 }),
      asset({ id: "audio", type: "audio", name: "voz.mp3", created: 25 }),
    ];
    const groups = groupSessionAssets(items);
    expect(groups.map((group) => group.type)).toEqual(["image", "audio", "document"]);
    expect(groups[0]?.label).toBe("Imágenes");
    expect(groups[0]?.items.map((item) => item.id)).toEqual(["img-new", "img-old"]);
  });

  test("el filtro deja solo el tipo pedido y oculta grupos vacíos", () => {
    const items = [asset({ type: "image" }), asset({ id: "d1", type: "document" })];
    expect(groupSessionAssets(items, "document").map((group) => group.type)).toEqual(["document"]);
    expect(groupSessionAssets(items, "video")).toEqual([]);
  });

  test("cuenta por tipo y respeta los counts del servidor si existen", () => {
    const items = [asset(), asset({ id: "a2", type: "audio" })];
    const derived = summarizeAssetCounts(items);
    expect(derived).toEqual({ image: 1, video: 0, audio: 1, document: 0 });
    expect(totalAssetCounts(derived)).toBe(2);
    expect(resolveAssetCounts(derived, items)).toBe(derived);
    const server = { image: 4, video: 1, audio: 0, document: 2 };
    expect(resolveAssetCounts(server, items)).toBe(server);
  });

  test("nombre, resumen y texto legibles", () => {
    expect(assetDisplayName(asset({ name: "  captura.png  " }))).toBe("captura.png");
    expect(assetDisplayName(asset({ name: null, path: "/tmp/docs/informe.pdf" }))).toBe(
      "informe.pdf",
    );
    expect(assetDisplayName(asset({ id: "abcdef123456", name: null, path: null }))).toBe(
      "Asset abcdef12",
    );
    expect(assetMeta(asset())).toBe("image/png · 800×600 · 1.5 KB");
    expect(
      assetMeta(
        asset({
          type: "audio",
          mime: "audio/mpeg",
          width: null,
          height: null,
          bytes: 2048,
          durationMs: 125_000,
        }),
      ),
    ).toBe("audio/mpeg · 2m 5s · 2.0 KB");
    const long = asset({
      type: "document",
      name: "notas.md",
      text: `  ${"hola ".repeat(80)}  `,
    });
    expect(assetTextSnippet(long, 20)?.endsWith("…")).toBe(true);
    expect(assetTextSnippet(asset({ text: "   " }))).toBeNull();
  });
});

describe("assets de sesión — eventos", () => {
  test("solo los eventos session.asset.* de la sesión activa piden refrescar", () => {
    expect(
      eventTouchesSessionAssets({ type: "session.asset.added", data: { sessionID: "s1" } }, "s1"),
    ).toBe(true);
    expect(
      eventTouchesSessionAssets(
        { type: "session.asset.updated", data: { asset: { sessionID: "s1" } } },
        "s1",
      ),
    ).toBe(true);
    expect(
      eventTouchesSessionAssets(
        { type: "session.asset.removed", data: { sessionID: "s2", assetID: "a1" } },
        "s1",
      ),
    ).toBe(false);
    expect(
      eventTouchesSessionAssets({ type: "session.text.delta", data: { sessionID: "s1" } }, "s1"),
    ).toBe(false);
    expect(
      eventTouchesSessionAssets({ type: "session.asset.added", data: { sessionID: "s1" } }, null),
    ).toBe(false);
  });
});
