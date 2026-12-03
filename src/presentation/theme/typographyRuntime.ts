/**
 * Aplicación de la tipografía en el DOM. Al arrancar se aplica antes de montar
 * React; al cambiarla desde Ajustes se aplica al momento y se avisa al terminal
 * para que actualice xterm sin recrear la pestaña.
 */
import type { Preferences } from "../../domain/repositories/Preferences";
import { prefKeys } from "../../domain/repositories/Preferences";
import {
  resolveTypography,
  typographyStyle,
  type TypographySettings,
} from "../../domain/theme/typography";

export const TYPOGRAPHY_EVENT = "opentemplates:typography";

export function readTypography(preferences: Pick<Preferences, "get">): TypographySettings {
  return resolveTypography(preferences.get(prefKeys.typography));
}

export function applyTypography(
  settings: TypographySettings,
  element: HTMLElement = document.documentElement,
): void {
  for (const [name, value] of Object.entries(typographyStyle(settings))) {
    element.style.setProperty(name, value);
  }
  window.dispatchEvent(new CustomEvent(TYPOGRAPHY_EVENT, { detail: settings }));
}

export function saveTypography(preferences: Preferences, settings: TypographySettings): void {
  preferences.set(prefKeys.typography, JSON.stringify(settings));
}
