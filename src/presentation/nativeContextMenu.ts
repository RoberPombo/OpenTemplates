/**
 * El webview de Tauri añade su propio menú al clic derecho (inspeccionar
 * elemento, recargar…). La app usa menús propios, así que se anula el nativo
 * en fase de burbuja: los ContextMenu de Base UI ya hacen `preventDefault` y
 * `stopPropagation` en su trigger y siguen funcionando.
 */
export function disableNativeContextMenu(doc: Document = document): () => void {
  const onContextMenu = (event: MouseEvent) => {
    event.preventDefault();
  };
  doc.addEventListener("contextmenu", onContextMenu);
  return () => doc.removeEventListener("contextmenu", onContextMenu);
}
