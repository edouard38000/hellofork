import { useEffect, useRef, type ReactNode } from "react";
import { Icon } from "./Icon";
import "./modal.css";

/**
 * A modal over the current screen, on the native <dialog> (`showModal`: the page behind is inert and focus stays
 * inside). It closes with the × button, a click on the backdrop, or Escape; `onClose` runs once. `sheet` makes it a
 * full-screen sheet (phone width, the Phone companion). Where `showModal` is missing (the test DOM) it opens as a
 * plain open dialog and the same three ways out still work.
 */
export function Modal({ label, onClose, children, sheet = false, className = "" }: { label: string; onClose: () => void; children: ReactNode; sheet?: boolean; className?: string }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const closeBtn = useRef<HTMLButtonElement>(null);
  const done = useRef(false);
  // A press that started inside the panel (selecting text, say) and ended outside it is not a backdrop click.
  const pressedBackdrop = useRef(false);
  const close = () => {
    if (done.current) return;
    done.current = true;
    onClose();
  };

  useEffect(() => {
    const d = dialog.current;
    if (!d) return;
    if (typeof d.showModal === "function") {
      if (!d.open) d.showModal();
    } else d.setAttribute("open", "");
    closeBtn.current?.focus();
    const prev = document.body.style.overflow;
    document.body.style.overflow = "hidden";
    return () => {
      document.body.style.overflow = prev;
      if (d.open && typeof d.close === "function") d.close();
    };
  }, []);

  return (
    <dialog
      ref={dialog}
      className={`modal${sheet ? " modal--sheet" : ""} ${className}`}
      aria-label={label}
      // The dialog closed itself (a close request with no cancel): let the owner know all the same.
      onClose={close}
      // The browser's own close request (Escape); handled here so the owner decides what closing means.
      onCancel={(e) => {
        e.preventDefault();
        close();
      }}
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.preventDefault();
        e.stopPropagation();
        close();
      }}
      // The dialog box fills the screen; only a click outside the panel lands on it.
      onMouseDown={(e) => {
        pressedBackdrop.current = e.target === e.currentTarget;
      }}
      onClick={(e) => {
        const backdrop = pressedBackdrop.current && e.target === e.currentTarget;
        pressedBackdrop.current = false;
        if (backdrop) close();
      }}
    >
      <div className="modal__panel">
        <button ref={closeBtn} type="button" className="icon-btn modal__close" aria-label="Close" onClick={close}>
          <Icon name="close" size={22} />
        </button>
        {children}
      </div>
    </dialog>
  );
}
