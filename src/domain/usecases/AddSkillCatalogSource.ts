/** Alta de una fuente del catálogo de skills con validación y persistencia. */
import {
  buildCatalogSource,
  type SkillCatalogDraft,
  type SkillCatalogSource,
} from "../catalog/skillCatalog";
import type { SkillCatalogGateway } from "../repositories/SkillCatalogGateway";

export type AddSkillCatalogSourceResult = {
  source: SkillCatalogSource;
  sources: SkillCatalogSource[];
};

export class AddSkillCatalogSource {
  private readonly gateway: SkillCatalogGateway;

  constructor(gateway: SkillCatalogGateway) {
    this.gateway = gateway;
  }

  async execute(
    current: SkillCatalogSource[],
    draft: SkillCatalogDraft,
  ): Promise<AddSkillCatalogSourceResult> {
    const source = buildCatalogSource(draft, current);
    const sources = await this.gateway.save([...current, source]);
    return { source, sources };
  }
}
