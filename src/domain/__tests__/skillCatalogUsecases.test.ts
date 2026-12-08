import { describe, expect, test, vi } from "vitest";
import { AddSkillCatalogSource } from "../usecases/AddSkillCatalogSource";
import { RemoveSkillCatalogSource } from "../usecases/RemoveSkillCatalogSource";
import { RestoreDefaultSkillCatalogSources } from "../usecases/RestoreDefaultSkillCatalogSources";
import { ScanSkillCatalogSource } from "../usecases/ScanSkillCatalogSource";
import { InstallCatalogSkills } from "../usecases/InstallCatalogSkills";
import type { SkillCatalogSource } from "../catalog/skillCatalog";
import type { SkillCatalogGateway } from "../repositories/SkillCatalogGateway";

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

function gateway(overrides: Partial<SkillCatalogGateway> = {}) {
  const saved: SkillCatalogSource[][] = [];
  const fake: SkillCatalogGateway = {
    sources: vi.fn(async () => [source()]),
    save: vi.fn(async (items: SkillCatalogSource[]) => {
      saved.push(items);
      return items;
    }),
    restoreDefaults: vi.fn(async () => [source()]),
    scan: vi.fn(async () => []),
    install: vi.fn(async () => []),
    ...overrides,
  };
  return { fake, saved };
}

describe("AddSkillCatalogSource", () => {
  test("valida, añade y persiste la lista completa", async () => {
    const { fake } = gateway();
    const useCase = new AddSkillCatalogSource(fake);
    const result = await useCase.execute([source()], {
      name: "Mía",
      repo: "yo/skills.git",
      subpath: "mis-skills",
    });

    expect(result.source).toMatchObject({
      name: "Mía",
      repo: "yo/skills",
      subpath: "mis-skills",
    });
    expect(result.sources).toHaveLength(2);
    expect(fake.save).toHaveBeenCalledWith(result.sources);
  });
});

describe("RemoveSkillCatalogSource", () => {
  test("quita solo la fuente indicada y persiste", async () => {
    const { fake } = gateway();
    const useCase = new RemoveSkillCatalogSource(fake);
    const next = await useCase.execute(
      [source(), source({ id: "otra", repo: "yo/skills" })],
      "otra",
    );
    expect(next).toHaveLength(1);
    expect(fake.save).toHaveBeenCalledWith([source()]);
  });

  test("si no existe no persiste", async () => {
    const { fake } = gateway();
    const useCase = new RemoveSkillCatalogSource(fake);
    const current = [source()];
    await expect(useCase.execute(current, "no-existe")).resolves.toBe(current);
    expect(fake.save).not.toHaveBeenCalled();
  });
});

describe("RestoreDefaultSkillCatalogSources", () => {
  test("pide las de por defecto y las guarda", async () => {
    const { fake } = gateway();
    const useCase = new RestoreDefaultSkillCatalogSources(fake);
    const sources = await useCase.execute();
    expect(fake.restoreDefaults).toHaveBeenCalled();
    expect(sources).toHaveLength(1);
  });
});

describe("ScanSkillCatalogSource", () => {
  test("delega en el gateway", async () => {
    const items = [
      {
        id: "a",
        name: "A",
        description: "",
        subpath: "a",
        sourceId: "openai",
        repo: "openai/skills",
        installed: false,
      },
    ];
    const { fake } = gateway({ scan: vi.fn(async () => items) });
    await expect(new ScanSkillCatalogSource(fake).execute(source())).resolves.toEqual(items);
  });
});

describe("InstallCatalogSkills", () => {
  test("normaliza, deduplica y aplica la política", async () => {
    const { fake } = gateway({ install: vi.fn(async () => []) });
    const useCase = new InstallCatalogSkills(fake);
    await useCase.execute(source(), [" skills/a ", "skills/a", "skills/b"], "overwrite");
    expect(fake.install).toHaveBeenCalledWith(source(), ["skills/a", "skills/b"], "overwrite");
  });

  test("rechaza traversal y una carpeta vacía", async () => {
    const { fake } = gateway();
    const useCase = new InstallCatalogSkills(fake);
    await expect(useCase.execute(source(), ["../fuera"], "skip")).rejects.toThrow(/«..»/);
    await expect(useCase.execute(source(), [""], "skip")).rejects.toThrow(/Falta/);
    expect(fake.install).not.toHaveBeenCalled();
  });

  test("sin selección no llama al gateway", async () => {
    const { fake } = gateway();
    await expect(new InstallCatalogSkills(fake).execute(source(), [], "skip")).resolves.toEqual([]);
    expect(fake.install).not.toHaveBeenCalled();
  });
});
