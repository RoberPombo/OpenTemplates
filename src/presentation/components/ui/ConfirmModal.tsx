/** Diálogo de confirmación de la app, montado por `ConfirmHost`. */
import { useId } from "react";
import type { ConfirmOptions } from "../../../domain/repositories/Dialogs";
import { Button } from "./Button";
import { Modal } from "./Modal";

type Props = {
  message: string;
  options: ConfirmOptions;
  onConfirm: () => void;
  onCancel: () => void;
};

export function ConfirmModal({ message, options, onConfirm, onCancel }: Props) {
  const messageId = useId();
  const destructive = options.tone === "danger";
  return (
    <Modal
      title={options.title ?? "Confirmar"}
      className="confirm-dialog"
      role="alertdialog"
      describedBy={messageId}
      onClose={onCancel}
      footer={
        <>
          <span />
          <span className="row">
            <Button onClick={onCancel}>{options.cancelLabel ?? "Cancelar"}</Button>
            <Button variant={destructive ? "danger" : "primary"} onClick={onConfirm}>
              {options.confirmLabel ?? "Aceptar"}
            </Button>
          </span>
        </>
      }
    >
      <p id={messageId} className="confirm-message">
        {message}
      </p>
    </Modal>
  );
}
