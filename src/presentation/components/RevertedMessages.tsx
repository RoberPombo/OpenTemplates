/**
 * Aviso del corte de rebobinado activo: indica cuántos mensajes oculta la vista
 * y permite restaurarlos mientras no se haya confirmado el revert enviando.
 */
import { Button } from "./ui";

type Props = {
  hiddenCount: number;
  busy: boolean;
  onRestore: () => void;
};

export function RevertedMessages({ hiddenCount, busy, onRestore }: Props) {
  return (
    <section className="reverted-messages" aria-label="Conversación rebobinada">
      <div className="reverted-copy">
        <strong>Conversación rebobinada</strong>
        <span>
          {hiddenCount > 0
            ? `${hiddenCount} mensaje${hiddenCount === 1 ? "" : "s"} oculto${hiddenCount === 1 ? "" : "s"}`
            : "Sin mensajes ocultos"}
          {" · al enviar se confirma; tus ficheros no cambian"}
        </span>
      </div>
      <Button size="small" disabled={busy} onClick={onRestore}>
        Restaurar
      </Button>
    </section>
  );
}
