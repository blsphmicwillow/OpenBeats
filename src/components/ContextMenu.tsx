import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { MenuItem } from '../model/types';
import { useApp } from '../store';

/** Keeps a menu of size w×h inside the window, preferring (x, y). */
function clampToWindow(x: number, y: number, w: number, h: number) {
  return {
    x: Math.max(8, Math.min(x, window.innerWidth - w - 8)),
    y: Math.max(8, Math.min(y, window.innerHeight - h - 8)),
  };
}

interface PanelProps {
  items: MenuItem[];
  x: number;
  y: number;
  /** For submenus: the left edge of the parent row, to flip to when there is no room on the right. */
  flipX?: number;
  close: () => void;
  /** Closes this submenu and returns focus to its parent row. */
  back?: () => void;
  autoFocus?: boolean;
  /** The parent opened to the left, so keep going left while there is room. */
  preferLeft?: boolean;
}

/**
 * One menu panel. Rows with a `submenu` open a flyout on hover, click,
 * Enter or →; ← or Escape inside a flyout returns to its parent row.
 */
function MenuPanel({ items, x, y, flipX, close, back, autoFocus, preferLeft }: PanelProps) {
  const ref = useRef<HTMLDivElement>(null);
  const [pos, setPos] = useState({ x, y });
  const [leftward, setLeftward] = useState(false);
  const [open, setOpen] = useState<{ index: number; x: number; y: number; flipX: number; focus: boolean } | null>(null);
  const rows = useRef<(HTMLButtonElement | null)[]>([]);

  useLayoutEffect(() => {
    const el = ref.current;
    const w = el?.offsetWidth ?? 200;
    const h = el?.offsetHeight ?? 220;
    const fitsRight = flipX === undefined || x + w + 8 <= window.innerWidth;
    const goLeft = flipX !== undefined && (!fitsRight || (preferLeft && flipX - w >= 8));
    setLeftward(Boolean(goLeft));
    setPos(clampToWindow(goLeft ? flipX - w : x, y, w, h));
    if (autoFocus) el?.querySelector<HTMLButtonElement>('button:not(:disabled)')?.focus();
  }, [x, y, flipX, autoFocus, items, preferLeft]);

  const openSub = (index: number, focus: boolean) => {
    const row = rows.current[index];
    if (!row) return;
    const r = row.getBoundingClientRect();
    setOpen({ index, x: r.right - 2, y: r.top - 4, flipX: r.left + 2, focus });
  };

  const onKeyDown = (e: React.KeyboardEvent) => {
    const buttons = Array.from(ref.current?.querySelectorAll<HTMLButtonElement>(':scope > button:not(:disabled)') ?? []);
    const at = buttons.indexOf(document.activeElement as HTMLButtonElement);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      e.preventDefault();
      e.stopPropagation();
      const next = buttons[(at + (e.key === 'ArrowDown' ? 1 : -1) + buttons.length) % buttons.length];
      next?.focus();
    } else if (e.key === 'ArrowLeft' && back) {
      e.preventDefault();
      e.stopPropagation();
      back();
    } else if (e.key === 'Escape' && back) {
      e.preventDefault();
      e.stopPropagation();
      back();
    }
  };

  return (
    <>
      <div className="ctxmenu" ref={ref} style={{ left: pos.x, top: pos.y }} role="menu" onKeyDown={onKeyDown}>
        {items.map((item, i) =>
          item.separator ? (
            <div key={`sep-${i}`} className="ctx-sep" />
          ) : item.label && !item.onClick && !item.submenu && item.disabled && !item.checked ? (
            <div key={`label-${i}`} className="ctx-label">
              {item.label}
            </div>
          ) : item.submenu ? (
            <button
              key={`${item.label}-${i}`}
              ref={(el) => {
                rows.current[i] = el;
              }}
              className={`ctx-item has-sub ${open?.index === i ? 'open' : ''}`}
              disabled={item.disabled || !item.submenu.length}
              role="menuitem"
              aria-haspopup="menu"
              aria-expanded={open?.index === i}
              onMouseEnter={() => openSub(i, false)}
              onClick={() => openSub(i, true)}
              onKeyDown={(e) => {
                if (e.key === 'ArrowRight' || e.key === 'Enter' || e.key === ' ') {
                  e.preventDefault();
                  e.stopPropagation();
                  openSub(i, true);
                }
              }}
            >
              <span className="ctx-check">{item.checked ? '✓' : ''}</span>
              <span>{item.label}</span>
              <span className="ctx-key ctx-arrow" aria-hidden="true">
                ▸
              </span>
            </button>
          ) : (
            <button
              key={`${item.label}-${i}`}
              ref={(el) => {
                rows.current[i] = el;
              }}
              className={`ctx-item ${item.danger ? 'danger' : ''}`}
              disabled={item.disabled}
              onMouseEnter={() => setOpen(null)}
              onClick={() => {
                item.onClick?.();
                close();
              }}
              role="menuitem"
            >
              <span className="ctx-check">{item.checked ? '✓' : ''}</span>
              <span>{item.label}</span>
              {item.shortcut && <span className="ctx-key">{item.shortcut}</span>}
            </button>
          ),
        )}
      </div>
      {open && items[open.index]?.submenu && (
        <MenuPanel
          key={open.index}
          items={items[open.index].submenu!}
          x={open.x}
          y={open.y}
          flipX={open.flipX}
          preferLeft={leftward}
          close={close}
          autoFocus={open.focus}
          back={() => {
            const index = open.index;
            setOpen(null);
            rows.current[index]?.focus();
          }}
        />
      )}
    </>
  );
}

export function ContextMenu() {
  const menu = useApp((s) => s.ui.contextMenu);
  const closeMenu = useApp((s) => s.closeMenu);

  useEffect(() => {
    if (!menu) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') closeMenu();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [menu, closeMenu]);

  if (!menu) return null;

  return (
    <>
      <div
        className="ctx-backdrop"
        onPointerDown={closeMenu}
        onContextMenu={(e) => {
          e.preventDefault();
          closeMenu();
        }}
      />
      <MenuPanel items={menu.items} x={menu.x} y={menu.y} close={closeMenu} />
    </>
  );
}
