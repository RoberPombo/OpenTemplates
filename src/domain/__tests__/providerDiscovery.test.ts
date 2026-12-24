// @vitest-environment node
import { describe, expect, test } from "vitest";
import {
  cleanProviderDiscovery,
  isProviderDiscoveryFormat,
  withProviderDiscovery,
} from "../profiles/providerDiscovery";

describe("descubrimiento de modelos del perfil", () => {
  test("valida los formatos que entiende opencode 2.6", () => {
    expect(isProviderDiscoveryFormat("openai")).toBe(true);
    expect(isProviderDiscoveryFormat("openrouter")).toBe(true);
    expect(isProviderDiscoveryFormat("litellm")).toBe(true);
    expect(isProviderDiscoveryFormat("anthropic")).toBe(false);
    expect(isProviderDiscoveryFormat("")).toBe(false);
  });

  test("añadir, cambiar y quitar conserva el resto de proveedores", () => {
    const base = { ollama: "openai" as const };
    expect(withProviderDiscovery(base, "vllm", "litellm")).toEqual({
      ollama: "openai",
      vllm: "litellm",
    });
    expect(withProviderDiscovery(base, "ollama", "")).toEqual({});
    expect(base).toEqual({ ollama: "openai" });
  });

  test("limpia ids vacíos, recorta espacios y descarta formatos desconocidos", () => {
    expect(
      cleanProviderDiscovery({
        " ollama ": "openai",
        "  ": "litellm",
        vllm: "desconocido" as never,
      }),
    ).toEqual({ ollama: "openai" });
  });
});
