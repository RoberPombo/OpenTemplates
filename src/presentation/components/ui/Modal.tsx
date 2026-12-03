/**
 * Modal común de la app sobre Base UI Dialog: portal, foco atrapado, Escape,
 * clic fuera y la misma cabecera/cuerpo/pie en todos los diálogos.
 *
 * La estructura visual vive en `.modal`, `.modal-head`, `.modal-body` y
 * `.modal-foot` (styles.css), así que cualquier diálogo que use este componente
 * queda centrado y con los mismos márgenes sin repetir backdrop ni listeners.
 */
import { Dialog as BaseDialog } from "@base-ui/react/dialog";
import { useId, type ReactNode, type RefObject } from "react";
import { Button } from "./Button";

type Props = {
  /** Siempre visible mientras esté montado; el padre decide cuándo desmontarlo. */
  open?: boolean;
  onClose: () => void;
  title: ReactNode;
  description?: ReactNode;
  titleId?: string;
  /** Contenido extra bajo el título (por ejemplo, un estado o un resumen). */
  headerExtra?: ReactNode;
  /** Botones a la izquierda del cierre de la cabecera. */
  headerActions?: ReactNode;
  /** Contenido entre la cabecera y el cuerpo (por ejemplo, los pasos del wizard). */
  subheader?: ReactNode;
  className?: string;
  bodyClassName?: string;
  footer?: ReactNode;
  children?: ReactNode;
  /** Si es false, Escape y el clic fuera no cierran (diálogos con trabajo en curso). */
  dismissible?: boolean;
  closeDisabled?: boolean;
  /** Para avisos que solo se cierran desde sus acciones. */
  hideClose?: boolean;
  role?: "dialog" | "alertdialog";
  /** Id del nodo que describe el diálogo cuando no se usa `description`. */
  describedBy?: string;
  initialFocus?: RefObject<HTMLElement | null>;
};

export function Modal({
  open = true,
  onClose,
  title,
  description,
  titleId,
  headerExtra,
  headerActions,
  subheader,
  className,
  bodyClassName,
  footer,
  children,
  dismissible = true,
  closeDisabled = false,
  hideClose = false,
  role = "dialog",
  describedBy,
  initialFocus,
}: Props) {
  const generatedId = useId();
  const id = titleId ?? generatedId;
  const modalClass = ["modal", className].filter(Boolean).join(" ");
  const bodyClass = ["modal-body", bodyClassName].filter(Boolean).join(" ");

  return (
    <BaseDialog.Root
      open={open}
      onOpenChange={(next) => {
        if (!next && dismissible) onClose();
      }}
      modal
    >
      <BaseDialog.Portal>
        <BaseDialog.Backdrop className="modal-backdrop" />
        <BaseDialog.Popup
          className={modalClass}
          role={role}
          aria-modal="true"
          aria-labelledby={id}
          aria-describedby={describedBy}
          initialFocus={initialFocus}
        >
          <header className="modal-head">
            <div className="modal-head-copy">
              <BaseDialog.Title id={id}>{title}</BaseDialog.Title>
              {description && (
                <BaseDialog.Description className="muted small-text">
                  {description}
                </BaseDialog.Description>
              )}
              {headerExtra}
            </div>
            {(headerActions || !hideClose) && (
              <div className="row modal-head-actions">
                {headerActions}
                {!hideClose && (
                  <Button
                    variant="icon"
                    aria-label="Cerrar"
                    title="Cerrar"
                    onClick={onClose}
                    disabled={closeDisabled}
                  >
                    ×
                  </Button>
                )}
              </div>
            )}
          </header>
          {subheader}
          <div className={bodyClass}>{children}</div>
          {footer && <footer className="modal-foot">{footer}</footer>}
        </BaseDialog.Popup>
      </BaseDialog.Portal>
    </BaseDialog.Root>
  );
}
