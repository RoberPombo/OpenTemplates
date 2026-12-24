/** Panel lateral activo del workspace: Inspector, vista previa o terminal. */
import { lazy, Suspense } from "react";
import type { CompositionRoot } from "../../CompositionRoot";
import type { ChatServer } from "../../domain/repositories/ChatGateway";
import type { ServerInfo, Workspace } from "../../types";
import { Button } from "./ui";
import { dockLabel, isInspectorTab, type WorkspaceDockTab } from "./DockRail";

const Inspector = lazy(() =>
  import("./Inspector").then((module) => ({ default: module.Inspector })),
);
const PreviewDock = lazy(() =>
  import("./PreviewDock").then((module) => ({ default: module.PreviewDock })),
);
const TerminalDock = lazy(() =>
  import("./TerminalDock").then((module) => ({ default: module.TerminalDock })),
);

type Props = {
  dock: WorkspaceDockTab;
  workspace: Workspace;
  server: ServerInfo;
  client: ChatServer;
  sessionId: string | null;
  onUpdated: (workspace: Workspace, warnings: string[]) => void;
  onClose: () => void;
  previewGateway: ReturnType<CompositionRoot["providePreviewGateway"]>;
  terminalGateway: ReturnType<CompositionRoot["provideTerminalGateway"]> | null;
  preferences: CompositionRoot["preferences"];
};

export function WorkspaceDockPanel({
  dock,
  workspace,
  server,
  client,
  sessionId,
  onUpdated,
  onClose,
  previewGateway,
  terminalGateway,
  preferences,
}: Props) {
  return (
    <aside className={`dock-panel dock-${dock}`} aria-label={`Panel: ${dockLabel(dock)}`}>
      {isInspectorTab(dock) ? (
        <>
          <header className="dock-head">
            <strong>{dockLabel(dock)}</strong>
            <Button variant="icon" aria-label="Cerrar panel" title="Cerrar panel" onClick={onClose}>
              ×
            </Button>
          </header>
          <Suspense fallback={null}>
            <Inspector
              workspace={workspace}
              client={client}
              server={server}
              sessionId={sessionId}
              tab={dock}
              onUpdated={onUpdated}
            />
          </Suspense>
        </>
      ) : dock === "vista" ? (
        <Suspense fallback={null}>
          <PreviewDock
            gateway={previewGateway}
            preferences={preferences}
            workspace={workspace}
            client={client}
            sessionId={sessionId}
            contextHash={server.contextHash}
            onClose={onClose}
          />
        </Suspense>
      ) : terminalGateway ? (
        <Suspense fallback={null}>
          <TerminalDock
            gateway={terminalGateway}
            directory={workspace.projectPath}
            contextHash={server.contextHash}
            onClose={onClose}
          />
        </Suspense>
      ) : null}
    </aside>
  );
}
