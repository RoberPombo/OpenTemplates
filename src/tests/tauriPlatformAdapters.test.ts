// @vitest-environment jsdom
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

const mocks = vi.hoisted(() => ({
  invoke: vi.fn(),
  isPermissionGranted: vi.fn(),
  requestPermission: vi.fn(),
  sendNotification: vi.fn(),
  openDialog: vi.fn(),
  getVersion: vi.fn(),
  relaunch: vi.fn(),
  checkUpdate: vi.fn(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => mocks.invoke(...args),
}));
vi.mock("@tauri-apps/plugin-notification", () => ({
  isPermissionGranted: (...args: unknown[]) => mocks.isPermissionGranted(...args),
  requestPermission: (...args: unknown[]) => mocks.requestPermission(...args),
  sendNotification: (...args: unknown[]) => mocks.sendNotification(...args),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: (...args: unknown[]) => mocks.openDialog(...args),
}));
vi.mock("@tauri-apps/api/app", () => ({
  getVersion: (...args: unknown[]) => mocks.getVersion(...args),
}));
vi.mock("@tauri-apps/plugin-process", () => ({
  relaunch: (...args: unknown[]) => mocks.relaunch(...args),
}));
vi.mock("@tauri-apps/plugin-updater", () => ({
  check: (...args: unknown[]) => mocks.checkUpdate(...args),
}));

import { TauriFolderPicker } from "../data/TauriFolderPicker";
import { TauriNotificationGateway } from "../data/TauriNotificationGateway";
import { TauriSessionFiles } from "../data/TauriSessionFiles";
import { TauriUpdateGateway } from "../data/TauriUpdateGateway";

function setTauriRuntime(enabled: boolean) {
  const win = window as unknown as Record<string, unknown>;
  if (enabled) win["__TAURI_INTERNALS__"] = {};
  else delete win["__TAURI_INTERNALS__"];
}

beforeEach(() => {
  for (const mock of Object.values(mocks)) mock.mockReset();
  setTauriRuntime(false);
});

afterEach(() => {
  setTauriRuntime(false);
});

describe("TauriSessionFiles", () => {
  test("save pide ticket, escribe con el token y distingue saved/exists/cancelled", async () => {
    const files = new TauriSessionFiles();
    mocks.invoke
      .mockResolvedValueOnce({ path: "/tmp/sesion.json", token: "tok-1" })
      .mockResolvedValueOnce(true);
    await expect(
      files.save({ suggestedName: "sesion.json", contents: "{}", format: "json" }),
    ).resolves.toEqual({ status: "saved", path: "/tmp/sesion.json" });
    expect(mocks.invoke).toHaveBeenNthCalledWith(1, "begin_session_file", {
      mode: "write",
      suggestedName: "sesion.json",
      format: "json",
    });
    expect(mocks.invoke).toHaveBeenNthCalledWith(2, "write_text_file", {
      path: "/tmp/sesion.json",
      contents: "{}",
      overwrite: false,
      token: "tok-1",
    });

    mocks.invoke
      .mockResolvedValueOnce({ path: "/tmp/existe.json", token: "tok-2" })
      .mockResolvedValueOnce(false);
    await expect(
      files.save({ suggestedName: "existe.json", contents: "x", overwrite: true }),
    ).resolves.toEqual({ status: "exists", path: "/tmp/existe.json" });
    expect(mocks.invoke).toHaveBeenNthCalledWith(4, "write_text_file", {
      path: "/tmp/existe.json",
      contents: "x",
      overwrite: true,
      token: "tok-2",
    });

    mocks.invoke.mockReset();
    mocks.invoke.mockResolvedValueOnce(null);
    await expect(files.save({ suggestedName: "cancel.json", contents: "x" })).resolves.toEqual({
      status: "cancelled",
    });
    expect(mocks.invoke).toHaveBeenCalledTimes(1);
  });

  test("open pide ticket de lectura y lee con el token; null si se cancela", async () => {
    const files = new TauriSessionFiles();
    mocks.invoke
      .mockResolvedValueOnce({ path: "/tmp/sesion.md", token: "tok-read" })
      .mockResolvedValueOnce("# contenido");
    await expect(files.open()).resolves.toEqual({
      path: "/tmp/sesion.md",
      contents: "# contenido",
    });
    expect(mocks.invoke).toHaveBeenNthCalledWith(1, "begin_session_file", {
      mode: "read",
      suggestedName: undefined,
      format: undefined,
    });
    expect(mocks.invoke).toHaveBeenNthCalledWith(2, "read_text_file", {
      path: "/tmp/sesion.md",
      token: "tok-read",
    });

    mocks.invoke.mockReset();
    mocks.invoke.mockResolvedValueOnce(null);
    await expect(files.open()).resolves.toBeNull();
    expect(mocks.invoke).toHaveBeenCalledTimes(1);
  });

  test("propaga errores del comando de ticket", async () => {
    mocks.invoke.mockRejectedValueOnce(new Error("ticket caducado"));
    await expect(new TauriSessionFiles().open()).rejects.toThrow("ticket caducado");
  });
});

describe("TauriNotificationGateway", () => {
  test("fuera de Tauri degrada a no-op sin llamar al plugin", async () => {
    const gateway = new TauriNotificationGateway();
    await expect(gateway.requestPermission()).resolves.toBe("unsupported");
    await gateway.notify({ title: "T", body: "B", workspaceId: "w1" });
    expect(mocks.isPermissionGranted).not.toHaveBeenCalled();
    expect(mocks.requestPermission).not.toHaveBeenCalled();
    expect(mocks.sendNotification).not.toHaveBeenCalled();
  });

  test("en Tauri concede permiso si ya está concedido o lo solicita", async () => {
    setTauriRuntime(true);
    const gateway = new TauriNotificationGateway();
    mocks.isPermissionGranted.mockResolvedValueOnce(true);
    await expect(gateway.requestPermission()).resolves.toBe("granted");
    expect(mocks.requestPermission).not.toHaveBeenCalled();

    mocks.isPermissionGranted.mockResolvedValueOnce(false);
    mocks.requestPermission.mockResolvedValueOnce("denied");
    await expect(gateway.requestPermission()).resolves.toBe("denied");
    expect(mocks.requestPermission).toHaveBeenCalledTimes(1);
  });

  test("errores del plugin se traducen a unsupported o se ignoran", async () => {
    setTauriRuntime(true);
    const gateway = new TauriNotificationGateway();
    mocks.isPermissionGranted.mockRejectedValueOnce(new Error("plugin roto"));
    await expect(gateway.requestPermission()).resolves.toBe("unsupported");

    mocks.isPermissionGranted.mockRejectedValueOnce(new Error("plugin roto"));
    await expect(
      gateway.notify({ title: "T", body: "B", workspaceId: "w2" }),
    ).resolves.toBeUndefined();
  });

  test("solo notifica si hay permiso y envía grupo del workspace", async () => {
    setTauriRuntime(true);
    const gateway = new TauriNotificationGateway();
    mocks.isPermissionGranted.mockResolvedValueOnce(false);
    await gateway.notify({ title: "T", body: "B", workspaceId: "w1" });
    expect(mocks.sendNotification).not.toHaveBeenCalled();

    mocks.isPermissionGranted.mockResolvedValueOnce(true);
    await gateway.notify({ title: "Listo", body: "Turno terminado", workspaceId: "w9" });
    expect(mocks.sendNotification).toHaveBeenCalledWith({
      title: "Listo",
      body: "Turno terminado",
      group: "w9",
    });
  });
});

describe("TauriFolderPicker", () => {
  test("devuelve la ruta elegida y pasa el título al diálogo nativo", async () => {
    mocks.openDialog.mockResolvedValueOnce("/tmp/repo");
    await expect(new TauriFolderPicker().pickDirectory("Elegir repo")).resolves.toBe("/tmp/repo");
    expect(mocks.openDialog).toHaveBeenCalledWith({
      directory: true,
      multiple: false,
      title: "Elegir repo",
    });
  });

  test("cualquier resultado que no sea string se normaliza a null", async () => {
    const picker = new TauriFolderPicker();
    for (const result of [null, undefined, ["/tmp/a"], { path: "/tmp" }]) {
      mocks.openDialog.mockResolvedValueOnce(result);
      await expect(picker.pickDirectory("t")).resolves.toBeNull();
    }
  });
});

describe("TauriUpdateGateway", () => {
  test("check devuelve null si no hay update o falla la red", async () => {
    const gateway = new TauriUpdateGateway();
    mocks.checkUpdate.mockResolvedValueOnce(null);
    await expect(gateway.check()).resolves.toBeNull();

    mocks.checkUpdate.mockRejectedValueOnce(new Error("sin red"));
    await expect(gateway.check()).resolves.toBeNull();
  });

  test("check mapea versión, notas y usa currentVersion o getVersion", async () => {
    const gateway = new TauriUpdateGateway();
    mocks.checkUpdate.mockResolvedValueOnce({
      currentVersion: "0.2.4",
      version: "0.3.0",
      body: "Cambios",
    });
    await expect(gateway.check()).resolves.toEqual({
      currentVersion: "0.2.4",
      version: "0.3.0",
      notes: "Cambios",
    });
    expect(mocks.getVersion).not.toHaveBeenCalled();

    mocks.checkUpdate.mockResolvedValueOnce({ version: "0.3.0" });
    mocks.getVersion.mockResolvedValueOnce("0.2.4");
    await expect(gateway.check()).resolves.toEqual({
      currentVersion: "0.2.4",
      version: "0.3.0",
      notes: undefined,
    });
    expect(mocks.getVersion).toHaveBeenCalledTimes(1);
  });

  test("install informa de éxito, ausencia de update y errores normalizados", async () => {
    const gateway = new TauriUpdateGateway();
    mocks.checkUpdate.mockResolvedValueOnce(null);
    await expect(gateway.install()).resolves.toEqual({
      ok: false,
      error: "No hay ninguna actualización pendiente",
    });

    const downloadAndInstall = vi.fn(async () => undefined);
    mocks.checkUpdate.mockResolvedValueOnce({ downloadAndInstall });
    await expect(gateway.install()).resolves.toEqual({ ok: true });
    expect(downloadAndInstall).toHaveBeenCalledTimes(1);

    mocks.checkUpdate.mockRejectedValueOnce(new Error("firma inválida"));
    await expect(gateway.install()).resolves.toEqual({ ok: false, error: "firma inválida" });

    mocks.checkUpdate.mockRejectedValueOnce("fallo de texto");
    await expect(gateway.install()).resolves.toEqual({ ok: false, error: "fallo de texto" });
  });

  test("restart relanza la aplicación", async () => {
    mocks.relaunch.mockResolvedValueOnce(undefined);
    await new TauriUpdateGateway().restart();
    expect(mocks.relaunch).toHaveBeenCalledTimes(1);
  });
});
