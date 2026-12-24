/**
 * Estado de los assets de una sesión (`experimental.session.asset`): primera
 * página, paginación por cursor, filtro por tipo y refresco con eventos
 * `session.asset.*`. Si el flag está apagado no hace ninguna petición ni abre
 * suscripción al stream.
 */
import { useCallback, useEffect, useRef, useState } from "react";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import { errorText } from "../../domain/shared";
import {
  eventTouchesSessionAssets,
  type SessionAsset,
  type SessionAssetCounts,
  type SessionAssetFilter,
} from "../../domain/chat/media";

export const SESSION_ASSET_PAGE_SIZE = 50;

export type UseSessionAssetsInput = {
  client: ChatServer;
  sessionId: string | null;
  /** Flag experimental del workspace; apagado = cero peticiones. */
  enabled: boolean;
  pageSize?: number;
};

export function useSessionAssets({
  client,
  sessionId,
  enabled,
  pageSize = SESSION_ASSET_PAGE_SIZE,
}: UseSessionAssetsInput) {
  const [assets, setAssets] = useState<SessionAsset[]>([]);
  const [counts, setCounts] = useState<SessionAssetCounts | null>(null);
  const [nextCursor, setNextCursor] = useState<string | null>(null);
  const [filter, setFilter] = useState<SessionAssetFilter>(null);
  const [loading, setLoading] = useState(false);
  const [loadingMore, setLoadingMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const requestRef = useRef(0);

  const fetchFirst = useCallback(async () => {
    if (!enabled || !sessionId) return;
    const request = ++requestRef.current;
    setLoading(true);
    setError(null);
    try {
      const page = await client.asset.list({
        sessionID: sessionId,
        ...(filter ? { type: [filter] } : {}),
        counts: true,
        order: "desc",
        limit: pageSize,
      });
      if (requestRef.current !== request) return;
      setAssets(page.data);
      setCounts(page.counts);
      setNextCursor(page.nextCursor);
    } catch (err) {
      if (requestRef.current !== request) return;
      setAssets([]);
      setCounts(null);
      setNextCursor(null);
      setError(errorText(err));
    } finally {
      if (requestRef.current === request) setLoading(false);
    }
  }, [client, sessionId, enabled, filter, pageSize]);

  useEffect(() => {
    requestRef.current += 1;
    // Al cambiar de sesión, filtro o flag se descarta la página anterior.
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar la consulta
    setAssets([]);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar la consulta
    setCounts(null);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar la consulta
    setNextCursor(null);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar la consulta
    setError(null);
    // oxlint-disable-next-line react/set-state-in-effect -- reset al cambiar la consulta
    setLoadingMore(false);
    if (!enabled || !sessionId) {
      // oxlint-disable-next-line react/set-state-in-effect -- limpieza con el flag apagado
      setLoading(false);
      return;
    }
    void fetchFirst();
    // fetchFirst cambia con los mismos parámetros que este efecto.
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- fetchFirst ya incluye las deps
  }, [fetchFirst, enabled, sessionId]);

  useEffect(() => {
    if (!enabled || !sessionId) return;
    const abort = new AbortController();
    void (async () => {
      try {
        for await (const event of client.event.subscribe({ signal: abort.signal })) {
          if (!eventTouchesSessionAssets(event, sessionId)) continue;
          void fetchFirst();
        }
      } catch {
        // El cierre de la suscripción no es un error del panel.
      }
    })();
    return () => abort.abort();
    // oxlint-disable-next-line react/exhaustive-effect-dependencies -- falso positivo con IIFE async
  }, [client, enabled, sessionId, fetchFirst]);

  const loadMore = useCallback(async () => {
    if (!enabled || !sessionId || !nextCursor || loadingMore) return;
    const request = requestRef.current;
    const cursor = nextCursor;
    setLoadingMore(true);
    setError(null);
    try {
      const page = await client.asset.list({
        sessionID: sessionId,
        ...(filter ? { type: [filter] } : {}),
        counts: true,
        order: "desc",
        limit: pageSize,
        cursor,
      });
      if (requestRef.current !== request) return;
      setAssets((current) => {
        const seen = new Set(current.map((asset) => asset.id));
        return [...current, ...page.data.filter((asset) => !seen.has(asset.id))];
      });
      if (page.counts) setCounts(page.counts);
      setNextCursor(page.nextCursor);
    } catch (err) {
      if (requestRef.current === request) setError(errorText(err));
    } finally {
      if (requestRef.current === request) setLoadingMore(false);
    }
  }, [client, sessionId, enabled, filter, pageSize, nextCursor, loadingMore]);

  return {
    assets,
    counts,
    nextCursor,
    filter,
    loading,
    loadingMore,
    error,
    setFilter,
    loadMore,
    refresh: fetchFirst,
  };
}
