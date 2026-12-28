// @vitest-environment jsdom
import { describe, expect, test, vi } from "vitest";
import { createCatalogEtagFetch } from "../data/catalogEtagFetch";

const BASE_URL = "http://127.0.0.1:4096";

type FetchCall = {
  input: RequestInfo | URL;
  init?: RequestInit;
};

function callHeaders(call: FetchCall | undefined): Headers {
  return new Headers(call?.init?.headers);
}

function jsonResponse(body: unknown, etag?: string, status = 200): Response {
  const headers = new Headers({ "content-type": "application/json" });
  if (etag) headers.set("etag", etag);
  return new Response(JSON.stringify(body), { status, headers });
}

function notModified(etag?: string): Response {
  const headers = new Headers();
  if (etag) headers.set("etag", etag);
  return new Response(null, { status: 304, headers });
}

function queuedFetch(responses: Array<() => Response>) {
  const calls: FetchCall[] = [];
  const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
    calls.push({ input, init });
    const next = responses.shift();
    if (!next) throw new Error("fetch inesperado en el test");
    return next();
  });
  return {
    fetch: fetch as unknown as typeof globalThis.fetch,
    calls,
  };
}

function get(fetch: typeof globalThis.fetch, path: string, init?: RequestInit) {
  return fetch(new URL(`${BASE_URL}${path}`), { method: "GET", ...init });
}

describe("caché condicional ETag/304 de catálogos", () => {
  test("un 200 con ETag se cachea y el 304 reconstruye un 200 con el cuerpo", async () => {
    const fake = queuedFetch([
      () => jsonResponse({ data: [{ id: "m1" }] }, '"v1"'),
      () => notModified(),
    ]);
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch: fake.fetch });

    const first = await get(catalogFetch, "/api/model?location=a", {
      headers: { authorization: "Basic abc" },
    });
    expect(first.status).toBe(200);
    expect(await first.json()).toEqual({ data: [{ id: "m1" }] });
    expect(callHeaders(fake.calls[0]).get("if-none-match")).toBeNull();
    expect(callHeaders(fake.calls[0]).get("authorization")).toBe("Basic abc");

    const second = await get(catalogFetch, "/api/model?location=a", {
      headers: { authorization: "Basic abc" },
    });
    expect(second.status).toBe(200);
    expect(await second.json()).toEqual({ data: [{ id: "m1" }] });
    expect(second.headers.get("content-type")).toContain("application/json");
    expect(second.headers.get("etag")).toBe('"v1"');
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBe('"v1"');
    expect(callHeaders(fake.calls[1]).get("authorization")).toBe("Basic abc");
  });

  test("una respuesta que supera el tope de bytes no se cachea", async () => {
    const big = JSON.stringify({ data: "x".repeat(200) });
    const calls: FetchCall[] = [];
    const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ input, init });
      return new Response(big, {
        status: 200,
        headers: { "content-type": "application/json", etag: `"v${calls.length}"` },
      });
    }) as unknown as typeof globalThis.fetch;
    const catalogFetch = createCatalogEtagFetch({
      baseUrl: BASE_URL,
      fetch,
      maxEntryBytes: 64,
    });

    const first = await get(catalogFetch, "/api/model");
    expect(first.status).toBe(200);
    expect(await first.json()).toEqual({ data: "x".repeat(200) });
    await get(catalogFetch, "/api/model");
    expect(callHeaders(calls[1]).get("if-none-match")).toBeNull();
  });

  test("content-length por encima del tope evita clonar y cachear el cuerpo", async () => {
    const fake = queuedFetch([
      () =>
        new Response('{"ok":true}', {
          status: 200,
          headers: {
            "content-type": "application/json",
            etag: '"declarado"',
            "content-length": "9999",
          },
        }),
      () => jsonResponse({ ok: true }, '"declarado"'),
    ]);
    const catalogFetch = createCatalogEtagFetch({
      baseUrl: BASE_URL,
      fetch: fake.fetch,
      maxEntryBytes: 256,
    });

    const first = await get(catalogFetch, "/api/config");
    expect(first.status).toBe(200);
    expect(await first.json()).toEqual({ ok: true });
    await get(catalogFetch, "/api/config");
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBeNull();
  });

  test("un cuerpo sin content-length se corta al leerlo y no se cachea si supera el tope", async () => {
    let pulls = 0;
    const chunk = "x".repeat(16);
    const totalChunks = 50;
    const first = () =>
      new Response(
        new ReadableStream({
          pull(controller) {
            pulls += 1;
            if (pulls > totalChunks) {
              controller.close();
              return;
            }
            controller.enqueue(new TextEncoder().encode(chunk));
          },
        }),
        {
          status: 200,
          headers: { "content-type": "application/json", etag: '"grande"' },
        },
      );
    const fake = queuedFetch([first, () => jsonResponse({ ok: true }, '"pequeno"')]);
    const catalogFetch = createCatalogEtagFetch({
      baseUrl: BASE_URL,
      fetch: fake.fetch,
      maxEntryBytes: 64,
    });

    const response = await get(catalogFetch, "/api/config");
    expect(response.status).toBe(200);
    expect(pulls).toBeLessThan(10);
    expect(await response.text()).toBe(chunk.repeat(totalChunks));

    const next = await get(catalogFetch, "/api/config");
    expect(await next.json()).toEqual({ ok: true });
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBeNull();
  });

  test("el tope total de bytes desaloja la entrada más antigua", async () => {
    const calls: FetchCall[] = [];
    const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ input, init });
      return jsonResponse({ n: calls.length }, `"etag-${calls.length}"`);
    }) as unknown as typeof globalThis.fetch;
    const catalogFetch = createCatalogEtagFetch({
      baseUrl: BASE_URL,
      fetch,
      maxEntries: 10,
      maxTotalBytes: 10,
    });

    await get(catalogFetch, "/api/model");
    await get(catalogFetch, "/api/provider");
    await get(catalogFetch, "/api/model");
    expect(callHeaders(calls[2]).get("if-none-match")).toBeNull();
  });

  test("un cuerpo distinto invalida y actualiza el ETag cacheado", async () => {
    const fake = queuedFetch([
      () => jsonResponse({ version: 1 }, '"v1"'),
      () => notModified(),
      () => jsonResponse({ version: 2 }, '"v2"'),
      () => notModified(),
    ]);
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch: fake.fetch });

    expect(await (await get(catalogFetch, "/api/config")).json()).toEqual({ version: 1 });
    expect(await (await get(catalogFetch, "/api/config")).json()).toEqual({ version: 1 });
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBe('"v1"');

    const updated = await get(catalogFetch, "/api/config");
    expect(updated.status).toBe(200);
    expect(await updated.json()).toEqual({ version: 2 });
    expect(callHeaders(fake.calls[2]).get("if-none-match")).toBe('"v1"');

    const revalidated = await get(catalogFetch, "/api/config");
    expect(revalidated.status).toBe(200);
    expect(await revalidated.json()).toEqual({ version: 2 });
    expect(callHeaders(fake.calls[3]).get("if-none-match")).toBe('"v2"');
  });

  test("un 200 sin ETag no se cachea", async () => {
    const fake = queuedFetch([() => jsonResponse({ n: 1 }), () => jsonResponse({ n: 2 })]);
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch: fake.fetch });

    expect(await (await get(catalogFetch, "/api/agent")).json()).toEqual({ n: 1 });
    expect(await (await get(catalogFetch, "/api/agent")).json()).toEqual({ n: 2 });
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBeNull();
  });

  test("un error no se cachea aunque traiga ETag", async () => {
    const fake = queuedFetch([
      () => jsonResponse({ error: "boom" }, '"err"', 500),
      () => jsonResponse({ ok: true }, '"ok"'),
    ]);
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch: fake.fetch });

    const failed = await get(catalogFetch, "/api/skill");
    expect(failed.status).toBe(500);
    const ok = await get(catalogFetch, "/api/skill");
    expect(ok.status).toBe(200);
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBeNull();
  });

  test("peticiones no-GET y rutas fuera de la lista blanca no se cachean", async () => {
    const calls: FetchCall[] = [];
    const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ input, init });
      return jsonResponse({ ok: true }, `"${calls.length}"`);
    }) as unknown as typeof globalThis.fetch;
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch });

    await catalogFetch(new URL(`${BASE_URL}/api/model`), { method: "POST" });
    await get(catalogFetch, "/api/model");
    await get(catalogFetch, "/api/session");
    await get(catalogFetch, "/api/model/default");

    expect(calls).toHaveLength(4);
    expect(calls.every((call) => callHeaders(call).get("if-none-match") === null)).toBe(true);
    expect(calls[0]?.init?.method).toBe("POST");
  });

  test("el límite de entradas desaloja la más antigua y mantiene el resto", async () => {
    const calls: FetchCall[] = [];
    const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ input, init });
      return jsonResponse({ ok: true }, `"etag-${calls.length}"`);
    }) as unknown as typeof globalThis.fetch;
    const catalogFetch = createCatalogEtagFetch({
      baseUrl: BASE_URL,
      fetch,
      maxEntries: 2,
    });

    await get(catalogFetch, "/api/model");
    await get(catalogFetch, "/api/provider");
    await get(catalogFetch, "/api/config");
    // Con 2 entradas, `/api/model` fue desalojada por `/api/config`.
    await get(catalogFetch, "/api/model");
    expect(callHeaders(calls[3]).get("if-none-match")).toBeNull();
    // `/api/provider` salió al insertar `/api/model`; `/api/config` sigue cacheada.
    await get(catalogFetch, "/api/config");
    expect(callHeaders(calls[4]).get("if-none-match")).toBe('"etag-3"');
    await get(catalogFetch, "/api/provider");
    expect(callHeaders(calls[5]).get("if-none-match")).toBeNull();
  });

  test("el stream `/api/event` no se intercepta ni se cachea", async () => {
    const calls: FetchCall[] = [];
    const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ input, init });
      return new Response("data: ping\n\n", {
        status: 200,
        headers: { "content-type": "text/event-stream", etag: '"stream"' },
      });
    }) as unknown as typeof globalThis.fetch;
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch });

    const first = await get(catalogFetch, "/api/event");
    const second = await get(catalogFetch, "/api/event");
    expect(await first.text()).toBe("data: ping\n\n");
    expect(await second.text()).toBe("data: ping\n\n");
    expect(callHeaders(calls[0]).get("if-none-match")).toBeNull();
    expect(callHeaders(calls[1]).get("if-none-match")).toBeNull();
  });

  test("credenciales distintas no comparten caché y otro origen no se toca", async () => {
    const fake = queuedFetch([
      () => jsonResponse({ who: "a" }, '"a"'),
      () => jsonResponse({ who: "b" }, '"b"'),
      () => notModified(),
      () => jsonResponse({ who: "externo" }, '"ext"'),
    ]);
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch: fake.fetch });

    expect(
      await (
        await get(catalogFetch, "/api/project", {
          headers: { authorization: "Basic A" },
        })
      ).json(),
    ).toEqual({ who: "a" });

    expect(
      await (
        await get(catalogFetch, "/api/project", {
          headers: { authorization: "Basic B" },
        })
      ).json(),
    ).toEqual({ who: "b" });
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBeNull();

    const cachedAgain = await get(catalogFetch, "/api/project", {
      headers: { authorization: "Basic A" },
    });
    expect(await cachedAgain.json()).toEqual({ who: "a" });
    expect(callHeaders(fake.calls[2]).get("if-none-match")).toBe('"a"');

    const external = await catalogFetch(new URL("https://otro.example/api/project"), {
      method: "GET",
      headers: { authorization: "Basic A" },
    });
    expect(await external.json()).toEqual({ who: "externo" });
    expect(callHeaders(fake.calls[3]).get("if-none-match")).toBeNull();
  });

  test("acepta un objeto Request como entrada", async () => {
    const fake = queuedFetch([() => jsonResponse({ ok: 1 }, '"req-1"'), () => notModified()]);
    const catalogFetch = createCatalogEtagFetch({ baseUrl: BASE_URL, fetch: fake.fetch });

    const first = await catalogFetch(
      new Request(`${BASE_URL}/api/config`, {
        headers: { authorization: "Basic req" },
      }),
    );
    expect(first.status).toBe(200);
    expect(await first.json()).toEqual({ ok: 1 });

    const second = await catalogFetch(
      new Request(`${BASE_URL}/api/config`, {
        headers: { authorization: "Basic req" },
      }),
    );
    expect(second.status).toBe(200);
    expect(await second.json()).toEqual({ ok: 1 });
    expect(callHeaders(fake.calls[1]).get("if-none-match")).toBe('"req-1"');
    expect(callHeaders(fake.calls[1]).get("authorization")).toBe("Basic req");
  });
});
