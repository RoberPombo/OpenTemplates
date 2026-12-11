import { describe, expect, test } from "vitest";
import {
  buildCatalogSource,
  catalogGithubUrl,
  catalogInstallLabel,
  normalizeCatalogRepo,
  normalizeCatalogSubpath,
  searchCatalogSkills,
  uniqueCatalogSourceId,
  type CatalogSkill,
  type SkillCatalogSource,
} from "../catalog/skillCatalog";

function source(overrides: Partial<SkillCatalogSource> = {}): SkillCatalogSource {
  return {
    id: "openai",
    name: "OpenAI Skills",
    repo: "openai/skills",
    subpath: null,
    addedAt: 1,
    ...overrides,
  };
}

function skill(overrides: Partial<CatalogSkill> = {}): CatalogSkill {
  return {
    id: "reviewer",
    name: "Reviewer",
    description: "Revisa cambios",
    subpath: "skills/reviewer",
    sourceId: "openai",
    repo: "openai/skills",
    installed: false,
    ...overrides,
  };
}

describe("catálogo de skills — normalización", () => {
  test("acepta owner/repo, URLs https y git@, y quita .git", () => {
    expect(normalizeCatalogRepo(" openai/skills/ ")).toBe("openai/skills");
    expect(normalizeCatalogRepo("https://github.com/openai/skills.git")).toBe(
      "https://github.com/openai/skills",
    );
    expect(normalizeCatalogRepo("git@github.com:openai/skills.git")).toBe(
      "git@github.com:openai/skills",
    );
  });

  test("rechaza rutas locales, espacios y traversal", () => {
    expect(normalizeCatalogRepo("file:///tmp/repo")).toBeNull();
    expect(normalizeCatalogRepo("/tmp/repo")).toBeNull();
    expect(normalizeCatalogRepo("openai skills")).toBeNull();
    expect(normalizeCatalogRepo("../repo")).toBeNull();
    expect(normalizeCatalogRepo("-oops")).toBeNull();
  });

  test("la subcarpeta es relativa y sin «..»", () => {
    expect(normalizeCatalogSubpath("skills/alpha")).toEqual({ ok: true, value: "skills/alpha" });
    expect(normalizeCatalogSubpath(" skills/alpha ")).toEqual({
      ok: true,
      value: "skills/alpha",
    });
    expect(normalizeCatalogSubpath("")).toEqual({ ok: true, value: null });
    expect(normalizeCatalogSubpath("../fuera").ok).toBe(false);
    expect(normalizeCatalogSubpath("a\\b").ok).toBe(false);
    expect(normalizeCatalogSubpath("/absoluta").ok).toBe(false);
    expect(normalizeCatalogSubpath("skills/").ok).toBe(false);
  });

  test("el id de fuente es estable y único", () => {
    expect(uniqueCatalogSourceId("openai/skills", "skills", [])).toBe("openai-skills-skills");
    expect(uniqueCatalogSourceId("openai/skills", "skills", ["openai-skills-skills"])).toBe(
      "openai-skills-skills-2",
    );
    expect(uniqueCatalogSourceId("", "", [])).toBe("fuente");
  });
});

describe("catálogo de skills — alta de fuente", () => {
  test("normaliza, usa el nombre del repo y persiste el timestamp en segundos", () => {
    const built = buildCatalogSource(
      { name: "", repo: "openai/skills.git", subpath: " skills " },
      [source()],
      123,
    );
    expect(built).toEqual({
      id: "openai-skills-skills",
      name: "skills",
      repo: "openai/skills",
      subpath: "skills",
      addedAt: 123,
    });
  });

  test("rechaza una fuente duplicada y un nombre demasiado largo", () => {
    expect(() =>
      buildCatalogSource({ name: "Otra", repo: "openai/skills", subpath: "" }, [source()]),
    ).toThrow(/ya está/);
    expect(() =>
      buildCatalogSource({ name: "x".repeat(121), repo: "otro/repo", subpath: "" }, []),
    ).toThrow(/120/);
  });
});

describe("catálogo de skills — búsqueda y enlaces", () => {
  test("busca por nombre, descripción, repo y ruta", () => {
    const items = [skill(), skill({ id: "writer", name: "Writer", description: "Redacta" })];
    expect(searchCatalogSkills(items, "revisa")).toHaveLength(1);
    expect(searchCatalogSkills(items, "openai/skills")).toHaveLength(2);
    expect(searchCatalogSkills(items, "  ")).toHaveLength(2);
    expect(searchCatalogSkills(items, "nada")).toHaveLength(0);
  });

  test("construye el enlace de GitHub con la subcarpeta ya codificada", () => {
    expect(catalogGithubUrl("openai/skills")).toBe("https://github.com/openai/skills");
    expect(catalogGithubUrl("openai/skills", "skills/reviewer")).toBe(
      "https://github.com/openai/skills/tree/HEAD/skills/reviewer",
    );
    expect(catalogGithubUrl("https://github.com/openai/skills", "a b")).toBe(
      "https://github.com/openai/skills/tree/HEAD/a%20b",
    );
    expect(catalogGithubUrl("git@github.com:openai/skills")).toBe(
      "https://github.com/openai/skills",
    );
  });

  test("etiqueta los resultados de instalación", () => {
    expect(catalogInstallLabel({ id: "a", status: "installed" })).toBe("instalada");
    expect(catalogInstallLabel({ id: "a", status: "overwritten" })).toBe("sobrescrita");
    expect(catalogInstallLabel({ id: "a", status: "skipped" })).toBe("omitida");
    expect(catalogInstallLabel({ id: "a", status: "error", message: "x" })).toBe("error");
  });
});
