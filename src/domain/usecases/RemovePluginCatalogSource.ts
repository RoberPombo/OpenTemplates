/** Quita una fuente del catálogo; los plugins ya instalados no se tocan. */
import type { PluginCatalogSource } from "../catalog/pluginCatalog";
import type { PluginCatalogGateway } from "../repositories/PluginCatalogGateway";

export class RemovePluginCatalogSource {
  private readonly gateway: PluginCatalogGateway;

  constructor(gateway: PluginCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(current: PluginCatalogSource[], sourceId: string): Promise<PluginCatalogSource[]> {
    const next = current.filter((source) => source.id !== sourceId);
    if (next.length === current.length) return current;
    return this.gateway.save(next);
  }
}
