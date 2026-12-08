/**
 * Instala skills de una fuente en la biblioteca global de opencode.
 * La política `skip`/`overwrite` decide qué hacer con una carpeta ya existente.
 */
import {
  normalizeCatalogSubpath,
  type CatalogInstallPolicy,
  type CatalogInstallResult,
  type SkillCatalogSource,
} from "../catalog/skillCatalog";
import type { SkillCatalogGateway } from "../repositories/SkillCatalogGateway";

export class InstallCatalogSkills {
  private readonly gateway: SkillCatalogGateway;

  constructor(gateway: SkillCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(
    source: SkillCatalogSource,
    subpaths: string[],
    policy: CatalogInstallPolicy,
  ): Promise<CatalogInstallResult[]> {
    const clean: string[] = [];
    for (const raw of subpaths) {
      const normalized = normalizeCatalogSubpath(raw);
      if (!normalized.ok) throw new Error(normalized.error);
      if (!normalized.value) throw new Error("Falta la carpeta de la skill a instalar.");
      if (!clean.includes(normalized.value)) clean.push(normalized.value);
    }
    if (clean.length === 0) return [];
    return this.gateway.install(source, clean, policy);
  }
}
