// @vitest-environment jsdom
import { afterEach, describe, expect, test, vi } from "vitest";
import { createChatGateway } from "../data/OpencodeChatGateway";
import type { ServerInfo } from "../types";

const BASE_URL = "http://127.0.0.1:4096";

function serverInfo(): ServerInfo {
  return {
    workspaceId: "ws-1",
    baseUrl: BASE_URL,
    password: "secreto",
    port: 4096,
    pid: 1234,
  };
}

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("OpencodeChatGateway con caché ETag", () => {
  test("reutiliza el catálogo cacheado ante un 304 manteniendo la auth del SDK", async () => {
    const calls: Array<{ input: RequestInfo | URL; init?: RequestInit }> = [];
    const payload = {
      location: { directory: "/tmp/demo" },
      data: [{ providerID: "proveedor", id: "modelo", name: "Modelo" }],
    };
    const fetch = vi.fn(async (input: RequestInfo | URL, init?: RequestInit) => {
      calls.push({ input, init });
      if (calls.length === 1) {
        return new Response(JSON.stringify(payload), {
          status: 200,
          headers: { "content-type": "application/json", etag: '"modelos-1"' },
        });
      }
      return new Response(null, { status: 304 });
    });
    vi.stubGlobal("fetch", fetch);

    const gateway = createChatGateway(serverInfo());
    const first = await gateway.model.list({ location: { directory: "/tmp/demo" } });
    const second = await gateway.model.list({ location: { directory: "/tmp/demo" } });

    expect(first.data).toHaveLength(1);
    expect(first.data[0]).toMatchObject({ providerID: "proveedor", id: "modelo", name: "Modelo" });
    expect(second).toEqual(first);
    expect(calls).toHaveLength(2);
    const expectedAuth = `Basic ${btoa("opencode:secreto")}`;
    expect(new Headers(calls[0]?.init?.headers).get("authorization")).toBe(expectedAuth);
    expect(new Headers(calls[0]?.init?.headers).get("if-none-match")).toBeNull();
    expect(new Headers(calls[1]?.init?.headers).get("authorization")).toBe(expectedAuth);
    expect(new Headers(calls[1]?.init?.headers).get("if-none-match")).toBe('"modelos-1"');
  });
});
