/** Puertos de interacción con el usuario: confirmaciones y selector de carpetas. */
export interface ConfirmDialog {
  /** Pregunta al usuario; resuelve `true` solo si acepta explícitamente. */
  confirm(message: string): Promise<boolean>;
}

export interface FolderPicker {
  pickDirectory(title: string): Promise<string | null>;
}
