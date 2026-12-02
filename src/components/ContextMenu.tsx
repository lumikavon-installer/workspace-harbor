import { useEffect } from "react";
import type { ReactNode } from "react";
import { createPortal } from "react-dom";

export function ContextMenu({
  x,
  y,
  onClose,
  children,
}: {
  x: number;
  y: number;
  onClose: () => void;
  children: ReactNode;
}) {
  useEffect(() => {
    const handler = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [onClose]);
  const left = Math.max(8, Math.min(x, window.innerWidth - 232));
  const top = Math.max(8, Math.min(y, window.innerHeight - 360));
  return createPortal(
    <>
      <div
        className="context-scrim"
        aria-hidden="true"
        onMouseDown={onClose}
        onContextMenu={(event) => {
          event.preventDefault();
          onClose();
        }}
      />
      <div
        className="context-menu"
        role="menu"
        style={{ left, top }}
        onContextMenu={(event) => event.preventDefault()}
      >
        {children}
      </div>
    </>,
    document.body,
  );
}
