import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState
} from "react";
import { copyTextToClipboard } from "@/utils/clipboard";

export type ContextMenuEntry =
  | {
      type: "header";
      title: string;
      subtitle?: string;
    }
  | {
      type: "separator";
    }
  | {
      type: "item";
      id: string;
      label: string;
      icon?: React.ReactNode;
      shortcut?: string;
      danger?: boolean;
      disabled?: boolean;
      onSelect: () => void | Promise<void>;
    };

interface ContextMenuState {
  x: number;
  y: number;
  entries: ContextMenuEntry[];
}

interface ContextMenuApi {
  openContextMenu: (e: React.MouseEvent, entries: ContextMenuEntry[]) => void;
  closeContextMenu: () => void;
}

const ContextMenuContext = createContext<ContextMenuApi | null>(null);

export function useContextMenu(): ContextMenuApi {
  const ctx = useContext(ContextMenuContext);
  if (!ctx) {
    throw new Error("useContextMenu must be used inside ContextMenuProvider");
  }
  return ctx;
}

/** 放行原生文本输入控件（保留剪切/复制/粘贴与输入法菜单）。 */
export function isNativeEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false;
  if (target.isContentEditable) return true;
  if (target.tagName === "TEXTAREA") return true;
  if (target.tagName === "INPUT") {
    const input = target as HTMLInputElement;
    const editableTypes = new Set([
      "text",
      "password",
      "search",
      "email",
      "url",
      "tel",
      "number"
    ]);
    return editableTypes.has((input.type || "text").toLowerCase());
  }
  return Boolean(target.closest("[contenteditable='true']"));
}

/** 折叠重复分隔线以及首尾或紧邻标题头的悬空分隔线。 */
export function normalizeMenuEntries(raw: ContextMenuEntry[]): ContextMenuEntry[] {
  const out: ContextMenuEntry[] = [];
  for (const entry of raw) {
    if (entry.type === "separator") {
      const prev = out[out.length - 1];
      if (!prev || prev.type === "separator" || prev.type === "header") {
        continue;
      }
      out.push(entry);
    } else {
      out.push(entry);
    }
  }
  while (out.length > 0 && out[out.length - 1].type === "separator") {
    out.pop();
  }
  return out;
}

interface ProviderProps {
  children: React.ReactNode;
  buildFallbackItems?: (selectedText: string) => ContextMenuEntry[];
}

export const ContextMenuProvider: React.FC<ProviderProps> = ({
  children,
  buildFallbackItems
}) => {
  const [menu, setMenu] = useState<ContextMenuState | null>(null);
  const [pos, setPos] = useState<{ left: number; top: number; ready: boolean }>({
    left: 0,
    top: 0,
    ready: false
  });
  const [focusedIdx, setFocusedIdx] = useState<number>(-1);
  const menuRef = useRef<HTMLDivElement | null>(null);

  const closeContextMenu = useCallback(() => {
    setMenu(null);
    setFocusedIdx(-1);
  }, []);

  const openContextMenu = useCallback((e: React.MouseEvent, rawEntries: ContextMenuEntry[]) => {
    e.preventDefault();
    e.stopPropagation();
    const entries = normalizeMenuEntries(rawEntries);
    if (entries.length === 0) {
      setMenu(null);
      return;
    }
    setPos({ left: e.clientX, top: e.clientY, ready: false });
    setFocusedIdx(-1);
    setMenu({ x: e.clientX, y: e.clientY, entries });
  }, []);

  // document 兜底拦截，杜绝缝隙漏出 WebView 默认浏览器右键菜单
  useEffect(() => {
    const onDocContextMenu = (ev: MouseEvent) => {
      if (ev.defaultPrevented || isNativeEditableTarget(ev.target)) {
        return;
      }
      ev.preventDefault();
    };
    document.addEventListener("contextmenu", onDocContextMenu);
    return () => document.removeEventListener("contextmenu", onDocContextMenu);
  }, []);

  // 智能测量并翻转视口边界（80%–150% 原生缩放坐标系完全精确）
  useLayoutEffect(() => {
    if (!menu || !menuRef.current) return;
    const rect = menuRef.current.getBoundingClientRect();
    const pad = 8;
    let left = menu.x;
    let top = menu.y;
    if (left + rect.width > window.innerWidth - pad) {
      left = Math.max(pad, menu.x - rect.width);
    }
    if (top + rect.height > window.innerHeight - pad) {
      top = Math.max(pad, menu.y - rect.height);
    }
    left = Math.min(Math.max(pad, left), Math.max(pad, window.innerWidth - rect.width - pad));
    top = Math.min(Math.max(pad, top), Math.max(pad, window.innerHeight - rect.height - pad));
    setPos({ left, top, ready: true });
  }, [menu]);

  const actionableIndices = useMemo(() => {
    if (!menu) return [];
    const list: number[] = [];
    menu.entries.forEach((entry, i) => {
      if (entry.type === "item" && !entry.disabled) list.push(i);
    });
    return list;
  }, [menu]);

  useEffect(() => {
    if (!menu) return;
    const onMouseDown = (ev: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(ev.target as Node)) {
        closeContextMenu();
      }
    };
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === "Escape") {
        ev.preventDefault();
        closeContextMenu();
        return;
      }
      if (actionableIndices.length === 0) return;
      if (ev.key === "ArrowDown") {
        ev.preventDefault();
        const curPos = actionableIndices.indexOf(focusedIdx);
        const nextPos = curPos < 0 ? 0 : (curPos + 1) % actionableIndices.length;
        setFocusedIdx(actionableIndices[nextPos]);
      } else if (ev.key === "ArrowUp") {
        ev.preventDefault();
        const curPos = actionableIndices.indexOf(focusedIdx);
        const nextPos =
          curPos < 0
            ? actionableIndices.length - 1
            : (curPos - 1 + actionableIndices.length) % actionableIndices.length;
        setFocusedIdx(actionableIndices[nextPos]);
      } else if (ev.key === "Home") {
        ev.preventDefault();
        setFocusedIdx(actionableIndices[0]);
      } else if (ev.key === "End") {
        ev.preventDefault();
        setFocusedIdx(actionableIndices[actionableIndices.length - 1]);
      } else if ((ev.key === "Enter" || ev.key === " ") && focusedIdx >= 0) {
        ev.preventDefault();
        const item = menu.entries[focusedIdx];
        if (item?.type === "item" && !item.disabled) {
          closeContextMenu();
          void item.onSelect();
        }
      }
    };
    const onBlurOrResize = () => closeContextMenu();
    const onScroll = (ev: Event) => {
      if (menuRef.current && menuRef.current.contains(ev.target as Node)) return;
      closeContextMenu();
    };

    window.addEventListener("mousedown", onMouseDown, true);
    window.addEventListener("keydown", onKeyDown, true);
    window.addEventListener("resize", onBlurOrResize);
    window.addEventListener("blur", onBlurOrResize);
    window.addEventListener("scroll", onScroll, true);
    return () => {
      window.removeEventListener("mousedown", onMouseDown, true);
      window.removeEventListener("keydown", onKeyDown, true);
      window.removeEventListener("resize", onBlurOrResize);
      window.removeEventListener("blur", onBlurOrResize);
      window.removeEventListener("scroll", onScroll, true);
    };
  }, [menu, actionableIndices, focusedIdx, closeContextMenu]);

  const handleSurfaceContextMenu = useCallback(
    (e: React.MouseEvent) => {
      if (isNativeEditableTarget(e.target)) {
        closeContextMenu();
        return;
      }
      const targetEl = e.target as HTMLElement | null;
      if (targetEl?.closest(".fds-win-controls, .fds-backdrop")) {
        e.preventDefault();
        closeContextMenu();
        return;
      }

      const selectedText = window.getSelection()?.toString().trim() ?? "";
      const fallbackEntries: ContextMenuEntry[] = [];
      if (selectedText) {
        fallbackEntries.push({
          type: "item",
          id: "copy-selection",
          label: "复制选中内容",
          shortcut: "Ctrl+C",
          onSelect: () => {
            void copyTextToClipboard(selectedText);
          }
        });
        fallbackEntries.push({ type: "separator" });
      }
      if (buildFallbackItems) {
        fallbackEntries.push(...buildFallbackItems(selectedText));
      }
      openContextMenu(e, fallbackEntries);
    },
    [buildFallbackItems, closeContextMenu, openContextMenu]
  );

  const api = useMemo(
    () => ({ openContextMenu, closeContextMenu }),
    [openContextMenu, closeContextMenu]
  );

  return (
    <ContextMenuContext.Provider value={api}>
      <div className="fds-ctx-surface" onContextMenu={handleSurfaceContextMenu}>
        {children}
      </div>

      {menu && (
        <div
          ref={menuRef}
          role="menu"
          className={`fds-ctx-menu${pos.ready ? " is-ready" : ""}`}
          style={{ left: `${pos.left}px`, top: `${pos.top}px` }}
          onContextMenu={(e) => e.preventDefault()}
        >
          {menu.entries.map((entry, idx) => {
            if (entry.type === "header") {
              return (
                <div className="fds-ctx-header" key={`hdr-${idx}`}>
                  <div className="fds-ctx-header-title">{entry.title}</div>
                  {entry.subtitle && <div className="fds-ctx-header-sub mono">{entry.subtitle}</div>}
                </div>
              );
            }
            if (entry.type === "separator") {
              return <div className="fds-ctx-sep" role="separator" key={`sep-${idx}`} />;
            }
            return (
              <button
                key={entry.id}
                type="button"
                role="menuitem"
                disabled={entry.disabled}
                className={`fds-ctx-item${entry.danger ? " is-danger" : ""}${
                  focusedIdx === idx ? " is-focused" : ""
                }`}
                onMouseEnter={() => setFocusedIdx(idx)}
                onClick={() => {
                  if (entry.disabled) return;
                  closeContextMenu();
                  void entry.onSelect();
                }}
              >
                <span className="fds-ctx-item-left">
                  {entry.icon}
                  <span>{entry.label}</span>
                </span>
                {entry.shortcut && <span className="fds-ctx-shortcut">{entry.shortcut}</span>}
              </button>
            );
          })}
        </div>
      )}
    </ContextMenuContext.Provider>
  );
};
