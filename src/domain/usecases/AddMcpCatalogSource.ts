/** Alta de una fuente del catálogo de MCPs con validación y persistencia. */
import {
  buildMcpCatalogSource,
  type McpCatalogDraft,
  type McpCatalogSource,
} from "../catalog/mcpCatalog";
import type { McpCatalogGateway } from "../repositories/McpCatalogGateway";

export type AddMcpCatalogSourceResult = {
  source: McpCatalogSource;
  sources: McpCatalogSource[];
};

export class AddMcpCatalogSource {
  private readonly gateway: McpCatalogGateway;

  constructor(gateway: McpCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(
    current: McpCatalogSource[],
    draft: McpCatalogDraft,
  ): Promise<AddMcpCatalogSourceResult> {
    const source = buildMcpCatalogSource(draft, current);
    const sources = await this.gateway.save([...current, source]);
    return { source, sources };
  }
}
