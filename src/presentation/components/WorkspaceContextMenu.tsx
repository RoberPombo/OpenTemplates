/**
 * Menú contextual de un workspace en la barra lateral: abrir, arrancar/parar,
 * reparar y eliminar sin llenar la cabecera de botones. Implementación propia
 * (sin Base UI) para no meter el menú y su posición en el bundle inicial.
 */
// oxlint-disable jsx-a11y/no-static-element-interactions -- el wrapper delega el menú contextual y el teclado al botón hijo.
import { Fragment, useEffect, useRef, useState, type KeyboardEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import type { Workspace } from "../../types";

type Props = {
  workspace: Workspace;
  running: boolean;
  starting: boolean;
  suspended: boolean;
  canRepair: boolean;
  onOpen: () => void;
  onStart: () => void;
  onStop: () => void;
  onRepair: () => void;
  onDelete: () => void;
  children: ReactNode;
};

type MenuItem = {
  id: string;
  label: string;
  onSelect: () => void;
  disabled?: boolean;
  danger?: boolean;
  separatorBefore?: boolean;
};

type Position = { x: number; y: number };

export function WorkspaceContextMenu({
  workspace,
  running,
  starting,
  suspended,
  canRepair,
  onOpen,
  onStart,
  onStop,
  onRepair,
  onDelete,
  children,
}: Props) {
  const [position, setPosition] = useState<Position | null>(null);
  const triggerRef = useRef<HTMLDivElement>(null);
  const menuRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef<Array<HTMLButtonElement | null>>([]);

  const items: MenuItem[] = [
    { id: "open", label: "Abrir workspace", onSelect: onOpen },
    running
      ? { id: "stop", label: "Parar workspace", onSelect: onStop }
      : {
          id: "start",
          label: starting ? "Arrancando…" : suspended ? "Reanudar contexto" : "Arrancar workspace",
          onSelect: onStart,
          disabled: starting || Boolean(workspace.missing),
        },
    ...(canRepair ? [{ id: "repair", label: "Reparar worktree", onSelect: onRepair }] : []),
    {
      id: "delete",
      label: "Eliminar workspace…",
      onSelect: onDelete,
      danger: true,
      separatorBefore: true,
    },
  ];

  function close() {
    setPosition(null);
    triggerRef.current?.querySelector<HTMLElement>("button")?.focus();
  }

  function openAtPoint(point: Position) {
    setPosition({
      x: Math.max(8, Math.min(point.x, window.innerWidth - 260)),
      y: Math.max(8, Math.min(point.y, window.innerHeight - 220)),
    });
  }

  const firstEnabledIndex = items.findIndex((item) => !item.disabled);

  useEffect(() => {
    if (!position) return;
    itemRefs.current[firstEnabledIndex]?.focus();

    function onPointerDown(event: PointerEvent) {
      if (!menuRef.current?.contains(event.target as Node)) setPosition(null);
    }
    function onWindowChange() {
      setPosition(null);
    }
    document.addEventListener("pointerdown", onPointerDown);
    window.addEventListener("resize", onWindowChange);
    window.addEventListener("blur", onWindowChange);
    return () => {
      document.removeEventListener("pointerdown", onPointerDown);
      window.removeEventListener("resize", onWindowChange);
      window.removeEventListener("blur", onWindowChange);
    };
  }, [position, firstEnabledIndex]);

  function onTriggerKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key !== "ContextMenu" && !(event.shiftKey && event.key === "F10")) return;
    event.preventDefault();
    const target = event.target instanceof HTMLElement ? event.target : triggerRef.current;
    const rect = target?.getBoundingClientRect();
    if (!rect) return;
    openAtPoint({ x: rect.left + rect.width / 2, y: rect.bottom });
  }

  function onMenuKeyDown(event: KeyboardEvent<HTMLDivElement>) {
    if (event.key === "Escape") {
      event.preventDefault();
      close();
      return;
    }
    if (
      event.key !== "ArrowDown" &&
      event.key !== "ArrowUp" &&
      event.key !== "Home" &&
      event.key !== "End"
    ) {
      return;
    }
    event.preventDefault();
    const enabled = items
      .map((item, index) => (!item.disabled ? index : -1))
      .filter((index) => index >= 0);
    if (enabled.length === 0) return;
    const current = itemRefs.current.findIndex((node) => node === document.activeElement);
    const at = enabled.indexOf(current);
    const next =
      event.key === "Home"
        ? enabled[0]
        : event.key === "End"
          ? enabled[enabled.length - 1]
          : enabled[(at + (event.key === "ArrowDown" ? 1 : -1) + enabled.length) % enabled.length];
    itemRefs.current[next]?.focus();
  }

  function select(item: MenuItem) {
    if (item.disabled) return;
    close();
    item.onSelect();
  }

  return (
    <div
      ref={triggerRef}
      className="workspace-context-trigger"
      onContextMenu={(event) => {
        event.preventDefault();
        event.stopPropagation();
        openAtPoint({ x: event.clientX, y: event.clientY });
      }}
      onKeyDown={onTriggerKeyDown}
    >
      {children}
      {position &&
        createPortal(
          <div
            ref={menuRef}
            className="context-menu"
            role="menu"
            aria-label={`Acciones de ${workspace.name}`}
            tabIndex={-1}
            style={{ left: position.x, top: position.y }}
            onKeyDown={onMenuKeyDown}
          >
            <div className="context-menu-label">{workspace.name}</div>
            {items.map((item, index) => (
              <Fragment key={item.id}>
                {item.separatorBefore && <hr className="context-menu-separator" />}
                <button
                  ref={(node) => {
                    itemRefs.current[index] = node;
                  }}
                  type="button"
                  role="menuitem"
                  tabIndex={-1}
                  aria-disabled={item.disabled ? "true" : undefined}
                  className={`context-menu-item ${item.danger ? "danger" : ""}`}
                  onClick={() => select(item)}
                >
                  {item.label}
                </button>
              </Fragment>
            ))}
          </div>,
          document.body,
        )}
    </div>
  );
}
