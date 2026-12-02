import { act, renderHook } from "@testing-library/react";
import { afterEach, describe, expect, test, vi } from "vitest";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { useContextLease } from "../useContextLease";

afterEach(() => {
  vi.useRealTimers();
});

describe("useContextLease", () => {
  test("da de alta, renueva y libera el lease", async () => {
    vi.useFakeTimers();
    const lease = vi.fn(async () => undefined);
    const root = new CompositionRoot({ contexts: { lease } as never });
    const wrapper = ({ children }: { children: ReactNode }) => (
      <AppProvider root={root}>{children}</AppProvider>
    );
    const { rerender } = renderHook(
      ({ active }) => useContextLease("hash-1", "view:w1", "view", active),
      { wrapper, initialProps: { active: true } },
    );

    await act(async () => {
      await Promise.resolve();
    });
    expect(lease).toHaveBeenLastCalledWith({
      contextHash: "hash-1",
      leaseId: "view:w1",
      reason: "view",
      active: true,
    });

    await act(async () => {
      vi.advanceTimersByTime(60_000);
      await Promise.resolve();
    });
    expect(lease).toHaveBeenCalledTimes(2);

    rerender({ active: false });
    expect(lease).toHaveBeenLastCalledWith({
      contextHash: "hash-1",
      leaseId: "view:w1",
      reason: "view",
      active: false,
    });
  });

  test("sin huella o inactivo no llama al gateway", async () => {
    const lease = vi.fn(async () => undefined);
    const root = new CompositionRoot({ contexts: { lease } as never });
    const wrapper = ({ children }: { children: ReactNode }) => (
      <AppProvider root={root}>{children}</AppProvider>
    );
    renderHook(() => useContextLease(null, "view:w1", "view", true), { wrapper });
    await act(async () => {
      await Promise.resolve();
    });
    expect(lease).not.toHaveBeenCalled();
  });
});
