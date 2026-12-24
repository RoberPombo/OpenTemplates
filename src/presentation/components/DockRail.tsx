/**
 * Riel vertical de paneles del workspace, al estilo de OpenChamber: los iconos
 * viven en el borde derecho y abren el panel a su izquierda (nunca debajo).
 */
import type { ReactNode } from "react";

export type WorkspaceDockTab =
  | "resumen"
  | "contexto"
  | "cambios"
  | "ficheros"
  | "logs"
  | "media"
  | "terminal"
  | "vista";

export const DOCK_TABS: readonly { id: WorkspaceDockTab; label: string }[] = [
  { id: "resumen", label: "Resumen" },
  { id: "contexto", label: "Contexto" },
  { id: "cambios", label: "Cambios" },
  { id: "ficheros", label: "Ficheros" },
  { id: "logs", label: "Logs" },
  { id: "media", label: "Media" },
  { id: "terminal", label: "Terminal" },
  { id: "vista", label: "Vista" },
];

export function isInspectorTab(
  tab: WorkspaceDockTab,
): tab is "resumen" | "contexto" | "cambios" | "ficheros" | "logs" | "media" {
  return (
    tab === "resumen" ||
    tab === "contexto" ||
    tab === "cambios" ||
    tab === "ficheros" ||
    tab === "logs" ||
    tab === "media"
  );
}

export function dockLabel(tab: WorkspaceDockTab): string {
  return DOCK_TABS.find((item) => item.id === tab)?.label ?? tab;
}

const ICONS: Record<WorkspaceDockTab, ReactNode> = {
  resumen: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <path d="M3 9h18M9 9v11" />
    </>
  ),
  contexto: (
    <>
      <path d="M4 18V9M9.5 18V5M15 18v-7M20 18V7" />
    </>
  ),
  cambios: (
    <>
      <circle cx="6" cy="6" r="2.2" />
      <circle cx="6" cy="18" r="2.2" />
      <circle cx="18" cy="12" r="2.2" />
      <path d="M6 8.2v7.6M8.2 12H15.8" />
    </>
  ),
  ficheros: (
    <>
      <path d="M4 4.5A1.5 1.5 0 0 1 5.5 3H10l2 2.5h6.5A1.5 1.5 0 0 1 20 7v12.5A1.5 1.5 0 0 1 18.5 21h-13A1.5 1.5 0 0 1 4 19.5Z" />
    </>
  ),
  logs: (
    <>
      <path d="M5 5h14M5 10h14M5 15h9M5 20h11" />
      <circle cx="3" cy="10" r="0.6" fill="currentColor" />
      <circle cx="3" cy="15" r="0.6" fill="currentColor" />
      <circle cx="3" cy="20" r="0.6" fill="currentColor" />
    </>
  ),
  media: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <circle cx="8.5" cy="9.5" r="1.5" />
      <path d="m4 17 5-5 3.5 3.5L16 12l4 4" />
    </>
  ),
  terminal: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <path d="m7 9 3 3-3 3M12.5 15H17" />
    </>
  ),
  vista: (
    <>
      <path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12Z" />
      <circle cx="12" cy="12" r="3" />
    </>
  ),
};

function DockIcon({ tab }: { tab: WorkspaceDockTab }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      {ICONS[tab]}
    </svg>
  );
}

export function DockRail({
  active,
  onSelect,
}: {
  active: WorkspaceDockTab | null;
  onSelect: (tab: WorkspaceDockTab) => void;
}) {
  return (
    <nav className="dock-rail" aria-label="Paneles del workspace">
      {DOCK_TABS.map((tab) => (
        <button
          key={tab.id}
          type="button"
          className={`dock-rail-button ${active === tab.id ? "active" : ""}`}
          aria-label={tab.label}
          aria-pressed={active === tab.id}
          title={active === tab.id ? `Cerrar ${tab.label}` : `Abrir ${tab.label}`}
          onClick={() => onSelect(tab.id)}
        >
          <DockIcon tab={tab.id} />
        </button>
      ))}
    </nav>
  );
}
