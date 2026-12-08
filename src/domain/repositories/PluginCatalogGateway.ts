/** Puerto del catálogo de plugins: fuentes persistentes, escaneo e instalación. */
import type {
  PluginCatalogEntry,
  PluginCatalogInstallOutcome,
  PluginCatalogSource,
  PluginInstallPolicy,
} from "../catalog/pluginCatalog";

export interface PluginCatalogGateway {
  /** Lee las fuentes; la primera lectura siembra la integrada por defecto. */
  sources(): Promise<PluginCatalogSource[]>;
  /** Guarda la lista completa y devuelve la versión persistida. */
  save(sources: PluginCatalogSource[]): Promise<PluginCatalogSource[]>;
  /** Restaura la fuente integrada y la persiste. */
  restoreDefaults(): Promise<PluginCatalogSource[]>;
  /** Lee la fuente y marca los package specs ya presentes en la config global. */
  scan(source: PluginCatalogSource): Promise<PluginCatalogEntry[]>;
  /** Añade los package specs a `plugins` de la config global de opencode. */
  install(
    entries: PluginCatalogEntry[],
    policy: PluginInstallPolicy,
  ): Promise<PluginCatalogInstallOutcome>;
}
