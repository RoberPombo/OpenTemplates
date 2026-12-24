import { describe, expect, test } from "vitest";
import libRs from "../../src-tauri/src/lib.rs?raw";
// oxlint-disable-next-line import/default -- Vite ?raw exporta el fuente como default
import tauriCommandsSource from "../data/tauriCommands.ts?raw";

function registeredCommands(source: string): string[] {
  const block = source.match(/tauri::generate_handler!\[([\s\S]*?)\]/)?.[1];
  if (!block) throw new Error("No se encontró tauri::generate_handler! en lib.rs");
  return [...block.matchAll(/([A-Za-z0-9_]+)::([A-Za-z0-9_]+)/g)].map((match) => match[2]!);
}

function invokedCommands(source: string): string[] {
  return [...source.matchAll(/invoke\s*(?:<[^(]*>)?\s*\(\s*["']([^"']+)["']/g)].map(
    (match) => match[1]!,
  );
}

describe("paridad de comandos Tauri", () => {
  test("los comandos registrados en lib.rs coinciden 1:1 con los invocados por tauriCommands", () => {
    const registered = registeredCommands(libRs);
    const invoked = invokedCommands(tauriCommandsSource);
    expect(registered.length).toBeGreaterThan(0);
    expect(new Set(registered).size).toBe(registered.length);
    expect(new Set(invoked).size).toBe(invoked.length);
    expect([...invoked].sort()).toEqual([...registered].sort());
  });

  test("no quedan comandos huérfanos ni nombres rotos", () => {
    const registered = new Set(registeredCommands(libRs));
    const invoked = new Set(invokedCommands(tauriCommandsSource));
    expect([...invoked].filter((name) => !registered.has(name))).toEqual([]);
    expect([...registered].filter((name) => !invoked.has(name))).toEqual([]);
  });
});
