/**
 * Instala MCPs en la config global de opencode.
 * La política `skip`/`overwrite` decide qué hacer con un servidor ya existente;
 * un token obligatorio ausente bloquea la instalación antes de tocar la config.
 */
import {
  missingMcpCatalogToken,
  type McpCatalogEntry,
  type McpCatalogInstallOutcome,
  type McpInstallPolicy,
} from "../catalog/mcpCatalog";
import type { McpCatalogGateway } from "../repositories/McpCatalogGateway";

export class InstallCatalogMcps {
  private readonly gateway: McpCatalogGateway;

  constructor(gateway: McpCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(
    entries: McpCatalogEntry[],
    policy: McpInstallPolicy,
    tokens: Record<string, string> = {},
  ): Promise<McpCatalogInstallOutcome> {
    if (entries.length === 0) return { results: [], notice: null };
    const seen = new Set<string>();
    const unique = entries.filter((entry) => {
      if (seen.has(entry.id)) return false;
      seen.add(entry.id);
      return true;
    });
    const missing = unique.filter((entry) => missingMcpCatalogToken(entry, tokens[entry.id]));
    if (missing.length > 0) {
      throw new Error(`Falta el token de ${missing.map((entry) => `«${entry.name}»`).join(", ")}.`);
    }
    return this.gateway.install(unique, policy, tokens);
  }
}
