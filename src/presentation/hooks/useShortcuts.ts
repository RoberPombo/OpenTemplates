/**
 * Atajos efectivos del usuario: lee los overrides de las preferencias, los
 * valida en el dominio y los persiste al cambiar. `App.tsx` es el dueño del
 * estado para que el listener global y la página de ajustes compartan los
 * mismos valores sin recargar.
 */
import { useCallback, useMemo, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { prefKeys } from "../../domain/repositories/Preferences";
import {
  effectiveKeybindings,
  parseShortcutOverrides,
  serializeShortcutOverrides,
  type Shortcut,
  type ShortcutOverrides,
} from "../../domain/palette/keybindings";

export function useShortcuts() {
  const root = useAppContext();
  const [overrides, setOverrides] = useState<ShortcutOverrides>(() =>
    parseShortcutOverrides(root.preferences.get(prefKeys.shortcuts)),
  );

  const write = useCallback(
    (next: ShortcutOverrides) => {
      // El dominio manda: normaliza, descarta ids y atajos inválidos y deja el
      // estado en memoria igual que lo que sobrevive al reinicio.
      const serialized = serializeShortcutOverrides(next);
      if (serialized === "{}") {
        root.preferences.remove(prefKeys.shortcuts);
      } else {
        root.preferences.set(prefKeys.shortcuts, serialized);
      }
      setOverrides(parseShortcutOverrides(serialized));
    },
    [root],
  );

  const assign = useCallback(
    (id: string, shortcut: Shortcut, replacedId?: string) => {
      const next: ShortcutOverrides = { ...overrides, [id]: shortcut };
      if (replacedId && replacedId !== id) next[replacedId] = null;
      write(next);
    },
    [overrides, write],
  );

  const reset = useCallback(
    (id: string) => {
      const next: ShortcutOverrides = { ...overrides };
      delete next[id];
      write(next);
    },
    [overrides, write],
  );

  const resetAll = useCallback(() => write({}), [write]);

  const bindings = useMemo(() => effectiveKeybindings(overrides), [overrides]);

  return { overrides, bindings, assign, reset, resetAll };
}
