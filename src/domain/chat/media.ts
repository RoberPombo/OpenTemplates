/**
 * Assets de sesión (`experimental.session.asset`): modelo de la pestaña
 * «Media» del inspector y funciones puras de agrupación, etiquetas y eventos.
 * Sin React ni HTTP.
 */
import { formatBytes, formatDuration } from "../shared";

export const SESSION_ASSET_TYPES = ["image", "video", "audio", "document"] as const;

export type SessionAssetType = (typeof SESSION_ASSET_TYPES)[number];

export type SessionAssetSource = "user" | "tool" | "generated" | "reply" | "written";

/** Entrada ya estrechada de `SessionAssetInfo` en la frontera de payloads. */
export type SessionAsset = {
  id: string;
  sessionID: string;
  messageID: string;
  source: SessionAssetSource;
  type: SessionAssetType;
  mime: string;
  name: string | null;
  key: string;
  blobID: string | null;
  path: string | null;
  bytes: number | null;
  width: number | null;
  height: number | null;
  durationMs: number | null;
  text: string | null;
  created: number;
  updated: number | null;
};

export type SessionAssetCounts = Record<SessionAssetType, number>;

/** Página de `experimental.session.asset`; `nextCursor` es `null` si no hay más. */
export type SessionAssetPage = {
  data: SessionAsset[];
  nextCursor: string | null;
  counts: SessionAssetCounts | null;
};

export type SessionAssetListInput = {
  sessionID: string;
  type?: SessionAssetType[];
  order?: "asc" | "desc";
  counts?: boolean;
  source?: SessionAssetSource;
  messageID?: string;
  distinct?: boolean;
  limit?: number;
  cursor?: string;
};

export type SessionAssetFilter = SessionAssetType | null;

export type SessionAssetGroup = {
  type: SessionAssetType;
  label: string;
  items: SessionAsset[];
};

const ASSET_TYPE_LABELS: Record<SessionAssetType, string> = {
  image: "Imágenes",
  video: "Vídeo",
  audio: "Audio",
  document: "Documentos",
};

export function isSessionAssetType(value: unknown): value is SessionAssetType {
  return typeof value === "string" && (SESSION_ASSET_TYPES as readonly string[]).includes(value);
}

export function assetTypeLabel(type: SessionAssetType): string {
  return ASSET_TYPE_LABELS[type];
}

export function emptyAssetCounts(): SessionAssetCounts {
  return { image: 0, video: 0, audio: 0, document: 0 };
}

export function summarizeAssetCounts(assets: SessionAsset[]): SessionAssetCounts {
  const counts = emptyAssetCounts();
  for (const asset of assets) counts[asset.type] += 1;
  return counts;
}

export function resolveAssetCounts(
  counts: SessionAssetCounts | null,
  assets: SessionAsset[],
): SessionAssetCounts {
  return counts ?? summarizeAssetCounts(assets);
}

export function totalAssetCounts(counts: SessionAssetCounts): number {
  return SESSION_ASSET_TYPES.reduce((total, type) => total + counts[type], 0);
}

export function assetMatchesFilter(asset: SessionAsset, filter: SessionAssetFilter): boolean {
  return filter === null || asset.type === filter;
}

/** Más recientes primero; el id desempata para que el orden sea estable. */
export function sortAssetsByRecent(assets: SessionAsset[]): SessionAsset[] {
  return [...assets].sort((a, b) => b.created - a.created || a.id.localeCompare(b.id));
}

export function groupSessionAssets(
  assets: SessionAsset[],
  filter: SessionAssetFilter = null,
): SessionAssetGroup[] {
  const visible = sortAssetsByRecent(assets.filter((asset) => assetMatchesFilter(asset, filter)));
  return SESSION_ASSET_TYPES.flatMap((type) => {
    const items = visible.filter((asset) => asset.type === type);
    return items.length > 0 ? [{ type, label: assetTypeLabel(type), items }] : [];
  });
}

function pathName(path: string): string {
  const segments = path.split(/[\\/]/).filter(Boolean);
  return segments[segments.length - 1] ?? "";
}

export function assetDisplayName(asset: SessionAsset): string {
  const name = asset.name?.trim();
  if (name) return name;
  const fromPath = asset.path ? pathName(asset.path) : "";
  if (fromPath) return fromPath;
  return `Asset ${asset.id.slice(0, 8)}`;
}

/** Resumen legible: mime, dimensiones o duración y tamaño. */
export function assetMeta(asset: SessionAsset): string {
  const parts: string[] = [];
  if (asset.mime) parts.push(asset.mime);
  if (asset.width !== null && asset.height !== null) {
    parts.push(`${asset.width}×${asset.height}`);
  }
  if (asset.durationMs !== null && asset.durationMs > 0) {
    parts.push(formatDuration(asset.durationMs));
  }
  if (asset.bytes !== null && asset.bytes >= 0) parts.push(formatBytes(asset.bytes));
  return parts.join(" · ");
}

/** Recorte de una línea para documentos con texto; `null` si no hay texto. */
export function assetTextSnippet(asset: SessionAsset, max = 240): string | null {
  const raw = asset.text?.trim();
  if (!raw) return null;
  const plain = raw.replace(/\s+/g, " ");
  if (plain.length <= max) return plain;
  return `${plain.slice(0, max - 1).trimEnd()}…`;
}

const SESSION_ASSET_EVENTS = new Set([
  "session.asset.added",
  "session.asset.updated",
  "session.asset.removed",
]);

function record(value: unknown): Record<string, unknown> | null {
  return typeof value === "object" && value !== null && !Array.isArray(value)
    ? (value as Record<string, unknown>)
    : null;
}

/** ¿El evento `session.asset.*` invalida la lista de esta sesión? */
export function eventTouchesSessionAssets(
  event: { type: string; data?: unknown },
  sessionId: string | null,
): boolean {
  if (!sessionId || !SESSION_ASSET_EVENTS.has(event.type)) return false;
  const data = record(event.data);
  const direct = typeof data?.sessionID === "string" ? data.sessionID : null;
  const nested = record(data?.asset);
  const assetSession = typeof nested?.sessionID === "string" ? nested.sessionID : null;
  return direct === sessionId || assetSession === sessionId;
}
