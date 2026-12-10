import { describe, expect, test, vi } from "vitest";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { FeatureView } from "../FeatureView";
import type { Feature } from "../../../domain/features/model";
import { makeFeature, makeStartedFeature } from "../../../tests/fixtures";

function started(overrides: Parameters<typeof makeFeature>[0] = {}): Feature {
  return makeStartedFeature(overrides);
}
describe("FeatureView", () => {
  test("muestra alcance, pasos y el siguiente paso listo", () => {
    render(
      <FeatureView
        feature={started()}
        artifacts={[]}
        profiles={[]}
        defaultProfileId={null}
        runner={null}
        stepRunner={null}
        openStepId={null}
        stepBusyId={null}
        coordinatorBusy={false}
        busy={false}
        notice={null}
        error={null}
        onProvision={() => {}}
        onSaveArtifact={async () => undefined}
        onLoadInstructions={async () => ""}
        onSaveInstructions={async () => undefined}
        onSaveAgentsLayer={async () => undefined}
        onReloadArtifacts={async () => undefined}
        onLaunchCoordinator={async () => undefined}
        onStopCoordinator={async () => undefined}
        onApproveDecomposition={async () => undefined}
        onLaunchStep={async () => undefined}
        onFinishStep={async () => undefined}
        onApproveStep={async () => undefined}
        onCloseStepChat={() => {}}
        onDelete={() => {}}
        onBack={() => {}}
      />,
    );

    expect(screen.getByRole("heading", { name: "Checkout con Stripe" })).toBeInTheDocument();
    expect(screen.getByText("Feature")).toBeInTheDocument();
    expect(screen.getByText("Confirmada")).toBeInTheDocument();
    expect(screen.getByText("/data/features/feat-1/web")).toBeInTheDocument();
    expect(screen.getByText("Coordinación")).toBeInTheDocument();
    expect(screen.getByText("Plan · Web")).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Instrucciones del worktree" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Reglas de la plantilla" })).toBeInTheDocument();
    expect(screen.getAllByText("siguiente")).toHaveLength(1);
  });

  test("guarda las capas AGENTS.md de la feature sin tocar los AGENTS.md reales", async () => {
    const user = userEvent.setup();
    const onSaveAgentsLayer = vi.fn(async () => undefined);
    render(
      <FeatureView
        feature={started()}
        artifacts={[]}
        profiles={[]}
        defaultProfileId={null}
        runner={null}
        stepRunner={null}
        openStepId={null}
        stepBusyId={null}
        coordinatorBusy={false}
        busy={false}
        notice={null}
        error={null}
        onProvision={() => {}}
        onSaveArtifact={async () => undefined}
        onLoadInstructions={async () => ""}
        onSaveInstructions={async () => undefined}
        onSaveAgentsLayer={onSaveAgentsLayer}
        onReloadArtifacts={async () => undefined}
        onLaunchCoordinator={async () => undefined}
        onStopCoordinator={async () => undefined}
        onApproveDecomposition={async () => undefined}
        onLaunchStep={async () => undefined}
        onFinishStep={async () => undefined}
        onApproveStep={async () => undefined}
        onCloseStepChat={() => {}}
        onDelete={() => {}}
        onBack={() => {}}
      />,
    );

    await user.type(screen.getByLabelText("AGENTS.md global"), "regla global");
    await user.click(screen.getByRole("button", { name: "Guardar reglas" }));

    expect(onSaveAgentsLayer).toHaveBeenCalledWith("feat-1", "global", null, "regla global");
    expect(onSaveAgentsLayer).toHaveBeenCalledWith("feat-1", "target", "target-web", "");
  });

  test("preparar worktrees avisa y deshabilita mientras trabaja", async () => {
    const user = userEvent.setup();
    const onProvision = vi.fn();
    const { rerender } = render(
      <FeatureView
        feature={started()}
        artifacts={[]}
        profiles={[]}
        defaultProfileId={null}
        runner={null}
        stepRunner={null}
        openStepId={null}
        stepBusyId={null}
        coordinatorBusy={false}
        busy={false}
        notice={null}
        error={null}
        onProvision={onProvision}
        onSaveArtifact={async () => undefined}
        onLoadInstructions={async () => ""}
        onSaveInstructions={async () => undefined}
        onSaveAgentsLayer={async () => undefined}
        onReloadArtifacts={async () => undefined}
        onLaunchCoordinator={async () => undefined}
        onStopCoordinator={async () => undefined}
        onApproveDecomposition={async () => undefined}
        onLaunchStep={async () => undefined}
        onFinishStep={async () => undefined}
        onApproveStep={async () => undefined}
        onCloseStepChat={() => {}}
        onDelete={() => {}}
        onBack={() => {}}
      />,
    );

    await user.click(screen.getByRole("button", { name: "Preparar worktrees" }));
    expect(onProvision).toHaveBeenCalledTimes(1);

    rerender(
      <FeatureView
        feature={started()}
        artifacts={[]}
        profiles={[]}
        defaultProfileId={null}
        runner={null}
        stepRunner={null}
        openStepId={null}
        stepBusyId={null}
        coordinatorBusy={false}
        busy
        notice={null}
        error={null}
        onProvision={onProvision}
        onSaveArtifact={async () => undefined}
        onLoadInstructions={async () => ""}
        onSaveInstructions={async () => undefined}
        onSaveAgentsLayer={async () => undefined}
        onReloadArtifacts={async () => undefined}
        onLaunchCoordinator={async () => undefined}
        onStopCoordinator={async () => undefined}
        onApproveDecomposition={async () => undefined}
        onLaunchStep={async () => undefined}
        onFinishStep={async () => undefined}
        onApproveStep={async () => undefined}
        onCloseStepChat={() => {}}
        onDelete={() => {}}
        onBack={() => {}}
      />,
    );
    expect(screen.getByRole("button", { name: "Preparando…" })).toBeDisabled();
  });

  test("en flujo rápido ofrece lanzar la implementación", () => {
    render(
      <FeatureView
        feature={started({ kind: "chore" })}
        artifacts={[]}
        profiles={[
          {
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
          },
        ]}
        defaultProfileId={null}
        runner={null}
        stepRunner={null}
        openStepId={null}
        stepBusyId={null}
        coordinatorBusy={false}
        busy={false}
        notice={null}
        error={null}
        onProvision={() => {}}
        onSaveArtifact={async () => undefined}
        onLoadInstructions={async () => ""}
        onSaveInstructions={async () => undefined}
        onSaveAgentsLayer={async () => undefined}
        onReloadArtifacts={async () => undefined}
        onLaunchCoordinator={async () => undefined}
        onStopCoordinator={async () => undefined}
        onApproveDecomposition={async () => undefined}
        onLaunchStep={async () => undefined}
        onFinishStep={async () => undefined}
        onApproveStep={async () => undefined}
        onCloseStepChat={() => {}}
        onDelete={() => {}}
        onBack={() => {}}
      />,
    );

    expect(screen.getByRole("button", { name: "Lanzar sesión" })).toBeInTheDocument();
    expect(screen.getByLabelText("Perfil de Implementación · Web")).toBeInTheDocument();
  });

  test("muestra el error de bootstrap bloqueado", () => {
    render(
      <FeatureView
        feature={{ ...started(), status: "blocked" }}
        artifacts={[]}
        profiles={[]}
        defaultProfileId={null}
        runner={null}
        stepRunner={null}
        openStepId={null}
        stepBusyId={null}
        coordinatorBusy={false}
        busy={false}
        notice={null}
        error="Bootstrap obligatorio «.env»: falta .env en el checkout principal."
        onProvision={() => {}}
        onSaveArtifact={async () => undefined}
        onLoadInstructions={async () => ""}
        onSaveInstructions={async () => undefined}
        onSaveAgentsLayer={async () => undefined}
        onReloadArtifacts={async () => undefined}
        onLaunchCoordinator={async () => undefined}
        onStopCoordinator={async () => undefined}
        onApproveDecomposition={async () => undefined}
        onLaunchStep={async () => undefined}
        onFinishStep={async () => undefined}
        onApproveStep={async () => undefined}
        onCloseStepChat={() => {}}
        onDelete={() => {}}
        onBack={() => {}}
      />,
    );

    expect(screen.getByText("Bloqueada")).toBeInTheDocument();
    expect(screen.getByText(/Bootstrap obligatorio/)).toBeInTheDocument();
  });
});
