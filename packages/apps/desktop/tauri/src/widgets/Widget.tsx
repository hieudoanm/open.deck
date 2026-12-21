import type { ReactNode } from "react";
import { cx, labelCls, widgetCls } from "../lib/ui";

export const Widget = ({
  label,
  children,
  className = "",
  onClick,
}: {
  label?: ReactNode;
  children: ReactNode;
  className?: string;
  onClick?: () => void;
}) => {
  return (
    <div
      className={cx(widgetCls, onClick && "cursor-pointer", className)}
      onClick={onClick}
      role={onClick ? "button" : undefined}
    >
      {label && <div className={labelCls}>{label}</div>}
      {children}
    </div>
  );
};
