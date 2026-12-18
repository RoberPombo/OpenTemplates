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
});
