import { describe, expect, test, vi } from "vitest";
import { act, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { AppProvider } from "../../context/AppContext";
import { CompositionRoot } from "../../../CompositionRoot";
import { useFeatures } from "../useFeatures";
import type { FeatureGateway } from "../../../domain/repositories/FeatureGateway";
import type { FeatureProvisionOutcome } from "../../../domain/features/provision";
import type { FeatureDeletePreview } from "../../../domain/features/deletion";
import type { Feature } from "../../../domain/features/model";
import type { ProfileGateway } from "../../../domain/repositories/ProfileGateway";
import type { ChatServer } from "../../../domain/repositories/ChatGateway";
import type { ProfileManifest } from "../../../types";
import { makeFeature, makeRunner, makeStartedFeature } from "../../../tests/fixtures";

function fakeGateway(overrides: Partial<FeatureGateway> = {}): FeatureGateway {
  return {
    list: vi.fn(async () => [makeFeature()]),
    bootstrapCandidates: vi.fn(async () => ({ candidates: [], truncated: false })),
    save: vi.fn(async (feature) => feature),
    instructions: vi.fn(async () => ""),
    saveInstructions: vi.fn(async (_id: string, content: string) =>
      makeFeature({ instructions: content }),
    ),
    saveAgentsLayer: vi.fn(async (_id: string, _scope, _targetId, content: string) =>
      makeFeature({ globalInstructions: content }),
    ),
    deletePreview: vi.fn(async (id: string) => ({
      featureId: id,
      name: "Demo",
      directory: `/data/features/${id}`,
      worktrees: [],
      warnings: [],
    })),
    delete: vi.fn(async () => ({
      featureDeleted: true,
      removedWorktrees: ["/data/features/feat-1/meta"],
      removedBranches: ["feature/demo"],
      keptBranches: [],
      errors: [],
      warnings: [],
    })),
    provision: vi.fn(async (): Promise<FeatureProvisionOutcome> => ({
      feature: makeStartedFeature(),
      worktrees: [],
      warnings: [],
      errors: [],
      applied: [],
      blocked: false,
    })),
    artifacts: vi.fn(async () => []),
    writeArtifact: vi.fn(async (_id, name, content) => ({ name, content })),
    startRunner: vi.fn(async (id, profileId) => makeRunner(id, { profileId })),
    startStepRunner: vi.fn(async (id, stepId) =>
      makeRunner(id, { directory: `/data/features/${id}/${stepId}` }),
    ),
    runnerStatus: vi.fn(async () => null),
    stopRunner: vi.fn(async () => undefined),
    profileStatus: vi.fn(async () => []),
    updateTargetProfile: vi.fn(async () => ({
      targetId: null,
      name: "Demo",
      profileId: null,
      currentRevision: null,
      frozenRevision: null,
      subprofileId: null,
      subprofileCurrent: null,
      subprofileFrozen: null,
      pending: false,
    })),
    ...overrides,
  };
}

function deletePreview(overrides: Partial<FeatureDeletePreview> = {}): FeatureDeletePreview {
  return {
    featureId: "feat-1",
    name: "Demo",
    directory: "/data/features/feat-1",
    worktrees: [
      {
        role: "root",
        name: "Meta",
        repoPath: "/repos/meta",
        path: "/data/features/feat-1/meta",
        branch: "feature/demo",
        baseBranch: "main",
        exists: true,
        dirty: false,
        branchExists: true,
        branchPublished: false,
        branchInUse: null,
        protectReason: null,
      },
    ],
    warnings: [],
    ...overrides,
  };
}

/** Feature arrancada con sesión de coordinación ya creada: el hook no abre chat. */
function startedWithCoordinatorSession(overrides: Parameters<typeof makeFeature>[0] = {}): Feature {
  const started = makeStartedFeature(overrides);
  return {
    ...started,
    steps: started.steps.map((step) =>
      step.type === "coordinate" ? { ...step, sessionId: "ses-coord" } : step,
    ),
  };
}

const DECOMPOSITION_WITH_TARGETS = `\`\`\`feature-decomposition
{
  "requestTargets": [{ "name": "Back", "repoPath": "/repos/back", "scopes": ["api"] }],
  "proposeSteps": [{ "targetId": "target-web", "scopes": ["src"] }]
}
\`\`\``;

const DECOMPOSITION_WITHOUT_TARGETS = `\`\`\`feature-decomposition
{ "requestTargets": [], "proposeSteps": [] }
\`\`\``;

function fakeProfiles(): ProfileGateway {
  const manifest: ProfileManifest = {
    id: "implementador",
    name: "Implementador",
    description: "",
    version: 1,
    agents: ["implementer"],
    skills: [],
    mcps: [],
    commands: [],
    plugins: [],
    models: [],
    permissions: [],
    createdAt: 1,
    updatedAt: 1,
  };
  return {
    list: vi.fn(async () => [manifest]),
    save: vi.fn(async (profile) => profile),
    duplicate: vi.fn(async (_sourceId, profile) => profile),
    delete: vi.fn(async () => undefined),
    agentsMd: vi.fn(async () => ""),
    saveAgentsMd: vi.fn(async (_id, content) => content),
    globalAgentsMd: vi.fn(async () => ""),
    saveGlobalAgentsMd: vi.fn(async (_id, content) => content),
    machineAgentsMd: vi.fn(async () => ""),
    saveMachineAgentsMd: vi.fn(async () => undefined),
    repoAgentsMd: vi.fn(async () => ""),
    saveRepoAgentsMd: vi.fn(async () => undefined),
    listSubprofiles: vi.fn(async () => []),
    saveSubprofile: vi.fn(async (subprofile: any) => subprofile),
    deleteSubprofile: vi.fn(async () => undefined),
  };
}

function setup(
  gateway: FeatureGateway = fakeGateway(),
  options: { profiles?: ProfileGateway; chat?: ChatServer } = {},
) {
  const root = new CompositionRoot({
    features: gateway,
    confirm: { confirm: async () => true },
    ...(options.profiles ? { profiles: options.profiles } : {}),
    ...(options.chat ? { createChatServer: () => options.chat! } : {}),
  });
  const wrapper = ({ children }: { children: ReactNode }) => (
    <AppProvider root={root}>{children}</AppProvider>
  );
  return { root, gateway, ...renderHook(() => useFeatures(), { wrapper }) };
}

describe("useFeatures", () => {
  test("carga la lista al montar", async () => {
    const { result } = setup();
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    expect(result.current.features[0]?.id).toBe("feat-1");
    expect(result.current.selected).toBeNull();
  });

  test("start guarda, inserta y selecciona la feature", async () => {
    const gateway = fakeGateway();
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    const draft = makeFeature({ id: "feat-2", name: "Otra" });
    await act(async () => {
      await result.current.start(draft);
    });
    expect(gateway.save).toHaveBeenCalledWith(expect.objectContaining({ id: "feat-2" }));
    expect(result.current.selectedId).toBe("feat-2");
    expect(result.current.features.map((item) => item.id)).toEqual(["feat-1", "feat-2"]);
  });

  test("provision actualiza la feature, recarga artefactos y avisa de los worktrees", async () => {
    const outcome: FeatureProvisionOutcome = {
      feature: makeStartedFeature({ id: "feat-1" }),
      worktrees: [],
      warnings: ["aviso"],
      errors: [],
      applied: [],
      blocked: false,
    };
    const gateway = fakeGateway({ provision: vi.fn(async () => outcome) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    await act(async () => {
      await result.current.provision("feat-1");
    });
    expect(gateway.provision).toHaveBeenCalledWith("feat-1");
    expect(gateway.artifacts).toHaveBeenCalledWith("feat-1");
    expect(result.current.notice).toBe("Worktrees listos · 1 aviso(s).");
    expect(result.current.busyId).toBeNull();
    expect(result.current.features[0]?.status).not.toBe("draft");
  });

  test("provision bloqueada expone los errores y no anuncia éxito", async () => {
    const gateway = fakeGateway({
      provision: vi.fn(async () => ({
        feature: makeStartedFeature(),
        worktrees: [],
        warnings: [],
        errors: ["bootstrap roto"],
        applied: [],
        blocked: true,
      })),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    await act(async () => {
      await result.current.provision("feat-1");
    });
    expect(result.current.error).toBe("bootstrap roto");
    expect(result.current.notice).toBeNull();
  });

  test("pedir borrar abre la preview sin limpiar nada y se puede cancelar", async () => {
    const p = deletePreview();
    const gateway = fakeGateway({ deletePreview: vi.fn(async () => p) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.requestDelete("feat-1");
    });
    expect(gateway.deletePreview).toHaveBeenCalledWith("feat-1");
    expect(result.current.deletion?.preview).toEqual(p);
    expect(gateway.delete).not.toHaveBeenCalled();

    act(() => result.current.cancelDelete());
    expect(result.current.deletion).toBeNull();
    expect(result.current.features).toHaveLength(1);
  });

  test("confirmar el borrado limpia la feature y avisa", async () => {
    const gateway = fakeGateway();
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.requestDelete("feat-1");
    });
    await act(async () => {
      await result.current.confirmDelete(false);
    });

    expect(gateway.delete).toHaveBeenCalledWith("feat-1", false);
    expect(result.current.features).toHaveLength(0);
    expect(result.current.deletion).toBeNull();
    expect(result.current.notice).toContain("Feature eliminada");
  });

  test("un fallo parcial conserva la feature y deja reintentar", async () => {
    const gateway = fakeGateway({
      delete: vi.fn(async () => ({
        featureDeleted: false,
        removedWorktrees: ["/data/features/feat-1/meta"],
        removedBranches: [],
        keptBranches: [],
        errors: ["No se pudo quitar el worktree /data/features/feat-1/web"],
        warnings: [],
      })),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.requestDelete("feat-1");
    });
    await act(async () => {
      await result.current.confirmDelete(false);
    });

    expect(result.current.features).toHaveLength(1);
    expect(result.current.deletion?.error).toContain("No se pudo quitar el worktree");
    expect(result.current.deletion?.error).toContain("sigue en la lista");
    expect(gateway.deletePreview).toHaveBeenCalledTimes(2);
  });

  test("forceDirty llega al adaptador cuando se aceptan los cambios", async () => {
    const p = deletePreview({
      worktrees: [
        {
          role: "root",
          name: "Meta",
          repoPath: "/repos/meta",
          path: "/data/features/feat-1/meta",
          branch: "feature/demo",
          baseBranch: "main",
          exists: true,
          dirty: true,
          branchExists: true,
          branchPublished: false,
          branchInUse: null,
          protectReason: null,
        },
      ],
    });
    const gateway = fakeGateway({ deletePreview: vi.fn(async () => p) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.requestDelete("feat-1");
    });
    await act(async () => {
      await result.current.confirmDelete(true);
    });
    expect(gateway.delete).toHaveBeenCalledWith("feat-1", true);
  });

  test("aprobar con targets nuevos guarda el artefacto, provisiona y actualiza", async () => {
    const started = makeStartedFeature();
    let saved = started;
    const gateway = fakeGateway({
      list: vi.fn(async () => [started]),
      save: vi.fn(async (feature: Feature) => {
        saved = feature;
        return feature;
      }),
      provision: vi.fn(async (): Promise<FeatureProvisionOutcome> => ({
        feature: saved,
        worktrees: [],
        warnings: [],
        errors: [],
        applied: [],
        blocked: false,
      })),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.approveDecomposition(started.id, DECOMPOSITION_WITH_TARGETS);
    });

    expect(gateway.writeArtifact).toHaveBeenCalledWith(
      started.id,
      "DECOMPOSITION.md",
      DECOMPOSITION_WITH_TARGETS,
    );
    expect(gateway.save).toHaveBeenCalledWith(
      expect.objectContaining({
        id: started.id,
        targets: expect.arrayContaining([expect.objectContaining({ name: "Back" })]),
      }),
    );
    expect(gateway.provision).toHaveBeenCalledWith(started.id);
    expect(gateway.artifacts).toHaveBeenCalledWith(started.id);
    expect(result.current.features[0]?.targets.map((target) => target.name)).toContain("Back");
    expect(result.current.notice).toBe("Descomposición aprobada · 1 target(s) nuevos.");
    expect(result.current.error).toBeNull();
  });

  test("aprobar sin targets nuevos no provisiona y refresca los pasos", async () => {
    const started = makeStartedFeature();
    const gateway = fakeGateway({ list: vi.fn(async () => [started]) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.approveDecomposition(started.id, DECOMPOSITION_WITHOUT_TARGETS);
    });

    expect(gateway.provision).not.toHaveBeenCalled();
    expect(gateway.save).toHaveBeenCalledWith(expect.objectContaining({ id: started.id }));
    expect(result.current.features[0]?.status).toBe("running");
    expect(
      result.current.features[0]?.steps.find((step) => step.type === "coordinate")?.status,
    ).toBe("done");
    expect(result.current.notice).toBe("Descomposición aprobada y pasos refrescados.");
    expect(result.current.error).toBeNull();
  });

  test("una descomposición inválida expone el error y no guarda", async () => {
    const started = makeStartedFeature();
    const gateway = fakeGateway({ list: vi.fn(async () => [started]) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await expect(
        result.current.approveDecomposition(started.id, "# sin bloque de propuesta"),
      ).rejects.toThrow("feature-decomposition");
    });

    expect(gateway.save).not.toHaveBeenCalled();
    expect(result.current.error).toContain("feature-decomposition");
    expect(result.current.notice).toBeNull();
  });

  test("si falla la recarga de artefactos, la aprobación sigue adelante", async () => {
    const started = makeStartedFeature();
    const gateway = fakeGateway({
      list: vi.fn(async () => [started]),
      artifacts: vi.fn(async () => {
        throw new Error("disco no disponible");
      }),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.approveDecomposition(started.id, DECOMPOSITION_WITHOUT_TARGETS);
    });

    expect(gateway.save).toHaveBeenCalled();
    expect(result.current.artifacts).toEqual([]);
    expect(result.current.notice).toBe("Descomposición aprobada y pasos refrescados.");
  });

  test("aprobar o lanzar una feature que no está en la lista falla sin tocar el gateway", async () => {
    const gateway = fakeGateway();
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await expect(result.current.approveDecomposition("feat-x", "")).rejects.toThrow(
        "La feature no existe.",
      );
      await expect(result.current.launchCoordinator("feat-x", null)).rejects.toThrow(
        "La feature no existe.",
      );
    });

    expect(gateway.save).not.toHaveBeenCalled();
    expect(gateway.startRunner).not.toHaveBeenCalled();
  });

  test("reloadArtifacts recarga los artefactos de la feature seleccionada", async () => {
    const started = makeStartedFeature();
    const gateway = fakeGateway({
      list: vi.fn(async () => [started]),
      artifacts: vi.fn(async () => [{ name: "BRIEF.md", content: "brief" }]),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      result.current.select(started.id);
    });
    await act(async () => {
      await result.current.reloadArtifacts();
    });

    expect(gateway.artifacts).toHaveBeenCalledWith(started.id);
    expect(result.current.artifacts).toEqual([{ name: "BRIEF.md", content: "brief" }]);
  });

  test("lanzar el coordinador expone los avisos y conserva la selección", async () => {
    const feature = startedWithCoordinatorSession();
    const runner = makeRunner(feature.id, { warnings: ["falta el perfil del coordinador"] });
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      startRunner: vi.fn(async () => runner),
      runnerStatus: vi.fn(async () => runner),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      result.current.select(feature.id);
    });
    await act(async () => {
      await result.current.launchCoordinator(feature.id, "coord");
    });

    expect(gateway.startRunner).toHaveBeenCalledWith(feature.id, "coord");
    expect(result.current.coordinator).toEqual(runner);
    expect(result.current.notice).toBe("Coordinador listo · 1 aviso(s).");
    expect(result.current.error).toBeNull();
    expect(result.current.selectedId).toBe(feature.id);
    expect(result.current.coordinatorBusy).toBe(false);
  });

  test("si el coordinador falla, expone el error y no pierde la selección", async () => {
    const feature = startedWithCoordinatorSession();
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      startRunner: vi.fn(async () => {
        throw new Error("no se pudo arrancar el servidor");
      }),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      result.current.select(feature.id);
    });
    await act(async () => {
      await expect(result.current.launchCoordinator(feature.id, "coord")).rejects.toThrow(
        "no se pudo arrancar el servidor",
      );
    });

    expect(result.current.error).toBe("no se pudo arrancar el servidor");
    expect(result.current.notice).toBeNull();
    expect(result.current.coordinator).toBeNull();
    expect(result.current.coordinatorBusy).toBe(false);
    expect(result.current.selectedId).toBe(feature.id);
  });

  test("lanza un paso, guarda su sesión y abre su chat", async () => {
    const feature = makeStartedFeature({ kind: "chore" });
    const implement = feature.steps.find((step) => step.type === "implement")!;
    const runner = makeRunner(feature.id, {
      profileId: "implementador",
      directory: "/data/features/feat-1/web",
      server: { ...makeRunner().server, model: "provider/model" },
    });
    const chat = {
      session: {
        create: vi.fn(async () => ({ id: "ses-step" })),
        prompt: vi.fn(async () => undefined),
        remove: vi.fn(async () => undefined),
      },
    } as unknown as ChatServer;
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      startStepRunner: vi.fn(async () => runner),
    });
    const { result } = setup(gateway, { profiles: fakeProfiles(), chat });
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      result.current.select(feature.id);
    });
    await act(async () => {
      await result.current.launchStep(feature.id, implement.id, null);
    });

    const saved = result.current.features[0]?.steps.find((step) => step.id === implement.id);
    expect(saved).toMatchObject({ sessionId: "ses-step", status: "running" });
    expect(result.current.stepSession).toMatchObject({
      featureId: feature.id,
      stepId: implement.id,
      runner,
      open: true,
    });
    expect(result.current.notice).toBe("Paso lanzado.");
    expect(result.current.stepBusyId).toBeNull();
  });

  test("dos pasos seguidos conservan la sesión de cada uno", async () => {
    const feature = makeStartedFeature({
      kind: "chore",
      targets: [{ repoId: null, name: "Web", repoPath: "/repos/web", scopes: ["front", "back"] }],
    });
    const implementSteps = feature.steps.filter((step) => step.type === "implement");
    const chat = {
      session: {
        create: vi
          .fn()
          .mockResolvedValueOnce({ id: "ses-front" })
          .mockResolvedValueOnce({ id: "ses-back" }),
        prompt: vi.fn(async () => undefined),
        remove: vi.fn(async () => undefined),
      },
    } as unknown as ChatServer;
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      startStepRunner: vi.fn(async () => makeRunner(feature.id)),
    });
    const { result } = setup(gateway, { profiles: fakeProfiles(), chat });
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      result.current.select(feature.id);
    });
    await act(async () => {
      await result.current.launchStep(feature.id, implementSteps[0].id, null);
    });
    await act(async () => {
      await result.current.launchStep(feature.id, implementSteps[1].id, null);
    });

    const saved = result.current.features[0]?.steps.filter((step) => step.type === "implement");
    expect(saved?.map((step) => step.sessionId)).toEqual(["ses-front", "ses-back"]);
  });

  test("terminar un paso lo deja en revisión", async () => {
    const feature = makeStartedFeature({ kind: "chore" });
    const implement = feature.steps.find((step) => step.type === "implement")!;
    const running: Feature = {
      ...feature,
      steps: feature.steps.map((step) =>
        step.id === implement.id ? { ...step, status: "running", sessionId: "ses-step" } : step,
      ),
    };
    const gateway = fakeGateway({ list: vi.fn(async () => [running]) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.finishStep(feature.id, implement.id);
    });

    expect(result.current.features[0]?.steps.find((step) => step.id === implement.id)?.status).toBe(
      "awaiting-review",
    );
    expect(result.current.notice).toBe("Paso en revisión.");
  });

  test("la carga inicial fallida queda como error visible", async () => {
    const gateway = fakeGateway({
      list: vi.fn(async () => {
        throw new Error("backend caído");
      }),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.error).toBe("backend caído"));
    expect(result.current.features).toEqual([]);
  });

  test("seleccionar una feature carga coordinador, artefactos y estado de perfiles", async () => {
    const feature = makeStartedFeature();
    const runner = makeRunner(feature.id);
    const status = {
      targetId: "t1",
      name: "Web",
      profileId: "p1",
      currentRevision: 1,
      frozenRevision: 1,
      subprofileId: null,
      subprofileCurrent: null,
      subprofileFrozen: null,
      pending: false,
    };
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      runnerStatus: vi.fn(async () => runner),
      artifacts: vi.fn(async () => [{ name: "BRIEF.md", content: "brief" }]),
      profileStatus: vi.fn(async () => [status]),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    act(() => result.current.select(feature.id));
    await waitFor(() => {
      expect(result.current.coordinator).toEqual(runner);
      expect(result.current.artifacts).toEqual([{ name: "BRIEF.md", content: "brief" }]);
      expect(result.current.profileStatus).toEqual([status]);
    });

    act(() => result.current.clearSelection());
    expect(result.current.selected).toBeNull();
    expect(result.current.coordinator).toBeNull();
    expect(result.current.artifacts).toEqual([]);
    expect(result.current.profileStatus).toEqual([]);
  });

  test("si fallan las cargas al seleccionar deja estados vacíos sin romper", async () => {
    const feature = makeStartedFeature();
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      runnerStatus: vi.fn(async () => {
        throw new Error("runner");
      }),
      artifacts: vi.fn(async () => {
        throw new Error("artifacts");
      }),
      profileStatus: vi.fn(async () => {
        throw new Error("profiles");
      }),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    act(() => result.current.select(feature.id));
    await waitFor(() => {
      expect(gateway.runnerStatus).toHaveBeenCalled();
      expect(gateway.artifacts).toHaveBeenCalled();
      expect(gateway.profileStatus).toHaveBeenCalled();
    });
    expect(result.current.coordinator).toBeNull();
    expect(result.current.artifacts).toEqual([]);
    expect(result.current.profileStatus).toEqual([]);
  });

  test("leer, guardar instrucciones y capa AGENTS.md actualizan la feature y avisan", async () => {
    const feature = makeFeature();
    const savedInstructions = makeFeature({ instructions: "Haz esto" });
    const savedLayer = makeFeature({ globalInstructions: "Capa global" });
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      instructions: vi.fn(async () => "Instrucciones actuales"),
      saveInstructions: vi.fn(async () => savedInstructions),
      saveAgentsLayer: vi.fn(async () => savedLayer),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await expect(result.current.readInstructions(feature.id)).resolves.toBe(
      "Instrucciones actuales",
    );
    await act(async () => {
      await result.current.saveInstructions(feature.id, "Haz esto");
    });
    expect(result.current.features[0]?.instructions).toBe("Haz esto");
    expect(result.current.notice).toContain("Instrucciones guardadas");

    await act(async () => {
      await result.current.saveAgentsLayer(feature.id, "global", null, "Capa global");
    });
    expect(gateway.saveAgentsLayer).toHaveBeenCalledWith(feature.id, "global", null, "Capa global");
    expect(result.current.features[0]?.globalInstructions).toBe("Capa global");
    expect(result.current.notice).toContain("Capa AGENTS.md guardada");
  });

  test("updateTargetProfile inserta y luego actualiza la base del target", async () => {
    const feature = makeStartedFeature();
    const baseStatus = {
      targetId: "t1",
      name: "Web",
      profileId: "p1",
      currentRevision: 1,
      frozenRevision: 1,
      subprofileId: null,
      subprofileCurrent: null,
      subprofileFrozen: null,
      pending: false,
    };
    const updatedStatus = { ...baseStatus, name: "Web v2", currentRevision: 2 };
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      updateTargetProfile: vi
        .fn()
        .mockResolvedValueOnce(baseStatus)
        .mockResolvedValueOnce(updatedStatus),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    act(() => result.current.select(feature.id));
    await waitFor(() => expect(result.current.profileStatus).toEqual([]));

    await act(async () => {
      await result.current.updateTargetProfile(feature.id, "t1");
    });
    expect(result.current.profileStatus).toEqual([baseStatus]);
    expect(result.current.notice).toBe("Base de Web actualizada; se aplicará al arrancar.");

    await act(async () => {
      await result.current.updateTargetProfile(feature.id, "t1");
    });
    expect(result.current.profileStatus).toEqual([updatedStatus]);
    expect(gateway.updateTargetProfile).toHaveBeenCalledTimes(2);
  });

  test("parar el coordinador y sus errores", async () => {
    const feature = startedWithCoordinatorSession();
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      runnerStatus: vi.fn(async () => makeRunner(feature.id)),
      stopRunner: vi
        .fn()
        .mockResolvedValueOnce(undefined)
        .mockRejectedValueOnce(new Error("no responde")),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    act(() => result.current.select(feature.id));
    await waitFor(() => expect(result.current.coordinator).not.toBeNull());

    await act(async () => {
      await result.current.stopCoordinator(feature.id);
    });
    expect(result.current.coordinator).toBeNull();
    expect(result.current.notice).toBe("Coordinador parado. La sesión queda guardada.");
    expect(result.current.coordinatorBusy).toBe(false);

    await act(async () => {
      await result.current.stopCoordinator(feature.id);
    });
    expect(result.current.error).toBe("no responde");
  });

  test("provision propaga el fallo y limpia el busy", async () => {
    const gateway = fakeGateway({
      provision: vi.fn(async () => {
        throw new Error("git bloqueado");
      }),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));
    await act(async () => {
      await expect(result.current.provision("feat-1")).rejects.toThrow("git bloqueado");
    });
    expect(result.current.error).toBe("git bloqueado");
    expect(result.current.busyId).toBeNull();
  });

  test("launchStep rechaza inexistentes, evita duplicados y avisa al reabrir con aviso", async () => {
    const feature = makeStartedFeature({ kind: "chore" });
    const implement = feature.steps.find((step) => step.type === "implement")!;
    const existing: Feature = {
      ...feature,
      steps: feature.steps.map((step) =>
        step.id === implement.id
          ? { ...step, status: "running", sessionId: "ses-prev", contextHash: "h" }
          : step,
      ),
    };
    let release: ((runner: ReturnType<typeof makeRunner>) => void) | null = null;
    const runnerPromise = new Promise<ReturnType<typeof makeRunner>>((resolve) => {
      release = resolve;
    });
    const gateway = fakeGateway({
      list: vi.fn(async () => [existing]),
      startStepRunner: vi.fn(() => runnerPromise),
    });
    const { result } = setup(gateway, { profiles: fakeProfiles() });
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await expect(result.current.launchStep("feat-x", implement.id, null)).rejects.toThrow(
        "La feature no existe.",
      );
      await expect(result.current.finishStep("feat-x", implement.id)).rejects.toThrow(
        "La feature no existe.",
      );
      await expect(result.current.approveStep("feat-x", implement.id)).rejects.toThrow(
        "La feature no existe.",
      );
    });

    act(() => result.current.select(existing.id));
    let first: Promise<unknown> | undefined;
    await act(async () => {
      first = result.current.launchStep(existing.id, implement.id, null);
      await expect(result.current.launchStep(existing.id, implement.id, null)).resolves.toBeNull();
      release?.(makeRunner(existing.id, { warnings: ["contexto cambiado"] }));
      await first;
    });
    expect(result.current.notice).toBe("Sesión abierta · contexto cambiado");
    expect(result.current.stepSession).toMatchObject({ open: true });
    act(() => result.current.closeStepChat());
    expect(result.current.stepSession).toMatchObject({ open: false });
  });

  test("errores de launchStep, finishStep y approveStep se propagan y limpian busy", async () => {
    const launchFeature = makeStartedFeature({ id: "feat-launch", kind: "chore" });
    const launchStep = launchFeature.steps.find((step) => step.type === "implement")!;
    const rawRunning = makeStartedFeature({ id: "feat-run", kind: "chore" });
    const runningStep = rawRunning.steps.find((step) => step.type === "implement")!;
    const runningFeature: Feature = {
      ...rawRunning,
      steps: rawRunning.steps.map((step) =>
        step.id === runningStep.id ? { ...step, status: "running" } : step,
      ),
    };
    const rawReview = makeStartedFeature({ id: "feat-review", kind: "chore" });
    const reviewStep = rawReview.steps.find((step) => step.type === "implement")!;
    const reviewFeature: Feature = {
      ...rawReview,
      steps: rawReview.steps.map((step) =>
        step.id === reviewStep.id ? { ...step, status: "awaiting-review" } : step,
      ),
    };
    const gateway = fakeGateway({
      list: vi.fn(async () => [launchFeature, runningFeature, reviewFeature]),
      startStepRunner: vi.fn(async () => {
        throw new Error("sin worktree");
      }),
      save: vi.fn(async () => {
        throw new Error("no guarda");
      }),
    });
    const { result } = setup(gateway, { profiles: fakeProfiles() });
    await waitFor(() => expect(result.current.features).toHaveLength(3));

    await act(async () => {
      await expect(
        result.current.launchStep(launchFeature.id, launchStep.id, null),
      ).rejects.toThrow("sin worktree");
    });
    expect(result.current.error).toBe("sin worktree");
    expect(result.current.stepBusyId).toBeNull();

    await act(async () => {
      await expect(result.current.finishStep(runningFeature.id, runningStep.id)).rejects.toThrow(
        "no guarda",
      );
    });
    expect(result.current.error).toBe("no guarda");

    await act(async () => {
      await expect(result.current.approveStep(reviewFeature.id, reviewStep.id)).rejects.toThrow(
        "no guarda",
      );
    });
    expect(result.current.error).toBe("no guarda");
  });

  test("aprobar el paso lo marca como done y avisa", async () => {
    const feature = makeStartedFeature({ kind: "chore" });
    const implement = feature.steps.find((step) => step.type === "implement")!;
    const awaiting: Feature = {
      ...feature,
      steps: feature.steps.map((step) =>
        step.id === implement.id ? { ...step, status: "awaiting-review" } : step,
      ),
    };
    const gateway = fakeGateway({ list: vi.fn(async () => [awaiting]) });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.approveStep(feature.id, implement.id);
    });
    expect(result.current.notice).toBe("Paso aprobado.");
    expect(result.current.features[0]?.steps.find((step) => step.id === implement.id)?.status).toBe(
      "done",
    );
  });

  test("saveArtifact añade, actualiza y exige selección", async () => {
    const feature = makeStartedFeature();
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      writeArtifact: vi.fn(async (_id, name, content) => ({ name, content })),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await expect(result.current.saveArtifact("BRIEF.md", "x")).rejects.toThrow(
      "No hay una feature seleccionada.",
    );
    act(() => result.current.select(feature.id));
    await waitFor(() => expect(result.current.artifacts).toEqual([]));

    await act(async () => {
      await result.current.saveArtifact("BRIEF.md", "v1");
    });
    expect(result.current.artifacts).toEqual([{ name: "BRIEF.md", content: "v1" }]);
    await act(async () => {
      await result.current.saveArtifact("BRIEF.md", "v2");
    });
    expect(result.current.artifacts).toEqual([{ name: "BRIEF.md", content: "v2" }]);
  });

  test("errores al pedir preview de borrado y al borrar quedan visibles", async () => {
    const gateway = fakeGateway({
      deletePreview: vi
        .fn()
        .mockRejectedValueOnce(new Error("preview rota"))
        .mockResolvedValueOnce(deletePreview()),
      delete: vi.fn(async () => {
        throw new Error("disco ocupado");
      }),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await act(async () => {
      await result.current.requestDelete("feat-1");
    });
    expect(result.current.error).toBe("preview rota");
    expect(result.current.deletion).toBeNull();

    await act(async () => {
      await result.current.requestDelete("feat-1");
    });
    expect(result.current.deletion).not.toBeNull();

    let resultOutcome: unknown;
    await act(async () => {
      resultOutcome = await result.current.confirmDelete(false);
    });
    expect(resultOutcome).toBeNull();
    expect(result.current.deletion?.error).toBe("disco ocupado");
    expect(result.current.deletion?.busy).toBe(false);
  });

  test("confirmDelete sin preview devuelve null y borrar con selección limpia la selección", async () => {
    const feature = makeStartedFeature();
    const gateway = fakeGateway({
      list: vi.fn(async () => [feature]),
      deletePreview: vi.fn(async () => deletePreview()),
      delete: vi.fn(async () => ({
        featureDeleted: true,
        removedWorktrees: [],
        removedBranches: [],
        keptBranches: [],
        errors: [],
        warnings: [],
      })),
    });
    const { result } = setup(gateway);
    await waitFor(() => expect(result.current.features).toHaveLength(1));

    await expect(result.current.confirmDelete(false)).resolves.toBeNull();

    act(() => result.current.select(feature.id));
    await act(async () => {
      await result.current.requestDelete(feature.id);
    });
    act(() => result.current.cancelDelete());
    expect(result.current.deletion).toBeNull();

    await act(async () => {
      await result.current.requestDelete(feature.id);
    });
    await act(async () => {
      await result.current.confirmDelete(false);
    });
    expect(result.current.features).toHaveLength(0);
    expect(result.current.selectedId).toBeNull();
  });
});
