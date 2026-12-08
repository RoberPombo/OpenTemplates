/** Escanea una fuente: clona en superficial y devuelve sus skills. */
import type { CatalogSkill, SkillCatalogSource } from "../catalog/skillCatalog";
import type { SkillCatalogGateway } from "../repositories/SkillCatalogGateway";

export class ScanSkillCatalogSource {
  private readonly gateway: SkillCatalogGateway;

  constructor(gateway: SkillCatalogGateway) {
    this.gateway = gateway;
  }

  execute(source: SkillCatalogSource): Promise<CatalogSkill[]> {
    return this.gateway.scan(source);
  }
}
