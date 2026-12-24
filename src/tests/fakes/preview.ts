import { vi } from "vitest";
import type { PreviewGateway } from "../../domain/repositories/PreviewGateway";
import type { PreviewProbe } from "../../domain/preview/preview";
import type { PreviewProxySession } from "../../domain/preview/element";
import type { Preferences } from "../../domain/repositories/Preferences";

/** Preferencias en memoria para componentes que las reciben por props. */ export function makePreferences(
  initial: Record<string, string> = {},
) {
  const store = new Map(Object.entries(initial));
  const preferences: Preferences = {
    get: (key) => store.get(key) ?? null,
    set: (key, value) => {
      store.set(key, value);
    },
    remove: (key) => {
      store.delete(key);
    },
  };
  return { preferences, store };
}

/** Gateway de preview fake: devuelve sondeos en orden o el que fije el test. */
export function makePreviewGateway(
  options: {
    probes?: PreviewProbe[];
    probe?: (url: string) => PreviewProbe | Promise<PreviewProbe>;
    probeError?: unknown;
    openError?: unknown;
    startElementPicker?: (url: string, appOrigin: string) => Promise<PreviewProxySession>;
    stopElementPicker?: (token: string) => Promise<void>;
  } = {},
) {
  const queue = [...(options.probes ?? [])];
  const fallback: PreviewProbe = {
    ok: true,
    status: 200,
    title: "Demo",
    error: null,
    frameBlocked: false,
    verified: true,
  };
  const probe = vi.fn(async (url: string) => {
    if (options.probeError) throw options.probeError;
    if (options.probe) return options.probe(url);
    return queue.length > 0 ? (queue.shift() as PreviewProbe) : fallback;
  });
  const openExternal = vi.fn(async () => {
    if (options.openError) throw options.openError;
  });
  const startElementPicker = vi.fn(async (url: string, appOrigin: string) => {
    if (options.startElementPicker) return options.startElementPicker(url, appOrigin);
    return {
      baseUrl: "http://127.0.0.1:1/__ot__/enter?token=tok&to=/",
      token: "tok",
      proxyOrigin: "http://127.0.0.1:1",
      nonce: "nonce",
    } satisfies PreviewProxySession;
  });
  const stopElementPicker = vi.fn(async (token: string) => {
    if (options.stopElementPicker) return options.stopElementPicker(token);
  });
  const gateway: PreviewGateway = { probe, openExternal, startElementPicker, stopElementPicker };
  return { gateway, probe, openExternal, startElementPicker, stopElementPicker };
}

/** Confirmación fake que registra el mensaje y responde lo que fije el test. */
export function makeConfirmDialog(accepted = true) {
  const confirm = vi.fn(async (_message: string) => accepted);
  return { confirm };
}
