/**
 * Code Mode en los perfiles.
 *
 * opencode trae `execute` activo mientras ninguna regla de permisos lo deniegue.
 * El perfil no guarda un booleano aparte: apaga Code Mode con la misma regla que
 * entiende el motor, y así viaja al lock y al render de la config sin campos
 * nuevos. La lista de MCPs directos sí es propia del perfil.
 */

type PermissionRule = {
  action?: unknown;
  resource?: unknown;
  effect?: unknown;
};

/** Regla que apaga Code Mode (`execute`) en la config de opencode. */
export function isExecuteDeny(rule: unknown): boolean {
  if (!rule || typeof rule !== "object") return false;
  const entry = rule as PermissionRule;
  return entry.action === "execute" && entry.resource === "*" && entry.effect === "deny";
}

export function codeModeEnabled(permissions: readonly unknown[]): boolean {
  return !permissions.some(isExecuteDeny);
}

/** Enciende o apaga Code Mode conservando el resto de reglas del perfil. */
export function withCodeMode(permissions: readonly unknown[], enabled: boolean): unknown[] {
  const rest = permissions.filter((rule) => !isExecuteDeny(rule));
  return enabled ? rest : [...rest, { action: "execute", resource: "*", effect: "deny" }];
}
