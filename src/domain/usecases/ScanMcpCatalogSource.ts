/** Escanea una fuente: listado integrado o JSON por URL. */
import type { McpCatalogEntry, McpCatalogSource } from "../catalog/mcpCatalog";
import type { McpCatalogGateway } from "../repositories/McpCatalogGateway";

export class ScanMcpCatalogSource {
  private readonly gateway: McpCatalogGateway;

  constructor(gateway: McpCatalogGateway) {
    this.gateway = gateway;
  }

  execute(source: McpCatalogSource): Promise<McpCatalogEntry[]> {
    return this.gateway.scan(source);
  }
}
