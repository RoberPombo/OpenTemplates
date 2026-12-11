/** Puerto del catálogo de MCPs: fuentes persistentes, escaneo e instalación. */
import type {
  McpCatalogEntry,
  McpCatalogInstallOutcome,
  McpCatalogSource,
  McpInstallPolicy,
} from "../catalog/mcpCatalog";

export interface McpCatalogGateway {
  /** Lee las fuentes; la primera lectura siembra la integrada por defecto. */
  sources(): Promise<McpCatalogSource[]>;
  /** Guarda la lista completa y devuelve la versión persistida. */
  save(sources: McpCatalogSource[]): Promise<McpCatalogSource[]>;
  /** Restaura la fuente integrada y la persiste. */
  restoreDefaults(): Promise<McpCatalogSource[]>;
  /** Lee la fuente (empaquetada o por URL) y marca los servidores instalados. */
  scan(source: McpCatalogSource): Promise<McpCatalogEntry[]>;
  /** Fusiona los servidores en la config global de opencode. */
  install(
    entries: McpCatalogEntry[],
    policy: McpInstallPolicy,
    tokens: Record<string, string>,
  ): Promise<McpCatalogInstallOutcome>;
}
