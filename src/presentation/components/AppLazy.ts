/** Componentes perezosos del shell: solo se piden al abrirse o pedirlos. */
import { lazy } from "react";

/** La vista del workspace solo se carga al abrir uno (incluido el del arranque). */
export const WorkspaceView = lazy(() =>
  import("./WorkspaceView").then((module) => ({ default: module.WorkspaceView })),
);
export const SettingsDialog = lazy(() =>
  import("./SettingsDialog").then((module) => ({ default: module.SettingsDialog })),
);
/** La vista de feature solo se carga al abrir una. */
export const FeatureView = lazy(() =>
  import("./FeatureView").then((module) => ({ default: module.FeatureView })),
);
/** El alta de una feature solo se monta al abrir su diálogo. */
export const FeatureDialog = lazy(() =>
  import("./FeatureDialog").then((module) => ({ default: module.FeatureDialog })),
);
/** La confirmación de borrado solo se monta al pedirla. */
export const DeleteFeatureDialog = lazy(() =>
  import("./DeleteFeatureDialog").then((module) => ({ default: module.DeleteFeatureDialog })),
);
/** El aviso de actualización solo se monta cuando el updater encuentra una. */
export const UpdateDialog = lazy(() =>
  import("./UpdateDialog").then((module) => ({ default: module.UpdateDialog })),
);
/** El alta de un workspace solo se monta al abrir su wizard. */
export const CreateWorkspace = lazy(() =>
  import("./CreateWorkspace").then((module) => ({ default: module.CreateWorkspace })),
);
/** La lista de sesiones solo se monta al desplegar un workspace en marcha. */
export const WorkspaceSessions = lazy(() =>
  import("./WorkspaceSessions").then((module) => ({ default: module.WorkspaceSessions })),
);
/** La ficha solo se pide al pasar el ratón por un workspace. */
export const WorkspaceMetaCard = lazy(() =>
  import("./WorkspaceMetaCard").then((module) => ({ default: module.WorkspaceMetaCard })),
);
/** La paleta solo se monta al abrirla. */
export const CommandPalette = lazy(() =>
  import("./CommandPalette").then((module) => ({ default: module.CommandPalette })),
);
export const PerformanceCapture = import.meta.env.DEV
  ? lazy(() => import("./PerformanceCapture"))
  : null;
