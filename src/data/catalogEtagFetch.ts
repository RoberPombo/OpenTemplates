/**
 * Caché condicional ETag/304 para los GET de catálogos de opencode.
 *
 * El SDK llama a `fetch(url, init)` y espera una `Response` con estado 200; el
 * servidor 2.6 puede responder 304 si se reenvía `If-None-Match`. Este
 * envoltorio guarda cuerpo, ETag y cabeceras relevantes en memoria (acotado por
 * número de entradas y con clave por URL + credenciales) y reconstruye una
 * `Response` 200 con el cuerpo cacheado ante un 304. No toca streams, errores,
 * otros orígenes ni peticiones que no sean GET a la lista blanca de catálogos.
 */

const CATALOG_PATHS = new Set([
  "/api/config",
  "/api/config/shell",
  "/api/model",
  "/api/provider",
  "/api/agent",
  "/api/skill",
  "/api/project",
  "/api/location",
]);

const DEFAULT_MAX_ENTRIES = 64;
const DEFAULT_MAX_ENTRY_BYTES = 1024 * 1024;
const DEFAULT_MAX_TOTAL_BYTES = 8 * 1024 * 1024;

// Cabeceras de transporte que no deben reenviarse al reconstruir la respuesta
// (el cuerpo guardado es el ya descomprimido por `fetch`).
const EXCLUDED_RESPONSE_HEADERS = new Set([
  "connection",
  "content-encoding",
  "content-length",
  "set-cookie",
  "transfer-encoding",
]);

export interface CatalogEtagFetchOptions {
  readonly baseUrl: string;
  readonly fetch?: typeof globalThis.fetch;
  readonly maxEntries?: number;
  readonly maxEntryBytes?: number;
  readonly maxTotalBytes?: number;
}

interface CacheEntry {
  readonly etag: string;
  readonly body: ArrayBuffer;
  readonly headers: Headers;
  readonly size: number;
}

function contentLength(response: Response): number | null {
  const raw = response.headers.get("content-length");
  if (!raw) return null;
  const parsed = Number(raw);
  return Number.isFinite(parsed) && parsed >= 0 ? parsed : null;
}

function isRequest(input: RequestInfo | URL): input is Request {
  return typeof Request !== "undefined" && input instanceof Request;
}

function resolveUrl(input: RequestInfo | URL, baseUrl: URL): URL | null {
  try {
    if (typeof input === "string") return new URL(input, baseUrl);
    if (input instanceof URL) return new URL(input.href);
    if (isRequest(input)) return new URL(input.url, baseUrl);
  } catch {
    return null;
  }
  return null;
}

function requestMethod(input: RequestInfo | URL, init?: RequestInit): string {
  if (init?.method) return init.method.toUpperCase();
  if (isRequest(input)) return input.method.toUpperCase();
  return "GET";
}

function requestHeaders(input: RequestInfo | URL, init?: RequestInit): Headers {
  if (init?.headers !== undefined) return new Headers(init.headers);
  if (isRequest(input)) return new Headers(input.headers);
  return new Headers();
}

function requestCredentials(input: RequestInfo | URL, init?: RequestInit): string {
  if (init?.credentials !== undefined) return init.credentials;
  if (isRequest(input)) return input.credentials;
  return "same-origin";
}

function cacheKey(url: URL, headers: Headers, credentials: string): string {
  return [
    url.href,
    headers.get("authorization") ?? "",
    headers.get("cookie") ?? "",
    credentials,
  ].join("\n");
}

function isStreamResponse(response: Response): boolean {
  const contentType = response.headers.get("content-type")?.toLowerCase() ?? "";
  return contentType.includes("text/event-stream");
}

function isSameOriginResponse(response: Response, baseUrl: URL): boolean {
  if (!response.url) return true;
  try {
    return new URL(response.url).origin === baseUrl.origin;
  } catch {
    return false;
  }
}

function storedHeaders(response: Response): Headers {
  const headers = new Headers();
  response.headers.forEach((value, name) => {
    if (!EXCLUDED_RESPONSE_HEADERS.has(name.toLowerCase())) headers.append(name, value);
  });
  return headers;
}

function etagOf(response: Response): string | null {
  const etag = response.headers.get("etag");
  return etag && etag.trim().length > 0 ? etag : null;
}

/**
 * Lee un clon del cuerpo con tope real de bytes: si el stream lo supera se
 * cancela la lectura y no se cachea. Evita cargar en memoria una respuesta
 * enorme cuando no hay `content-length` fiable.
 */
async function readLimitedBody(response: Response, maxBytes: number): Promise<ArrayBuffer | null> {
  const stream = response.body;
  if (!stream) {
    const buffer = await response.arrayBuffer();
    return buffer.byteLength > maxBytes ? null : buffer;
  }
  const reader = stream.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  let exceeds = false;
  try {
    for (;;) {
      const { done, value } = await reader.read();
      if (done) break;
      if (!value || value.byteLength === 0) continue;
      total += value.byteLength;
      if (total > maxBytes) {
        exceeds = true;
        break;
      }
      chunks.push(value);
    }
  } finally {
    reader.releaseLock();
  }
  if (exceeds) {
    // `cancel()` puede quedar pendiente si la rama hermana del `tee` sigue viva;
    // no se espera para no bloquear la respuesta original que usa el SDK.
    void stream.cancel().catch(() => undefined);
    return null;
  }
  const merged = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) {
    merged.set(chunk, offset);
    offset += chunk.byteLength;
  }
  return merged.buffer;
}

function discardBody(response: Response): void {
  try {
    void response.body?.cancel().catch(() => {});
  } catch {
    // Algunos dobles no exponen un cuerpo cancelable.
  }
}

export function createCatalogEtagFetch(options: CatalogEtagFetchOptions): typeof globalThis.fetch {
  const baseUrl = new URL(options.baseUrl);
  const baseFetch: typeof globalThis.fetch =
    options.fetch ?? ((input, init) => globalThis.fetch(input, init));
  const maxEntries = Math.max(1, Math.floor(options.maxEntries ?? DEFAULT_MAX_ENTRIES));
  const maxEntryBytes = Math.max(1, Math.floor(options.maxEntryBytes ?? DEFAULT_MAX_ENTRY_BYTES));
  const maxTotalBytes = Math.max(1, Math.floor(options.maxTotalBytes ?? DEFAULT_MAX_TOTAL_BYTES));
  const cache = new Map<string, CacheEntry>();
  let totalBytes = 0;

  const forget = (key: string) => {
    const existing = cache.get(key);
    if (!existing) return;
    totalBytes -= existing.size;
    cache.delete(key);
  };

  const remember = (key: string, entry: CacheEntry) => {
    forget(key);
    if (entry.size > maxEntryBytes || entry.size > maxTotalBytes) return;
    cache.set(key, entry);
    totalBytes += entry.size;
    while (cache.size > maxEntries || totalBytes > maxTotalBytes) {
      const oldest = cache.keys().next().value;
      if (oldest === undefined) break;
      const evicted = cache.get(oldest);
      if (evicted) totalBytes -= evicted.size;
      cache.delete(oldest);
    }
  };

  return async (input, init) => {
    const url = resolveUrl(input, baseUrl);
    if (!url || url.origin !== baseUrl.origin) return baseFetch(input, init);
    if (requestMethod(input, init) !== "GET") return baseFetch(input, init);
    if (!CATALOG_PATHS.has(url.pathname)) return baseFetch(input, init);

    const headers = requestHeaders(input, init);
    const key = cacheKey(url, headers, requestCredentials(input, init));
    const cached = cache.get(key);
    const useConditional = cached !== undefined && !headers.has("if-none-match");

    let forwardedInit = init;
    if (cached && useConditional) {
      const conditionalHeaders = new Headers(headers);
      conditionalHeaders.set("if-none-match", cached.etag);
      forwardedInit = { ...init, headers: conditionalHeaders };
    }

    const response = await baseFetch(input, forwardedInit);
    if (!isSameOriginResponse(response, baseUrl)) return response;

    if (response.status === 304 && cached && useConditional) {
      discardBody(response);
      const headersFrom304 = new Headers(cached.headers);
      response.headers.forEach((value, name) => {
        if (!EXCLUDED_RESPONSE_HEADERS.has(name.toLowerCase())) {
          headersFrom304.set(name, value);
        }
      });
      const etag = etagOf(response) ?? cached.etag;
      headersFrom304.set("etag", etag);
      remember(key, {
        etag,
        body: cached.body,
        headers: headersFrom304,
        size: cached.size,
      });
      return new Response(cached.body.slice(0), {
        status: 200,
        statusText: "OK",
        headers: headersFrom304,
      });
    }

    if (response.status !== 200 || isStreamResponse(response)) return response;

    const etag = etagOf(response);
    if (!etag) {
      // Un 200 sin ETag no se cachea y, si había una entrada previa, se invalida.
      forget(key);
      return response;
    }

    const declaredLength = contentLength(response);
    if (
      declaredLength !== null &&
      (declaredLength > maxEntryBytes || declaredLength > maxTotalBytes)
    ) {
      forget(key);
      return response;
    }

    try {
      const body = await readLimitedBody(response.clone(), Math.min(maxEntryBytes, maxTotalBytes));
      if (!body) {
        forget(key);
        return response;
      }
      remember(key, {
        etag,
        body,
        headers: storedHeaders(response),
        size: body.byteLength,
      });
    } catch {
      // Si la respuesta no se puede clonar/leer, se devuelve la original sin cachear.
      forget(key);
    }
    return response;
  };
}
