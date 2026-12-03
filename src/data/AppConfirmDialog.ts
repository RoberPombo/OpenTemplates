/**
 * Confirmaciones dentro de la app (nada de `window.confirm`/diálogos del SO).
 *
 * El adaptador es también un store mínimo: `confirm` encola la petición y el
 * componente `ConfirmHost` la pinta como un modal más. Si no hay host montado
 * (pruebas de dominio, arranque parcial), cae al confirm del webview para no
 * dejar promesas colgadas.
 */
import type {
  ConfirmOptions,
  ConfirmRequest,
  InteractiveConfirmDialog,
} from "../domain/repositories/Dialogs";

type Listener = () => void;

export class AppConfirmDialog implements InteractiveConfirmDialog {
  private pending: ConfirmRequest | null = null;
  private readonly queue: ConfirmRequest[] = [];
  private readonly listeners = new Set<Listener>();
  private nextId = 1;

  async confirm(message: string, options: ConfirmOptions = {}): Promise<boolean> {
    if (this.listeners.size === 0) {
      const result = window.confirm(message) as boolean | Promise<boolean>;
      return await result;
    }
    return new Promise<boolean>((resolve) => {
      const request: ConfirmRequest = { id: this.nextId++, message, options, resolve };
      if (this.pending) this.queue.push(request);
      else this.setPending(request);
    });
  }

  /** Store para `useSyncExternalStore`: la petición visible ahora mismo. */
  getSnapshot = (): ConfirmRequest | null => this.pending;

  subscribe = (listener: Listener): (() => void) => {
    this.listeners.add(listener);
    return () => {
      this.listeners.delete(listener);
    };
  };

  /** Resuelve la petición visible y pasa a la siguiente de la cola. */
  settle(accepted: boolean): void {
    const request = this.pending;
    if (!request) return;
    request.resolve(accepted);
    this.setPending(this.queue.shift() ?? null);
  }

  private setPending(next: ConfirmRequest | null): void {
    this.pending = next;
    for (const listener of this.listeners) listener();
  }
}
