import { describe, expect, test, vi } from "vitest";
import { act, renderHook } from "@testing-library/react";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { useWizard } from "../useWizard";
import { makeWorkspace } from "../../../tests/fakes";
import type { ProfileManifest, Repo, Workspace } from "../../../types";

const repo: Repo = {
  id: "r1",
  name: "Repo",
  path: "/repo",
  remote: null,
  provider: "github",
  mainBranch: "main",
  createdAt: 0,
  updatedAt: 0,
};

const profile: ProfileManifest = {
  id: "plantilla",
  name: "Plantilla",
  description: "",
  version: 1,
  agents: [],
  skills: [],
  mcps: [],
  commands: [],
  plugins: [],
  models: [],
  model: null,
  permissions: [],
  createdAt: 0,
  updatedAt: 0,
};

function setup({
  workspaces = [],
  addRepoError,
  createError,
  saveProfileError,
  pickDirectory = "/nuevo",
}: {
  workspaces?: Workspace[];
  addRepoError?: Error;
  createError?: Error;
  saveProfileError?: Error;
  pickDirectory?: string | null;
} = {}) {
  const create = vi.fn(async (input: { name: string }) => {
    if (createError) throw createError;
    return {
      workspace: makeWorkspace({ id: "nuevo", name: input.name }),
      configPath: "/cfg",
      agentsPath: "/agents",
      warnings: ["aviso"],
    };
  });
  const addRepo = vi.fn(async () => {
    if (addRepoError) throw addRepoError;
    return { ...repo, id: "r2", name: "Nuevo", path: "/nuevo" };
  });
  const saveProfile = vi.fn(async (manifest: ProfileManifest) => {
    if (saveProfileError) throw saveProfileError;
    return manifest;
  });
  const root = new CompositionRoot({
    workspaces: { create } as never,
    repos: { add: addRepo } as never,
    profiles: { save: saveProfile } as never,
    folderPicker: { pickDirectory: vi.fn(async () => pickDirectory) },
  });
  const onRepoAdded = vi.fn();
  const onProfileSaved = vi.fn();
  const onCreated = vi.fn();
  const wrapper = ({ children }: { children: ReactNode }) => (
    <AppProvider root={root}>{children}</AppProvider>
  );
  const view = renderHook(
    () =>
      useWizard({
        repos: [repo],
        profiles: [profile],
        workspaces,
        worktreesRoot: "/wt",
        onRepoAdded,
        onProfileSaved,
        onCreated,
      }),
    { wrapper },
  );
  return { create, addRepo, saveProfile, onRepoAdded, onProfileSaved, onCreated, ...view };
}

describe("useWizard", () => {
  test("camino feliz: deriva slug, avanza pasos y crea con el input correcto", async () => {
    const { result, create, onCreated } = setup();

    expect(result.current.repo?.id).toBe("r1");
    expect(result.current.profile?.id).toBe("plantilla");
    expect(result.current.canContinue()).toBe(true);

    act(() => result.current.setName("Login Safari"));
    expect(result.current.slug).toBe("login-safari");
    expect(result.current.defaultBranch).toBe("login-safari");
    expect(result.current.defaultPath).toBe("/wt/repo/login-safari");

    act(() => result.current.next());
    act(() => result.current.next());
    expect(result.current.step).toBe(2);
    expect(result.current.canContinue()).toBe(true);

    act(() => result.current.next());
    await act(async () => {
      await result.current.create();
    });

    expect(create).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "Login Safari",
        repoId: "r1",
        profileId: "plantilla",
        mode: "worktree",
        branch: null,
        base: null,
        worktreePath: null,
        mcpNames: [],
        skills: [],
        model: null,
      }),
    );
    expect(onCreated).toHaveBeenCalledWith(
      expect.objectContaining({ id: "nuevo" }),
      ["aviso"],
      false,
    );
  });

  test("expone los conflictos de checkout principal y de ruta del repo", () => {
    const ocupado = makeWorkspace({
      id: "ocupado",
      name: "Ocupado",
      repoId: "r1",
      projectPath: "/repo",
      mode: "principal",
    });
    const { result } = setup({ workspaces: [ocupado] });

    expect(result.current.principalConflicts.map((workspace) => workspace.id)).toEqual(["ocupado"]);
    expect(result.current.pathConflicts.map((workspace) => workspace.id)).toEqual(["ocupado"]);
  });

  test("error al dar de alta el repo queda visible y no selecciona nada", async () => {
    const { result, addRepo, onRepoAdded } = setup({
      addRepoError: new Error("La carpeta no es un repositorio git."),
    });

    await act(async () => {
      await result.current.pickRepo();
    });

    expect(addRepo).toHaveBeenCalledWith("/nuevo");
    expect(result.current.error).toBe("La carpeta no es un repositorio git.");
    expect(onRepoAdded).not.toHaveBeenCalled();
    expect(result.current.repoId).toBe("r1");
  });

  test("elegir repo lo añade, lo selecciona y hereda su perfil por defecto", async () => {
    const { result, addRepo, onRepoAdded } = setup();
    await act(async () => {
      await result.current.pickRepo();
    });
    expect(addRepo).toHaveBeenCalledWith("/nuevo");
    expect(onRepoAdded).toHaveBeenCalledWith(expect.objectContaining({ id: "r2" }));
    expect(result.current.repoId).toBe("r2");
    expect(result.current.loose).toBe(false);
  });

  test("cancelar el selector de repo no añade nada", async () => {
    const { result, addRepo } = setup({ pickDirectory: null });
    await act(async () => {
      await result.current.pickRepo();
    });
    expect(addRepo).not.toHaveBeenCalled();
    expect(result.current.repoId).toBe("r1");
  });

  test("carpeta suelta: elige carpeta y crea en modo adhoc sin rama ni worktree", async () => {
    const { result, create } = setup({ pickDirectory: "/tmp/libre" });
    act(() => result.current.selectLoose());
    await act(async () => {
      await result.current.pickLooseFolder();
    });
    expect(result.current.loose).toBe(true);
    expect(result.current.loosePath).toBe("/tmp/libre");
    act(() => result.current.setName("Libre"));
    act(() => result.current.toggleStartNow());
    expect(result.current.startNow).toBe(true);

    await act(async () => {
      await result.current.create();
    });
    expect(create).toHaveBeenCalledWith(
      expect.objectContaining({
        name: "Libre",
        repoId: null,
        projectPath: "/tmp/libre",
        mode: "adhoc",
        branch: null,
        base: null,
        worktreePath: null,
      }),
    );
  });

  test("carpeta suelta: cancelar el selector conserva el estado", async () => {
    const { result } = setup({ pickDirectory: null });
    act(() => result.current.selectLoose());
    await act(async () => {
      await result.current.pickLooseFolder();
    });
    expect(result.current.loosePath).toBe("");
  });

  test("valida el nombre vacío y muestra errores al crear", async () => {
    const { result, create } = setup({ createError: new Error("sin disco") });
    act(() => result.current.setName("   "));
    await act(async () => {
      await result.current.create();
    });
    expect(result.current.error).toBe("Ponle un nombre al workspace.");
    expect(create).not.toHaveBeenCalled();

    act(() => result.current.setName("Nuevo"));
    await act(async () => {
      await result.current.create();
    });
    expect(result.current.error).toBe("sin disco");
    expect(result.current.submitting).toBe(false);
  });

  test("modo principal y opciones de rama se envían en el input", async () => {
    const { result, create } = setup();
    act(() => {
      result.current.setName("Con rama");
      result.current.setMode("worktree");
      result.current.setBranch("feat/x");
      result.current.setBase("main");
      result.current.setWorktreePath("/wt/x");
      result.current.toggleFetchRemote();
      result.current.toggleUseExisting();
    });
    expect(result.current.fetchRemote).toBe(true);
    expect(result.current.useExisting).toBe(true);
    await act(async () => {
      await result.current.create();
    });
    expect(create).toHaveBeenCalledWith(
      expect.objectContaining({
        branch: "feat/x",
        base: "main",
        worktreePath: "/wt/x",
        useExistingBranch: true,
        fetch: true,
      }),
    );
  });

  test("sin perfil elegido envía los MCPs y skills marcados", async () => {
    const { result, create } = setup();
    const skill = {
      id: "s1",
      name: "Skill",
      description: "",
      path: "/skills/s1",
      source: "global",
    };
    act(() => {
      result.current.setName("Sin perfil");
      result.current.setProfileId(null);
      result.current.toggleMcp("mcp-a");
      result.current.toggleMcp("mcp-b");
      result.current.toggleMcp("mcp-a");
      result.current.toggleSkill(skill);
      result.current.toggleSkill(skill);
      result.current.toggleSkill({ ...skill, id: "s2", path: "/skills/s2" });
    });
    await act(async () => {
      await result.current.create();
    });
    expect(create).toHaveBeenCalledWith(
      expect.objectContaining({
        profileId: null,
        mcpNames: ["mcp-b"],
        skills: [{ id: "s2", path: "/skills/s2" }],
      }),
    );
  });

  test("crea un perfil rápido con selección y notifica el guardado", async () => {
    const { result, saveProfile, onProfileSaved } = setup();
    const skill = {
      id: "s1",
      name: "Skill",
      description: "",
      path: "/skills/s1",
      source: "global",
    };
    act(() => {
      result.current.toggleQuickOpen();
      result.current.setQuickName("Perfil Rápido");
      result.current.setQuickDescription("Descripción");
      result.current.toggleMcp("mcp-a");
      result.current.toggleSkill(skill);
    });
    expect(result.current.quickOpen).toBe(true);
    expect(result.current.quickSlug).toBe("perfil-rapido");

    await act(async () => {
      await result.current.createQuickProfile();
    });
    expect(saveProfile).toHaveBeenCalledWith(
      expect.objectContaining({
        id: "perfil-rapido",
        name: "Perfil Rápido",
        description: "Descripción",
        mcps: ["mcp-a"],
        skills: ["s1"],
      }),
    );
    expect(onProfileSaved).toHaveBeenCalledWith(expect.objectContaining({ id: "perfil-rapido" }));
    expect(result.current.profileId).toBe("perfil-rapido");
    expect(result.current.quickOpen).toBe(false);
    expect(result.current.quickName).toBe("");
    expect(result.current.savingProfile).toBe(false);
  });

  test("perfil rápido valida nombre y captura errores del puerto", async () => {
    const { result, saveProfile } = setup({ saveProfileError: new Error("id duplicado") });
    act(() => {
      result.current.toggleQuickOpen();
      result.current.setQuickName("!!!");
    });
    await act(async () => {
      await result.current.createQuickProfile();
    });
    expect(result.current.error).toContain("identificador válido");
    expect(saveProfile).not.toHaveBeenCalled();

    act(() => result.current.setQuickName("Válido"));
    await act(async () => {
      await result.current.createQuickProfile();
    });
    expect(result.current.error).toBe("id duplicado");
    expect(result.current.savingProfile).toBe(false);
    expect(result.current.quickOpen).toBe(true);
  });

  test("navegación: goToStep solo retrocede, back limpia el error", async () => {
    const { result } = setup({ createError: new Error("fallo") });
    act(() => {
      result.current.setName("Demo");
      result.current.next();
      result.current.next();
    });
    expect(result.current.step).toBe(2);
    act(() => result.current.goToStep(2));
    expect(result.current.step).toBe(2);
    act(() => result.current.goToStep(1));
    expect(result.current.step).toBe(1);

    await act(async () => {
      await result.current.create();
    });
    expect(result.current.error).toBe("fallo");
    act(() => result.current.back());
    expect(result.current.step).toBe(0);
    expect(result.current.error).toBeNull();
  });
});
