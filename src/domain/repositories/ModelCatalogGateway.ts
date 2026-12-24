/**
 * Puerto del catálogo de modelos accesibles para la app: los que exponen las
 * suscripciones y proveedores configurados en opencode, con su ficha.
 */
import type { ModelDetails } from "../models/details";

export interface ModelCatalogGateway {
  list(): Promise<ModelDetails[]>;
  /** Ids de proveedores propios declarados en `providers` de la config global. */
  providers(): Promise<string[]>;
}
