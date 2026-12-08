/** Restaura la fuente integrada, descartando las fuentes añadidas. */
import type { McpCatalogSource } from "../catalog/mcpCatalog";
import type { McpCatalogGateway } from "../repositories/McpCatalogGateway";

export class RestoreDefaultMcpCatalogSources {
  private readonly gateway: McpCatalogGateway;

  constructor(gateway: McpCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(): Promise<McpCatalogSource[]> {
    return this.gateway.restoreDefaults();
  }
}
