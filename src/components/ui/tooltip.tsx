import * as React from "react";
import { createPortal } from "react-dom";
import { cn } from "@/lib/utils";

interface TooltipProps {
  children: React.ReactElement;
  content: React.ReactNode;
  side?: "top" | "right" | "bottom" | "left";
  align?: "start" | "center" | "end";
  delay?: number;
  disabled?: boolean;
}

export function Tooltip({
  children,
  content,
  side = "top",
  align = "center",
  delay = 300,
  disabled = false,
}: TooltipProps) {
  const [isOpen, setIsOpen] = React.useState(false);
  const triggerRef = React.useRef<HTMLElement>(null);
  const tooltipRef = React.useRef<HTMLDivElement>(null);
  const timeoutRef = React.useRef<ReturnType<typeof setTimeout>>();
  const hideTimeoutRef = React.useRef<ReturnType<typeof setTimeout>>();

  const show = React.useCallback(() => {
    if (disabled) return;
    if (timeoutRef.current) clearTimeout(timeoutRef.current);
    timeoutRef.current = setTimeout(() => setIsOpen(true), delay);
  }, [delay, disabled]);

  const hide = React.useCallback(() => {
    if (timeoutRef.current) clearTimeout(timeoutRef.current);
    if (hideTimeoutRef.current) clearTimeout(hideTimeoutRef.current);
    hideTimeoutRef.current = setTimeout(() => setIsOpen(false), 100);
  }, []);

  const handleKeyDown = React.useCallback(
    (e: React.KeyboardEvent) => {
      if (e.key === "Escape") {
        hide();
        triggerRef.current?.focus();
      }
    },
    [hide],
  );

  React.useEffect(() => {
    return () => {
      if (timeoutRef.current) clearTimeout(timeoutRef.current);
      if (hideTimeoutRef.current) clearTimeout(hideTimeoutRef.current);
    };
  }, []);

  const child = React.Children.only(children);
  const childProps = child.props as React.HTMLAttributes<HTMLElement>;

  const triggerId = React.useId();
  const tooltipId = `${triggerId}-tooltip`;

  const getPosition = React.useCallback(() => {
    if (!triggerRef.current) return {};
    const rect = triggerRef.current.getBoundingClientRect();
    const scrollX = window.scrollX;
    const scrollY = window.scrollY;
    const tooltipWidth = 240;
    const tooltipHeight = 32;
    const gap = 8;

    let top = 0;
    let left = 0;

    switch (side) {
      case "top":
        top = rect.top + scrollY - tooltipHeight - gap;
        left =
          align === "start"
            ? rect.left + scrollX
            : align === "center"
              ? rect.left + scrollX + (rect.width - tooltipWidth) / 2
              : rect.right + scrollX - tooltipWidth;
        break;
      case "bottom":
        top = rect.bottom + scrollY + gap;
        left =
          align === "start"
            ? rect.left + scrollX
            : align === "center"
              ? rect.left + scrollX + (rect.width - tooltipWidth) / 2
              : rect.right + scrollX - tooltipWidth;
        break;
      case "left":
        top = rect.top + scrollY + (rect.height - tooltipHeight) / 2;
        left = rect.left + scrollX - tooltipWidth - gap;
        break;
      case "right":
        top = rect.top + scrollY + (rect.height - tooltipHeight) / 2;
        left = rect.right + scrollX + gap;
        break;
    }

    left = Math.max(8, Math.min(left, window.innerWidth + scrollX - tooltipWidth - 8));
    top = Math.max(8, top);

    return { top: `${top}px`, left: `${left}px` };
  }, [side, align]);

  return (
    <React.Fragment>
      {React.cloneElement(child, {
        ...childProps,
        ref: triggerRef,
        onMouseEnter: (e: React.MouseEvent<HTMLElement>) => {
          childProps.onMouseEnter?.(e);
          show();
        },
        onMouseLeave: (e: React.MouseEvent<HTMLElement>) => {
          childProps.onMouseLeave?.(e);
          hide();
        },
        onFocus: (e: React.FocusEvent<HTMLElement>) => {
          childProps.onFocus?.(e);
          show();
        },
        onBlur: (e: React.FocusEvent<HTMLElement>) => {
          childProps.onBlur?.(e);
          hide();
        },
        onKeyDown: (e: React.KeyboardEvent<HTMLElement>) => {
          childProps.onKeyDown?.(e);
          handleKeyDown(e);
        },
        "aria-describedby": isOpen ? tooltipId : undefined,
      })}

      {isOpen &&
        typeof document !== "undefined" &&
        createPortal(
          <div
            ref={tooltipRef}
            id={tooltipId}
            role="tooltip"
            className={cn(
              "fixed z-[80] max-w-60 rounded-md bg-tooltip-bg px-3 py-1.5 text-xs text-tooltip-text shadow-[var(--shadow-md)]",
              "animate-in fade-in-0 zoom-in-95 duration-150 pointer-events-none",
            )}
            style={getPosition() as React.CSSProperties}
          >
            {content}
          </div>,
          document.body,
        )}
    </React.Fragment>
  );
}