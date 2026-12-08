/** Quita una fuente del catálogo; las skills ya instaladas no se tocan. */
import type { SkillCatalogSource } from "../catalog/skillCatalog";
import type { SkillCatalogGateway } from "../repositories/SkillCatalogGateway";

export class RemoveSkillCatalogSource {
  private readonly gateway: SkillCatalogGateway;

  constructor(gateway: SkillCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(current: SkillCatalogSource[], sourceId: string): Promise<SkillCatalogSource[]> {
    const next = current.filter((source) => source.id !== sourceId);
    if (next.length === current.length) return current;
    return this.gateway.save(next);
  }
}
