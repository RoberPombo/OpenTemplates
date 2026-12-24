/**
 * Gateways del workspace activo: chat, terminal y preview. Los memo se anclan
 * a los valores que definen el cliente (URL y contraseña) para no recrearlos
 * en cada sondeo, que cambia la identidad de `server`.
 */
import { useMemo } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ServerInfo } from "../../types";

export function useWorkspaceGateways(root: CompositionRoot, server: ServerInfo | undefined) {
  // Los gateways solo usan URL y contraseña; el sondeo cambia la identidad de
  // `server` aunque la conexión siga siendo la misma.
  // oxlint-disable react/memo-dependencies, react-hooks/exhaustive-deps -- gateway estable por URL/contraseña
  const client = useMemo(
    () => (server ? root.provideChatGateway(server) : null),
    [root, server?.baseUrl, server?.password],
  );
  const terminalGateway = useMemo(
    () => (server ? root.provideTerminalGateway(server) : null),
    [root, server?.baseUrl, server?.password],
  );
  // oxlint-enable react/memo-dependencies, react-hooks/exhaustive-deps
  const previewGateway = useMemo(() => root.providePreviewGateway(), [root]);
  return { client, terminalGateway, previewGateway };
}
