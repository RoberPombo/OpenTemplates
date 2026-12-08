/** Restaura el listado de fuentes de por defecto, descartando las añadidas. */
import type { SkillCatalogSource } from "../catalog/skillCatalog";
import type { SkillCatalogGateway } from "../repositories/SkillCatalogGateway";

export class RestoreDefaultSkillCatalogSources {
  private readonly gateway: SkillCatalogGateway;

  constructor(gateway: SkillCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(): Promise<SkillCatalogSource[]> {
    return this.gateway.restoreDefaults();
  }
}
