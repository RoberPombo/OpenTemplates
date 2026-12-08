import { describe, expect, test, vi } from "vitest";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { SkillCatalogSection } from "../settings/SkillCatalogSection";
import type {
  CatalogInstallResult,
  CatalogSkill,
  SkillCatalogSource,
} from "../../../domain/catalog/skillCatalog";

const defaults: SkillCatalogSource[] = [
  {
    id: "openai",
    name: "OpenAI Skills",
    repo: "openai/skills",
    subpath: null,
    addedAt: 1,
  },
];

function skill(overrides: Partial<CatalogSkill> = {}): CatalogSkill {
  return {
    id: "alpha",
    name: "Alpha",
    description: "Primera skill",
    subpath: "skills/alpha",
    sourceId: "openai",
    repo: "openai/skills",
    installed: false,
    ...overrides,
  };
}

function setup(
  options: {
    sources?: SkillCatalogSource[];
    scanned?: CatalogSkill[];
    installs?: CatalogInstallResult[];
    confirm?: boolean;
  } = {},
) {
  const sources = options.sources ?? defaults;
  const scanned = options.scanned ?? [skill()];
  const installs = options.installs ?? [{ id: "alpha", status: "installed" }];
  const skillCatalog = {
    sources: vi.fn(async () => sources),
    save: vi.fn(async (items: SkillCatalogSource[]) => items),
    restoreDefaults: vi.fn(async () => sources),
    scan: vi.fn(async () => scanned),
    install: vi.fn(async () => installs),
  };
  const confirm = { confirm: vi.fn(async () => options.confirm ?? true) };
  const root = new CompositionRoot({
    skillCatalog: skillCatalog as never,
    confirm,
    preview: { openExternal: vi.fn(async () => undefined) } as never,
  });
  const onLibraryChanged = vi.fn(async () => undefined);
  render(
    <AppProvider root={root}>
      <SkillCatalogSection onLibraryChanged={onLibraryChanged} />
    </AppProvider>,
  );
  return { skillCatalog, confirm, onLibraryChanged };
}

describe("SkillCatalogSection", () => {
  test("lista fuentes, escanea e instala la selección", async () => {
    const user = userEvent.setup();
    const { skillCatalog, onLibraryChanged } = setup();

    await screen.findByRole("button", { name: /OpenAI Skills/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));

    await screen.findByRole("checkbox", { name: "Alpha" });
    expect(screen.getByText("Primera skill")).toBeInTheDocument();
    await user.click(screen.getByRole("checkbox", { name: "Alpha" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionadas \(1\)/ }));

    await waitFor(() => expect(skillCatalog.install).toHaveBeenCalled());
    expect(skillCatalog.install).toHaveBeenCalledWith(defaults[0], ["skills/alpha"], "skip");
    expect(onLibraryChanged).toHaveBeenCalled();
    expect(screen.getByRole("status")).toHaveTextContent("alpha: instalada");
  });

  test("con una skill ya instalada pregunta y puede sobrescribir", async () => {
    const user = userEvent.setup();
    const { confirm, skillCatalog } = setup({
      scanned: [skill({ installed: true })],
      installs: [{ id: "alpha", status: "overwritten" }],
      confirm: true,
    });

    await screen.findByRole("button", { name: /OpenAI Skills/ });
    await user.click(screen.getByRole("button", { name: "Escanear" }));
    await screen.findByRole("checkbox", { name: "Alpha" });
    await user.click(screen.getByRole("checkbox", { name: "Alpha" }));
    await user.click(screen.getByRole("button", { name: /Instalar seleccionadas \(1\)/ }));

    await waitFor(() => expect(confirm.confirm).toHaveBeenCalled());
    expect(confirm.confirm).toHaveBeenCalledWith(
      expect.stringContaining("ya están"),
      expect.objectContaining({ confirmLabel: "Sobrescribir" }),
    );
    expect(skillCatalog.install).toHaveBeenCalledWith(defaults[0], ["skills/alpha"], "overwrite");
  });

  test("añade un repositorio al catálogo", async () => {
    const user = userEvent.setup();
    const added: SkillCatalogSource = {
      id: "yo-skills",
      name: "Mía",
      repo: "yo/skills",
      subpath: null,
      addedAt: 2,
    };
    const { skillCatalog } = setup();
    skillCatalog.save.mockResolvedValue([...defaults, added]);

    await screen.findByRole("button", { name: /OpenAI Skills/ });
    await user.click(screen.getByRole("button", { name: "Añadir repositorio…" }));
    await user.type(screen.getByLabelText("Repositorio del catálogo"), "yo/skills.git");
    await user.type(screen.getByLabelText("Nombre de la fuente"), "Mía");
    await user.click(screen.getByRole("button", { name: "Añadir fuente" }));

    await screen.findByRole("button", { name: /Mía/ });
    expect(skillCatalog.save).toHaveBeenCalledWith([
      ...defaults,
      expect.objectContaining({ id: "yo-skills", repo: "yo/skills", name: "Mía" }),
    ]);
    expect(screen.getByText(/Fuente «Mía» añadida/)).toBeInTheDocument();
  });

  test("restaura las fuentes por defecto tras confirmar", async () => {
    const user = userEvent.setup();
    const custom = [
      ...defaults,
      { id: "otra", name: "Otra", repo: "yo/skills", subpath: null, addedAt: 2 },
    ];
    const { skillCatalog, confirm } = setup({ sources: custom, confirm: true });
    skillCatalog.restoreDefaults.mockResolvedValue(defaults);

    await screen.findByRole("button", { name: /Otra/ });
    await user.click(screen.getByRole("button", { name: "Restaurar" }));

    await waitFor(() => expect(confirm.confirm).toHaveBeenCalled());
    expect(skillCatalog.restoreDefaults).toHaveBeenCalled();
    await waitFor(() =>
      expect(screen.queryByRole("button", { name: /Otra/ })).not.toBeInTheDocument(),
    );
  });
});
