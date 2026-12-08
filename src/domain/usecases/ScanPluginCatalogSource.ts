/** Escanea una fuente: listado integrado o JSON por URL. */
import type { PluginCatalogEntry, PluginCatalogSource } from "../catalog/pluginCatalog";
import type { PluginCatalogGateway } from "../repositories/PluginCatalogGateway";

export class ScanPluginCatalogSource {
  private readonly gateway: PluginCatalogGateway;

  constructor(gateway: PluginCatalogGateway) {
    this.gateway = gateway;
  }

  execute(source: PluginCatalogSource): Promise<PluginCatalogEntry[]> {
    return this.gateway.scan(source);
  }
}
