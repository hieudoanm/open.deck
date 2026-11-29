import type { ReactNode } from "react";
import { createPortal } from "react-dom";

/** Detail sheet opened by tapping a widget — daisyUI modal, same chrome as
 *  the disconnect/build dialogs in DeckPage. Portaled to <body> because the
 *  pager strip uses `transform`, which would trap `position: fixed` inside
 *  the multi-page-wide container and push the modal off-screen. */
export const DetailModal = ({
  title,
  onClose,
  children,
}: {
  title: string;
  onClose: () => void;
  children: ReactNode;
}) => {
  return createPortal(
    <div
      className="modal modal-open bg-black/60 backdrop-blur-sm"
      role="dialog"
      aria-modal="true"
      onClick={(e) => {
        // stopPropagation: modals render inside clickable Widgets — a
        // backdrop click must not re-trigger the widget's onClick.
        e.stopPropagation();
        onClose();
      }}
    >
      <div
        className="modal-box max-h-[80dvh] max-w-md overflow-y-auto"
        onClick={(e) => e.stopPropagation()}
      >
        <h3 className="text-base font-bold">{title}</h3>
        <div className="mt-3 flex flex-col gap-2">{children}</div>
        <div className="modal-action">
          <button className="btn btn-ghost btn-sm" onClick={onClose}>
            Close
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
};
