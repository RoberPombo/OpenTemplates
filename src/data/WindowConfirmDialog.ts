/** Confirmaciones del webview (window.confirm); en Tauri resuelve asíncrono. */
import type { ConfirmDialog } from "../domain/repositories/Dialogs";

export class WindowConfirmDialog implements ConfirmDialog {
  async confirm(message: string): Promise<boolean> {
    // Tauri devuelve una Promise; en un navegador normal es booleano. `await`
    // cubre ambos sin cambiar el diálogo del webview.
    const result = window.confirm(message) as boolean | Promise<boolean>;
    return await result;
  }
}
