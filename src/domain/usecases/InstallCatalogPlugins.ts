/**
 * Instala plugins en la config global de opencode.
 * La política `skip`/`overwrite` decide qué hacer con un package ya presente.
 */
import type {
  PluginCatalogEntry,
  PluginCatalogInstallOutcome,
  PluginInstallPolicy,
} from "../catalog/pluginCatalog";
import type { PluginCatalogGateway } from "../repositories/PluginCatalogGateway";

export class InstallCatalogPlugins {
  private readonly gateway: PluginCatalogGateway;

  constructor(gateway: PluginCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(
    entries: PluginCatalogEntry[],
    policy: PluginInstallPolicy,
  ): Promise<PluginCatalogInstallOutcome> {
    if (entries.length === 0) return { results: [], notice: null };
    const seen = new Set<string>();
    const unique = entries.filter((entry) => {
      if (seen.has(entry.packageSpec)) return false;
      seen.add(entry.packageSpec);
      return true;
    });
    return this.gateway.install(unique, policy);
  }
}
