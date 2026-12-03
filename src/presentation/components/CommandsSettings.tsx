/**
 * Catálogo de comandos de la paleta dentro de Ajustes: qué hace cada uno y qué
 * atajo tiene ahora. Los atajos se editan en la sección Atajos; este listado
 * también hace visible lo que solo se descubre escribiendo en la paleta.
 */
import {
  PALETTE_CATALOG,
  PALETTE_GROUPS,
  type PaletteCatalogEntry,
} from "../../domain/palette/catalog";
import {
  effectiveShortcut,
  formatShortcut,
  type ShortcutOverrides,
} from "../../domain/palette/keybindings";
import { Button } from "./ui";

type Props = {
  overrides: ShortcutOverrides;
  onOpenShortcuts: () => void;
  onOpenPalette?: () => void;
};

function platformName(): string {
  return typeof navigator === "undefined" ? "linux" : navigator.platform || "linux";
}

function groupCommands(group: string): PaletteCatalogEntry[] {
  return PALETTE_CATALOG.filter((command) => command.group === group);
}

export function CommandsSettings({ overrides, onOpenShortcuts, onOpenPalette }: Props) {
  const platform = platformName();

  return (
    <section>
      <div className="section-head">
        <h3>Comandos</h3>
        <span className="muted">{PALETTE_CATALOG.length} disponibles</span>
      </div>
      <p className="muted small-text">
        Se ejecutan desde «Comandos» escribiendo su nombre. Los que tienen atajo se pueden cambiar
        en Atajos; el resto sigue disponible desde la paleta.
      </p>

      <div className="commands-catalog">
        {PALETTE_GROUPS.map((group) => {
          const commands = groupCommands(group);
          if (commands.length === 0) return null;
          return (
            <div key={group} className="commands-group">
              <h4>{group}</h4>
              <ul className="commands-list">
                {commands.map((command) => {
                  const shortcut = effectiveShortcut(command.id, overrides);
                  return (
                    <li key={command.id} className="commands-row">
                      <div className="commands-copy">
                        <strong>{command.label}</strong>
                        <p className="muted small-text">{command.description}</p>
                      </div>
                      {shortcut ? (
                        <kbd>{formatShortcut(shortcut, platform)}</kbd>
                      ) : (
                        <span className="commands-empty">Sin atajo</span>
                      )}
                    </li>
                  );
                })}
              </ul>
            </div>
          );
        })}
      </div>

      <div className="commands-footer">
        {onOpenPalette && (
          <Button variant="primary" onClick={onOpenPalette}>
            Abrir la paleta
          </Button>
        )}
        <Button onClick={onOpenShortcuts}>Configurar atajos</Button>
      </div>
    </section>
  );
}
