import { describe, expect, test, vi } from "vitest";
import { formatBytes, totalBytes } from "../contexts/gc";
import { CleanupContexts } from "../usecases/CleanupContexts";
import type { ContextGcCandidate } from "../../types";

function candidate(overrides: Partial<ContextGcCandidate> = {}): ContextGcCandidate {
  return {
    hash: "h1",
    root: "/repo",
    sizeBytes: 2048,
    updatedAt: 0,
    staleWorkspaces: [],
    ...overrides,
  };
}

function setup(confirmed = true) {
  const outcome = { deleted: ["h1"], skipped: [], errors: [], freedBytes: 2048 };
  const gateway = {
    candidates: vi.fn(async () => [candidate()]),
    delete: vi.fn(async () => outcome),
    runtime: vi.fn(async () => []),
    lease: vi.fn(async () => undefined),
  };
  const confirm = vi.fn(async () => confirmed);
  const useCase = new CleanupContexts(gateway, { confirm });
  return { gateway, confirm, useCase, outcome };
}

describe("CleanupContexts", () => {
  test("confirmar envía solo las huellas elegidas", async () => {
    const { gateway, confirm, useCase, outcome } = setup();
    const result = await useCase.execute([
      candidate({ hash: "h1" }),
      candidate({ hash: "h2", sizeBytes: 1024 }),
    ]);

    expect(confirm).toHaveBeenCalledWith(expect.stringContaining("2 contextos"), expect.anything());
    expect(confirm).toHaveBeenCalledWith(expect.stringContaining("3.0 kB"), expect.anything());
    expect(gateway.delete).toHaveBeenCalledWith(["h1", "h2"]);
    expect(result).toEqual(outcome);
  });

  test("cancelar la confirmación no llama al gateway", async () => {
    const { gateway, useCase } = setup(false);
    const result = await useCase.execute([candidate()]);

    expect(result).toBeNull();
    expect(gateway.delete).not.toHaveBeenCalled();
  });

  test("sin selección no pide confirmación ni borra", async () => {
    const { gateway, confirm, useCase } = setup();
    expect(await useCase.execute([])).toBeNull();
    expect(confirm).not.toHaveBeenCalled();
    expect(gateway.delete).not.toHaveBeenCalled();
  });
});

describe("context gc — tamaños", () => {
  test("suma y formatea bytes", () => {
    expect(totalBytes([candidate(), candidate({ sizeBytes: 1024 })])).toBe(3072);
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(2048)).toBe("2.0 kB");
    expect(formatBytes(15 * 1024 * 1024)).toBe("15 MB");
  });
});
