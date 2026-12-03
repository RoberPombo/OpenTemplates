/** Estado reactivo de la tipografía: aplica al DOM y persiste en preferencias. */
import { useCallback, useEffect, useState } from "react";
import { useAppContext } from "../context/AppContext";
import { DEFAULT_TYPOGRAPHY, type TypographySettings } from "../../domain/theme/typography";
import { applyTypography, readTypography, saveTypography } from "../theme/typographyRuntime";

export function useTypography() {
  const root = useAppContext();
  const [settings, setSettings] = useState(() => readTypography(root.preferences));

  useEffect(() => {
    applyTypography(settings);
  }, [settings]);

  const update = useCallback(
    (patch: Partial<TypographySettings>) => {
      setSettings((current) => {
        const next = { ...current, ...patch };
        saveTypography(root.preferences, next);
        return next;
      });
    },
    [root],
  );

  const reset = useCallback(
    (key: keyof TypographySettings) => {
      update({ [key]: DEFAULT_TYPOGRAPHY[key] } as Partial<TypographySettings>);
    },
    [update],
  );

  return { settings, update, reset };
}
