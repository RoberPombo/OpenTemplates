// @vitest-environment jsdom
import { afterEach, describe, expect, test, vi } from "vitest";
import { WindowConfirmDialog } from "../data/WindowConfirmDialog";

const dialog = new WindowConfirmDialog();

afterEach(() => {
  vi.restoreAllMocks();
});

describe("WindowConfirmDialog", () => {
  test("resuelve true/false cuando window.confirm es síncrono (navegador)", async () => {
    vi.spyOn(window, "confirm").mockReturnValue(true);
    await expect(dialog.confirm("¿Sí?")).resolves.toBe(true);
    vi.spyOn(window, "confirm").mockReturnValue(false);
    await expect(dialog.confirm("¿No?")).resolves.toBe(false);
  });

  test("espera la Promise de Tauri y respeta cancelar", async () => {
    vi.spyOn(window, "confirm").mockImplementation(
      () => Promise.resolve(false) as unknown as boolean,
    );
    await expect(dialog.confirm("¿Cancelar?")).resolves.toBe(false);
    vi.spyOn(window, "confirm").mockImplementation(
      () => Promise.resolve(true) as unknown as boolean,
    );
    await expect(dialog.confirm("¿Aceptar?")).resolves.toBe(true);
  });
});
