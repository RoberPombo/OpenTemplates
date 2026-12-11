/**
 * Monta las confirmaciones que pide el CompositionRoot (`root.confirm`) como
 * modales de la app. El modal se carga solo cuando hay una petición pendiente:
 * Base UI Dialog no entra en el bundle inicial.
 */
import { lazy, Suspense, useSyncExternalStore } from "react";
import { isInteractiveConfirmDialog, type ConfirmDialog } from "../../domain/repositories/Dialogs";

const ConfirmModal = lazy(() =>
  import("./ui/ConfirmModal").then((module) => ({ default: module.ConfirmModal })),
);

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
    <Suspense fallback={null}>
      <ConfirmModal
        message={request.message}
        options={request.options}
        onConfirm={() => store.settle(true)}
        onCancel={() => store.settle(false)}
      />
    </Suspense>
  );
}
