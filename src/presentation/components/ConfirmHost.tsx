/**
 * Monta las confirmaciones que pide el CompositionRoot (`root.confirm`) como
 * modales de la app. Solo pinta cuando hay una petición pendiente.
 */
import { useSyncExternalStore } from "react";
import { isInteractiveConfirmDialog, type ConfirmDialog } from "../../domain/repositories/Dialogs";
import { ConfirmModal } from "./ui/ConfirmModal";

const noSubscribe = () => () => undefined;
const noSnapshot = () => null;

export function ConfirmHost({ dialog }: { dialog: ConfirmDialog }) {
  const store = isInteractiveConfirmDialog(dialog) ? dialog : null;
  const request = useSyncExternalStore(
    store?.subscribe ?? noSubscribe,
    store?.getSnapshot ?? noSnapshot,
    noSnapshot,
  );

  if (!store || !request) return null;
  return (
    <ConfirmModal
      message={request.message}
      options={request.options}
      onConfirm={() => store.settle(true)}
      onCancel={() => store.settle(false)}
    />
  );
}
