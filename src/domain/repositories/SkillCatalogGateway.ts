/** Puerto del catálogo de skills: fuentes persistentes, escaneo y instalación. */
import type {
  CatalogInstallPolicy,
  CatalogInstallResult,
  CatalogSkill,
  SkillCatalogSource,
} from "../catalog/skillCatalog";

export interface SkillCatalogGateway {
  /** Lee las fuentes; la primera lectura siembra las de por defecto. */
  sources(): Promise<SkillCatalogSource[]>;
  /** Guarda la lista completa y devuelve la versión persistida. */
  save(sources: SkillCatalogSource[]): Promise<SkillCatalogSource[]>;
  /** Restaura las fuentes de por defecto empaquetadas y las persiste. */
  restoreDefaults(): Promise<SkillCatalogSource[]>;
  /** Clon superficial, escaneo de `SKILL.md` y estado instalado por id. */
  scan(source: SkillCatalogSource): Promise<CatalogSkill[]>;
  /** Instala las carpetas indicadas en `~/.config/opencode/skills`. */
  install(
    source: SkillCatalogSource,
    subpaths: string[],
    policy: CatalogInstallPolicy,
  ): Promise<CatalogInstallResult[]>;
}
