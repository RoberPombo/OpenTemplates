/** Quita una fuente del catálogo; los MCPs ya instalados no se tocan. */
import type { McpCatalogSource } from "../catalog/mcpCatalog";
import type { McpCatalogGateway } from "../repositories/McpCatalogGateway";

export class RemoveMcpCatalogSource {
  private readonly gateway: McpCatalogGateway;

  constructor(gateway: McpCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(current: McpCatalogSource[], sourceId: string): Promise<McpCatalogSource[]> {
    const next = current.filter((source) => source.id !== sourceId);
    if (next.length === current.length) return current;
    return this.gateway.save(next);
  }
}
