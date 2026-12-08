/** Restaura la fuente integrada, descartando las fuentes añadidas. */
import type { PluginCatalogSource } from "../catalog/pluginCatalog";
import type { PluginCatalogGateway } from "../repositories/PluginCatalogGateway";

export class RestoreDefaultPluginCatalogSources {
  private readonly gateway: PluginCatalogGateway;

  constructor(gateway: PluginCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(): Promise<PluginCatalogSource[]> {
    return this.gateway.restoreDefaults();
  }
}
