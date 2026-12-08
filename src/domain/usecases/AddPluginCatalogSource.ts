/** Alta de una fuente del catálogo de plugins con validación y persistencia. */
import {
  buildPluginCatalogSource,
  type PluginCatalogDraft,
  type PluginCatalogSource,
} from "../catalog/pluginCatalog";
import type { PluginCatalogGateway } from "../repositories/PluginCatalogGateway";

export type AddPluginCatalogSourceResult = {
  source: PluginCatalogSource;
  sources: PluginCatalogSource[];
};

export class AddPluginCatalogSource {
  private readonly gateway: PluginCatalogGateway;

  constructor(gateway: PluginCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(
    current: PluginCatalogSource[],
    draft: PluginCatalogDraft,
  ): Promise<AddPluginCatalogSourceResult> {
    const source = buildPluginCatalogSource(draft, current);
    const sources = await this.gateway.save([...current, source]);
    return { source, sources };
  }
}
