/**
 * Pestaña «Media» del inspector: lista los assets de la sesión activa
 * (`experimental.session.asset`) agrupados por tipo, con miniaturas de imagen,
 * texto de documentos y carga bajo demanda de vídeo/audio por `blobID`.
 *
 * Con el flag experimental apagado no se hace ninguna petición y se explica
 * cómo activarlo; el hook `useSessionAssets` tampoco se suscribe al stream.
 */
import { useEffect, useMemo, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import {
  assetDisplayName,
  assetMeta,
  assetTextSnippet,
  assetTypeLabel,
  groupSessionAssets,
  resolveAssetCounts,
  SESSION_ASSET_TYPES,
  totalAssetCounts,
  type SessionAsset,
  type SessionAssetFilter,
  type SessionAssetType,
} from "../../domain/chat/media";
import { useSessionAssets } from "../hooks/useSessionAssets";
import type { Workspace } from "../../types";

type Props = {
  client: ChatServer;
  workspace: Workspace;
  sessionId: string | null;
};

function AssetIcon({ type }: { type: SessionAssetType }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {type === "image" ? (
        <>
          <rect x="3" y="4" width="18" height="16" rx="2.5" />
          <circle cx="8.5" cy="9.5" r="1.5" />
          <path d="m4 17 5-5 3.5 3.5L16 12l4 4" />
        </>
      ) : type === "video" ? (
        <>
          <rect x="3" y="5" width="18" height="14" rx="2.5" />
          <path d="m10 9.5 5 2.5-5 2.5Z" />
        </>
      ) : type === "audio" ? (
        <>
          <path d="M4 10v4M8 7v10M12 4v16M16 8v8M20 10v4" />
        </>
      ) : (
        <>
          <path d="M6 3.5h8L19 8.5v12a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 5 20.5v-15A1.5 1.5 0 0 1 6.5 4Z" />
          <path d="M14 3.5v5h5M8.5 13h7M8.5 17h5" />
        </>
      )}
    </svg>
  );
}

type BlobState = "idle" | "loading" | "ready" | "error";

/** Descarga el contenido binario de un asset y lo expone como object URL. */
function useBlobUrl(
  client: ChatServer,
  blobID: string | null,
  mime: string,
  active: boolean,
): { url: string | null; state: BlobState } {
  const [url, setUrl] = useState<string | null>(null);
  const [state, setState] = useState<BlobState>("idle");

  useEffect(() => {
    if (!active || !blobID) {
      // oxlint-disable-next-line react/set-state-in-effect -- limpieza al desactivar la vista previa
      setUrl(null);
      // oxlint-disable-next-line react/set-state-in-effect -- limpieza al desactivar la vista previa
      setState("idle");
      return;
    }
    let alive = true;
    let objectUrl: string | null = null;
    // oxlint-disable-next-line react/set-state-in-effect -- carga asíncrona del contenido
    setState("loading");
    setUrl(null);
    void (async () => {
      try {
        const bytes = await client.asset.content({ blobID });
        if (!alive) return;
        if (typeof URL.createObjectURL !== "function") {
          setState("error");
          return;
        }
        const copy = new Uint8Array(bytes);
        objectUrl = URL.createObjectURL(
          new Blob([copy.buffer], { type: mime || "application/octet-stream" }),
        );
        setUrl(objectUrl);
        setState("ready");
      } catch {
        if (alive) setState("error");
      }
    })();
    return () => {
      alive = false;
      if (objectUrl) URL.revokeObjectURL?.(objectUrl);
    };
  }, [client, blobID, mime, active]);

  return { url, state };
}

function MediaAssetRow({ client, asset }: { client: ChatServer; asset: SessionAsset }) {
  const [expanded, setExpanded] = useState(false);
  const [textOpen, setTextOpen] = useState(false);
  const [playing, setPlaying] = useState(false);
  const name = assetDisplayName(asset);
  const isImage = asset.type === "image";
  const playable = (asset.type === "video" || asset.type === "audio") && Boolean(asset.blobID);
  const thumbnail = useBlobUrl(
    client,
    isImage ? asset.blobID : null,
    asset.mime,
    isImage && Boolean(asset.blobID),
  );
  const playback = useBlobUrl(
    client,
    playable ? asset.blobID : null,
    asset.mime,
    playing && playable,
  );
  const textSnippet = assetTextSnippet(asset);
  const fullText = asset.text?.trim() ?? "";
  const hasLongText =
    textSnippet !== null && fullText.replace(/\s+/g, " ").length > textSnippet.length;

  return (
    <li className="media-item">
      <div className="media-item-main">
        <div className="media-preview">
          {thumbnail.url && !expanded ? (
            <img src={thumbnail.url} alt={name} loading="lazy" />
          ) : (
            <AssetIcon type={asset.type} />
          )}
        </div>
        <div className="media-info">
          <span className="media-name" title={asset.path ?? name}>
            {name}
          </span>
          <span className="media-meta">{assetMeta(asset)}</span>
          <div className="media-actions">
            {thumbnail.url && (
              <button
                type="button"
                className="ghost media-action"
                aria-label={`${expanded ? "Reducir" : "Ampliar"} ${name}`}
                onClick={() => setExpanded((value) => !value)}
              >
                {expanded ? "Reducir" : "Ampliar"}
              </button>
            )}
            {playable && (
              <button
                type="button"
                className="ghost media-action"
                aria-label={`${playing ? "Cerrar" : "Abrir"} ${name}`}
                onClick={() => setPlaying((value) => !value)}
              >
                {playing ? "Cerrar" : "Abrir"}
              </button>
            )}
          </div>
          {thumbnail.state === "error" && (
            <span className="media-warning">No se pudo cargar la miniatura.</span>
          )}
        </div>
      </div>
      {expanded && thumbnail.url && (
        <img className="media-expanded" src={thumbnail.url} alt={`Vista ampliada de ${name}`} />
      )}
      {playing && playable && (
        <div className="media-playback">
          {playback.state === "error" ? (
            <span className="media-warning">No se pudo cargar el contenido.</span>
          ) : playback.url ? (
            asset.type === "video" ? (
              <video className="media-video" controls src={playback.url}>
                <track kind="captions" />
              </video>
            ) : (
              <audio className="media-audio" controls src={playback.url}>
                <track kind="captions" />
              </audio>
            )
          ) : (
            <span className="inspector-empty">Cargando…</span>
          )}
        </div>
      )}
      {textSnippet && (
        <div className="media-document">
          {textOpen ? <pre>{fullText}</pre> : <p>{textSnippet}</p>}
          {hasLongText && (
            <button
              type="button"
              className="ghost media-action"
              aria-label={`${textOpen ? "Ocultar" : "Ver"} texto de ${name}`}
              onClick={() => setTextOpen((value) => !value)}
            >
              {textOpen ? "Ocultar texto" : "Ver texto"}
            </button>
          )}
        </div>
      )}
    </li>
  );
}

function MediaFilterButton({
  value,
  current,
  count,
  onSelect,
}: {
  value: SessionAssetFilter;
  current: SessionAssetFilter;
  count: number;
  onSelect: (value: SessionAssetFilter) => void;
}) {
  const label = value === null ? "Todos" : assetTypeLabel(value);
  return (
    <button
      type="button"
      className={`media-filter ${current === value ? "active" : ""}`}
      aria-pressed={current === value}
      onClick={() => onSelect(value)}
    >
      {label} <span>{count}</span>
    </button>
  );
}

export function MediaPanel({ client, workspace, sessionId }: Props) {
  const enabled = workspace.experimentalSessionAsset ?? false;
  const {
    assets,
    counts,
    nextCursor,
    filter,
    loading,
    loadingMore,
    error,
    setFilter,
    loadMore,
    refresh,
  } = useSessionAssets({ client, sessionId, enabled });
  const resolvedCounts = useMemo(() => resolveAssetCounts(counts, assets), [counts, assets]);
  const groups = useMemo(() => groupSessionAssets(assets, filter), [assets, filter]);

  if (!enabled) {
    return (
      <div className="media-panel">
        <p className="inspector-empty">
          El panel de media está desactivado. Activa «Assets de sesión» en Ajustes → Experimental
          para listar imágenes, vídeo, audio y documentos de la sesión.
        </p>
      </div>
    );
  }

  if (!sessionId) {
    return (
      <div className="media-panel">
        <p className="inspector-empty">Abre una sesión para ver sus assets.</p>
      </div>
    );
  }

  const total = totalAssetCounts(resolvedCounts);

  return (
    <div className="media-panel">
      <div className="media-toolbar">
        <span className="media-summary">
          {total} {total === 1 ? "asset" : "assets"}
        </span>
        <button
          type="button"
          className="ghost media-refresh"
          onClick={() => void refresh()}
          disabled={loading}
        >
          Recargar
        </button>
      </div>
      <fieldset className="media-filters" aria-label="Filtrar media por tipo">
        <MediaFilterButton value={null} current={filter} count={total} onSelect={setFilter} />
        {SESSION_ASSET_TYPES.map((type) => (
          <MediaFilterButton
            key={type}
            value={type}
            current={filter}
            count={resolvedCounts[type]}
            onSelect={setFilter}
          />
        ))}
      </fieldset>
      {error && (
        <div className="inline-error small-text media-error" role="alert">
          {error}
          <button type="button" className="ghost" onClick={() => void refresh()}>
            Reintentar
          </button>
        </div>
      )}
      {loading ? (
        <p className="inspector-empty">Cargando media…</p>
      ) : groups.length === 0 ? (
        <p className="inspector-empty">
          {filter
            ? `Sin ${assetTypeLabel(filter).toLowerCase()} en esta sesión.`
            : "Sin media en esta sesión."}
        </p>
      ) : (
        groups.map((group) => (
          <section className="media-group" key={group.type} aria-label={group.label}>
            <h4>
              {group.label}
              <span className="inspector-count">{group.items.length}</span>
            </h4>
            <ul className="media-list">
              {group.items.map((asset) => (
                <MediaAssetRow key={asset.id} client={client} asset={asset} />
              ))}
            </ul>
          </section>
        ))
      )}
      {nextCursor && !loading && (
        <button
          type="button"
          className="ghost media-more"
          onClick={() => void loadMore()}
          disabled={loadingMore}
        >
          {loadingMore ? "Cargando…" : "Cargar más"}
        </button>
      )}
    </div>
  );
}
