/** Puertos de interacción con el usuario: confirmaciones y selector de carpetas. */

export type ConfirmOptions = {
  title?: string;
  confirmLabel?: string;
  cancelLabel?: string;
  /** `danger` pinta el botón de aceptar en rojo. */
  tone?: "default" | "danger";
};

export interface ConfirmDialog {
  /**
   * Pregunta al usuario; resuelve `true` solo si acepta explícitamente.
   * Sin opciones usa «Confirmar» / «Cancelar».
   */
  confirm(message: string, options?: ConfirmOptions): Promise<boolean>;
}

/** Petición visible en una UI de confirmaciones. */
export type ConfirmRequest = {
  id: number;
  message: string;
  options: ConfirmOptions;
  resolve: (accepted: boolean) => void;
};

/**
 * Extensión del puerto para una UI montada en React: el host observa la
 * petición pendiente y la resuelve. El adaptador decide cómo encolarlas.
 */
export interface InteractiveConfirmDialog extends ConfirmDialog {
  getSnapshot(): ConfirmRequest | null;
  subscribe(listener: () => void): () => void;
  settle(accepted: boolean): void;
}

export function isInteractiveConfirmDialog(
  dialog: ConfirmDialog,
): dialog is InteractiveConfirmDialog {
  const candidate = dialog as Partial<InteractiveConfirmDialog>;
  return (
    typeof candidate.getSnapshot === "function" &&
    typeof candidate.subscribe === "function" &&
    typeof candidate.settle === "function"
  );
}

export interface FolderPicker {
  pickDirectory(title: string): Promise<string | null>;
}
