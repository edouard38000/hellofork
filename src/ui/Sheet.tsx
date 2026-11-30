import { useEffect, useRef, useState, type ReactNode } from "react";
import { Icon } from "./Icon";

const SWIPE_CLOSE_PX = 90;

/**
 * Bottom sheet that always lets you out: the × button, a swipe down on its top bar, a tap outside, or Escape.
 * While dragging only `transform` changes.
 */
export function Sheet({ label, onClose, children, className = "" }: { label: string; onClose: () => void; children: ReactNode; className?: string }) {
  const [dy, setDy] = useState(0);
  const start = useRef<number | null>(null);

  useEffect(() => {
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => {
      document.body.style.overflow = prev;
      window.removeEventListener("keydown", onKey);
    };
  }, [onClose]);

  const end = () => {
    if (start.current !== null && dy > SWIPE_CLOSE_PX) onClose();
    start.current = null;
    setDy(0);
  };

  return (
    <div className="sheet-backdrop" onClick={onClose} data-testid="sheet-backdrop">
      <div
        className={`sheet ${className}`}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        onClick={(e) => e.stopPropagation()}
        style={dy ? { transform: `translateY(${dy}px)`, transition: "none" } : undefined}
      >
        <div
          className="sheet__bar"
          onPointerDown={(e) => {
            start.current = e.clientY;
            (e.currentTarget as HTMLElement).setPointerCapture?.(e.pointerId);
          }}
          onPointerMove={(e) => start.current !== null && setDy(Math.max(0, e.clientY - start.current))}
          onPointerUp={end}
          onPointerCancel={end}
        >
          <span className="sheet__grip" aria-hidden />
          <button type="button" className="icon-btn sheet__close" aria-label="Close" onClick={onClose} onPointerDown={(e) => e.stopPropagation()}>
            <Icon name="close" size={22} />
          </button>
        </div>
        <div className="sheet__body">{children}</div>
      </div>
    </div>
  );
}
