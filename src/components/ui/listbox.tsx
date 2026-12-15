import * as React from "react";
import { cn } from "@/lib/utils";
import { ChevronDown, Check } from "lucide-react";
import { createPortal } from "react-dom";

interface ListboxOption {
  value: string;
  label: string;
  disabled?: boolean;
}

interface ListboxProps {
  value: string;
  options: ListboxOption[];
  onChange: (value: string) => void;
  placeholder?: string;
  disabled?: boolean;
  ariaLabel?: string;
  loading?: boolean;
  error?: string;
  emptyMessage?: string;
  retryAction?: () => void;
  className?: string;
}

export function Listbox({
  value,
  options,
  onChange,
  placeholder = "Выбрать...",
  disabled = false,
  ariaLabel,
  loading = false,
  error,
  emptyMessage = "Нет вариантов",
  retryAction,
  className,
}: ListboxProps) {
  const [isOpen, setIsOpen] = React.useState(false);
  const [highlightedIndex, setHighlightedIndex] = React.useState(-1);
  const triggerRef = React.useRef<HTMLButtonElement>(null);
  const listboxRef = React.useRef<HTMLDivElement>(null);
  const optionsRef = React.useRef<(HTMLButtonElement | null)[]>([]);

  const triggerId = React.useId();
  const listboxId = `${triggerId}-listbox`;

  const enabledIndices = React.useMemo(
    () => options.map((o, i) => (!o.disabled ? i : -1)).filter((i) => i !== -1),
    [options],
  );

  const focusOption = React.useCallback((index: number) => {
    setHighlightedIndex(index);
    // Roving tabindex: real DOM focus follows the highlight.
    optionsRef.current[index]?.focus();
  }, []);

  const openListbox = React.useCallback(
    (initialIndex?: number) => {
      setIsOpen(true);
      const sel = options.findIndex((o) => o.value === value && !o.disabled);
      const target = initialIndex ?? (sel >= 0 ? sel : (enabledIndices[0] ?? -1));
      if (target >= 0) {
        setHighlightedIndex(target);
        requestAnimationFrame(() => optionsRef.current[target]?.focus());
      }
    },
    [enabledIndices, options, value],
  );

  const closeListbox = React.useCallback(() => {
    setIsOpen(false);
    triggerRef.current?.focus();
  }, []);

  const handleKeyDown = React.useCallback(
    (e: React.KeyboardEvent) => {
      if (disabled) return;

      if (!isOpen) {
        if (e.key === "ArrowDown" || e.key === "Enter" || e.key === " ") {
          e.preventDefault();
          openListbox();
        } else if (e.key === "ArrowUp") {
          e.preventDefault();
          openListbox(enabledIndices[enabledIndices.length - 1] ?? -1);
        } else if (e.key === "Home") {
          e.preventDefault();
          openListbox(enabledIndices[0] ?? -1);
        } else if (e.key === "End") {
          e.preventDefault();
          openListbox(enabledIndices[enabledIndices.length - 1] ?? -1);
        }
        return;
      }

      // Listbox open: keys land on the focused option (roving tabindex) or the container fallback.
      if (e.key === "ArrowDown") {
        e.preventDefault();
        const pos = enabledIndices.indexOf(highlightedIndex);
        const next = enabledIndices[Math.min(pos + 1, enabledIndices.length - 1)];
        if (next !== undefined) focusOption(next);
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        const pos = enabledIndices.indexOf(highlightedIndex);
        const prev = enabledIndices[Math.max(pos - 1, 0)];
        if (prev !== undefined) focusOption(prev);
      } else if (e.key === "Home") {
        e.preventDefault();
        if (enabledIndices[0] !== undefined) focusOption(enabledIndices[0]);
      } else if (e.key === "End") {
        e.preventDefault();
        const last = enabledIndices[enabledIndices.length - 1];
        if (last !== undefined) focusOption(last);
      } else if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        if (highlightedIndex >= 0 && options[highlightedIndex] && !options[highlightedIndex].disabled) {
          onChange(options[highlightedIndex].value);
          closeListbox();
        }
      } else if (e.key === "Escape") {
        e.preventDefault();
        closeListbox();
      } else if (e.key === "Tab") {
        setIsOpen(false);
      } else if (e.key.length === 1) {
        const searchChar = e.key.toLowerCase();
        const startIdx = enabledIndices.indexOf(highlightedIndex) + 1;
        for (let i = 0; i < enabledIndices.length; i++) {
          const idx = (startIdx + i) % enabledIndices.length;
          const opt = options[enabledIndices[idx]];
          if (opt.label.toLowerCase().startsWith(searchChar)) {
            focusOption(enabledIndices[idx]);
            break;
          }
        }
      }
    },
    [isOpen, highlightedIndex, enabledIndices, options, onChange, disabled, openListbox, closeListbox, focusOption],
  );

  React.useEffect(() => {
    const handleClickOutside = (e: MouseEvent) => {
      if (triggerRef.current?.contains(e.target as Node)) return;
      if (listboxRef.current?.contains(e.target as Node)) return;
      setIsOpen(false);
    };

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, []);

  React.useEffect(() => {
    if (isOpen && highlightedIndex >= 0 && optionsRef.current[highlightedIndex]) {
      optionsRef.current[highlightedIndex]?.scrollIntoView({ block: "nearest" });
    }
  }, [highlightedIndex, isOpen]);

  const selectedOption = options.find((o) => o.value === value);
  const displayValue = selectedOption?.label ?? placeholder;
  const hasFocusables = !loading && !error && enabledIndices.length > 0;

  const portalContent = isOpen ? (
    createPortal(
      <div
        ref={listboxRef}
        id={listboxId}
        role="listbox"
        aria-label={ariaLabel}
        aria-multiselectable={false}
        tabIndex={hasFocusables ? -1 : 0}
        onKeyDown={handleKeyDown}
        className={cn(
          "fixed z-[60] min-w-48 max-h-60 overflow-auto rounded-md border border-edge bg-card shadow-[var(--shadow-lg)]",
          "animate-in fade-in-0 zoom-in-95 duration-150",
        )}
        style={{
          position: "fixed",
          top: triggerRef.current?.getBoundingClientRect().bottom,
          left: triggerRef.current?.getBoundingClientRect().left,
          width: triggerRef.current?.getBoundingClientRect().width,
        } as React.CSSProperties}
      >
        {loading ? (
          <div className="flex items-center justify-center p-card text-sm text-muted" role="status" aria-live="polite">
            <svg className="animate-spin h-4 w-4 mr-2" viewBox="0 0 24 24"><circle className="opacity-25" cx="12" cy="12" r="10" stroke="currentColor" strokeWidth="4" fill="none"/><path className="opacity-75" fill="currentColor" d="M4 12a8 8 0 018-8V0C5.373 0 0 5.373 0 12h4zm2 5.291A7.962 7.962 0 014 12H0c0 3.042 1.135 5.824 3 7.938l3-2.647z"/></svg>
            Загрузка хостов...
          </div>
        ) : error ? (
          <div className="p-card">
            <p className="text-sm text-error mb-2" role="alert">{error}</p>
            {retryAction && (
              <button
                type="button"
                onClick={retryAction}
                className="text-sm text-accent hover:underline focus:outline-none focus-visible:ring-2 focus-visible:ring-accent"
              >
                Попробовать снова
              </button>
            )}
          </div>
        ) : options.length === 0 ? (
          <div className="p-card text-sm text-muted" role="status">{emptyMessage}</div>
        ) : (
          options.map((option, index) => (
            <button
              key={option.value}
              ref={(el) => {
                optionsRef.current[index] = el;
              }}
              id={`${listboxId}-option-${index}`}
              role="option"
              aria-selected={option.value === value}
              aria-disabled={option.disabled || undefined}
              disabled={option.disabled}
              tabIndex={index === highlightedIndex && !option.disabled ? 0 : -1}
              onKeyDown={handleKeyDown}
              onMouseEnter={() => {
                if (!option.disabled) setHighlightedIndex(index);
              }}
              onClick={() => {
                if (!option.disabled) {
                  onChange(option.value);
                  closeListbox();
                }
              }}
              className={cn(
                "w-full flex items-center gap-2 px-3 py-2 text-sm text-left",
                "focus:outline-none focus:bg-sunken",
                "data-[highlighted]:bg-sunken",
                option.disabled && "opacity-50 cursor-not-allowed",
                option.value === value && "font-medium text-ink",
              )}
              data-highlighted={index === highlightedIndex}
            >
              <span className="flex-1 truncate">{option.label}</span>
              {option.value === value && <Check className="h-4 w-4 text-accent shrink-0" aria-hidden="true" />}
            </button>
          ))
        )}
      </div>,
      document.body,
    )
  ) : null;

  return (
    <div className={cn("relative w-full", className)}>
      <button
        ref={triggerRef}
        type="button"
        role="combobox"
        aria-expanded={isOpen}
        aria-controls={listboxId}
        aria-haspopup="listbox"
        aria-label={ariaLabel}
        aria-disabled={disabled || undefined}
        disabled={disabled}
        onClick={() => {
          if (disabled) return;
          if (isOpen) {
            closeListbox();
          } else {
            openListbox();
          }
        }}
        onKeyDown={handleKeyDown}
        className={cn(
          "w-full flex items-center justify-between gap-2 rounded-md border bg-card px-3 py-2 text-sm",
          "focus:outline-none focus:ring-2 focus:ring-accent focus:ring-offset-2 focus:ring-offset-page",
          "disabled:pointer-events-none disabled:opacity-50",
          "transition-colors duration-fast",
          error ? "border-error focus:ring-error" : "border-edge hover:border-strong",
        )}
      >
        <span className={cn("truncate flex-1", value ? "text-ink" : "text-muted")}>
          {displayValue}
        </span>
        <ChevronDown
          className={cn(
            "h-4 w-4 text-muted shrink-0 transition-transform duration-fast",
            isOpen && "rotate-180",
          )}
          aria-hidden="true"
        />
      </button>
      {portalContent}
    </div>
  );
}
