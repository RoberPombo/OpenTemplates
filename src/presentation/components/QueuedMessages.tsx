/**
 * Tira de mensajes que el servidor aún no ha entregado al agente. Vive sobre el
 * composer: permite cambiar la entrega, editar (devolver el texto al campo) o
 * quitar el pendiente. Sin lógica de transporte: los callbacks vienen del hook.
 */
import {
  inboxDeliveryLabel,
  type InboxDelivery,
  type QueuedMessage,
} from "../../domain/chat/inbox";
import { Button } from "./ui";

type Props = {
  inbox: QueuedMessage[];
  busy: string | null;
  error: string | null;
  onEdit: (item: QueuedMessage) => void;
  onRemove: (item: QueuedMessage) => void;
  onChangeDelivery: (item: QueuedMessage, delivery: InboxDelivery) => void;
};

function preview(text: string): string {
  const firstLine = text.trim().split("\n", 1)[0] ?? "";
  return firstLine.length > 72 ? `${firstLine.slice(0, 71)}…` : firstLine;
}

export function QueuedMessages({ inbox, busy, error, onEdit, onRemove, onChangeDelivery }: Props) {
  if (inbox.length === 0 && !error) return null;
  const disabled = busy !== null;

  return (
    <section className="queued-messages" aria-label="Mensajes pendientes">
      {inbox.length > 0 && (
        <ul className="queued-list">
          {inbox.map((item) => {
            const label = preview(item.text);
            const next: InboxDelivery = item.delivery === "steer" ? "queue" : "steer";
            return (
              <li className="queued-item" key={item.id}>
                <span className={`queued-badge ${item.delivery}`}>
                  {inboxDeliveryLabel(item.delivery)}
                </span>
                <span className="queued-text" title={item.text}>
                  {label}
                </span>
                <div className="queued-actions">
                  <Button
                    size="small"
                    disabled={disabled}
                    title={
                      next === "queue"
                        ? "Enviar tras la respuesta actual"
                        : "Entregar en el siguiente paso del agente"
                    }
                    aria-label={`Cambiar entrega de «${label}»`}
                    onClick={() => onChangeDelivery(item, next)}
                  >
                    {next === "queue" ? "Pasar a cola" : "Adelantar"}
                  </Button>
                  <Button
                    size="small"
                    disabled={disabled}
                    title="Quitar de pendientes y recuperar el texto en el campo"
                    aria-label={`Editar mensaje pendiente «${label}»`}
                    onClick={() => onEdit(item)}
                  >
                    Editar
                  </Button>
                  <Button
                    size="small"
                    variant="danger"
                    disabled={disabled}
                    title="Cancelar el mensaje pendiente"
                    aria-label={`Quitar mensaje pendiente «${label}»`}
                    onClick={() => onRemove(item)}
                  >
                    Quitar
                  </Button>
                </div>
              </li>
            );
          })}
        </ul>
      )}
      {error && <p className="queued-error">{error}</p>}
    </section>
  );
}
