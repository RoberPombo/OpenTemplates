import { describe, expect, test, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { useUpdater } from "../useUpdater";
import type { InstallResult, UpdateInfo } from "../../../domain/repositories/UpdateGateway";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((settle) => {
    resolve = settle;
  });
  return { promise, resolve };
}

function setup(
  options: {
    check?: () => Promise<UpdateInfo | null>;
    install?: () => Promise<InstallResult>;
  } = {},
) {
  const updates = {
    check: vi.fn(options.check ?? (async () => null)),
    install: vi.fn(options.install ?? (async () => ({ ok: true as const }))),
    restart: vi.fn(async () => undefined),
  };
  const root = new CompositionRoot({ updates });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <AppProvider root={root}>{children}</AppProvider>
  );
  const view = renderHook(() => useUpdater(), { wrapper });
  return { updates, ...view };
}

describe("useUpdater", () => {
  test("expone la actualización disponible al arrancar", async () => {
    const info: UpdateInfo = { currentVersion: "0.2.4", version: "0.3.0", notes: "Novedades" };
    const { updates, result } = setup({ check: async () => info });

    await waitFor(() => expect(result.current.update).toEqual(info));
    expect(result.current.installing).toBe(false);
    expect(result.current.installed).toBe(false);
    expect(result.current.error).toBeNull();
    expect(updates.check).toHaveBeenCalledTimes(1);
  });

  test("sin actualización deja el estado vacío", async () => {
    const { result } = setup({ check: async () => null });
    await act(async () => {
      await Promise.resolve();
      await Promise.resolve();
    });
    expect(result.current.update).toBeNull();
  });

  test("instala correctamente, permite reiniciar y descartar", async () => {
    const info: UpdateInfo = { currentVersion: "0.2.4", version: "0.3.0" };
    let resolveInstall: ((result: InstallResult) => void) | null = null;
    const { result, updates } = setup({
      check: async () => info,
      install: () =>
        new Promise<InstallResult>((resolve) => {
          resolveInstall = resolve;
        }),
    });
    await waitFor(() => expect(result.current.update).toEqual(info));

    let pending: Promise<void> | undefined;
    act(() => {
      pending = result.current.install();
    });
    expect(result.current.installing).toBe(true);
    expect(result.current.error).toBeNull();

    await act(async () => {
      resolveInstall?.({ ok: true });
      await pending;
    });
    expect(result.current.installing).toBe(false);
    expect(result.current.installed).toBe(true);

    act(() => result.current.restart());
    expect(updates.restart).toHaveBeenCalledTimes(1);

    act(() => result.current.dismiss());
    expect(result.current.update).toBeNull();
    expect(result.current.installed).toBe(false);
    expect(result.current.error).toBeNull();
  });

  test("muestra el error de instalación y limpia al reintentar", async () => {
    const info: UpdateInfo = { currentVersion: "0.2.4", version: "0.3.0" };
    const install = vi
      .fn<() => Promise<InstallResult>>()
      .mockResolvedValueOnce({ ok: false, error: "firma inválida" })
      .mockResolvedValueOnce({ ok: true });
    const { result } = setup({ check: async () => info, install });

    await waitFor(() => expect(result.current.update).toEqual(info));
    await act(async () => {
      await result.current.install();
    });
    expect(result.current.error).toBe("firma inválida");
    expect(result.current.installed).toBe(false);
    expect(result.current.installing).toBe(false);

    await act(async () => {
      await result.current.install();
    });
    expect(result.current.error).toBeNull();
    expect(result.current.installed).toBe(true);
  });

  test("al desmontar antes de resolver la comprobación no actualiza estado", async () => {
    const check = deferred<UpdateInfo | null>();
    const { unmount, result } = setup({
      check: () => check.promise,
    });
    expect(result.current.update).toBeNull();
    unmount();
    check.resolve({ currentVersion: "1", version: "2" });
    await Promise.resolve();
    expect(result.current.update).toBeNull();
  });
});
