import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import type { HostBridge } from "@/host/types";

export class TauriHostBridge implements HostBridge {
  readonly hostKind = "tauri" as const;
  readonly shortcutProfile = "desktop_full" as const;
  readonly canPickDirectory = true;
  readonly canControlWindow = true;
  readonly canToggleTheme = true;
  readonly canZoomUi = true;

  constructor() {
    document.documentElement.dataset.host = "tauri";
  }

  async pickDirectory(title?: string, defaultPath?: string): Promise<string | null> {
    const selected = await openDialog({
      directory: true,
      multiple: false,
      title: title ?? "选择飞书文档本地同步目录",
      defaultPath: defaultPath || undefined
    });
    return typeof selected === "string" ? selected : null;
  }

  async setWindowTitle(title: string): Promise<void> {
    try {
      await getCurrentWindow().setTitle(title);
    } catch {
      document.title = title;
    }
  }

  setUiZoom(zoom: number): Promise<number> {
    return invoke<number>("set_ui_zoom", { zoom });
  }

  async minimizeWindow(): Promise<void> {
    await getCurrentWindow().minimize();
  }

  async toggleMaximizeWindow(): Promise<boolean> {
    const win = getCurrentWindow();
    await win.toggleMaximize();
    return win.isMaximized();
  }

  async closeWindow(): Promise<void> {
    try {
      await getCurrentWindow().close();
    } catch {
      await invoke("force_close_window");
    }
  }

  async forceCloseWindow(): Promise<void> {
    try {
      await getCurrentWindow().destroy();
    } catch {
      await invoke("force_close_window");
    }
  }

  isWindowMaximized(): Promise<boolean> {
    return getCurrentWindow().isMaximized();
  }

  subscribeWindowMaximized(cb: (maximized: boolean) => void): () => void {
    let disposed = false;
    let unlisten: (() => void) | null = null;
    const win = getCurrentWindow();

    void win.isMaximized().then((m) => {
      if (!disposed) cb(m);
    });

    void win
      .onResized(() => {
        if (disposed) return;
        void win.isMaximized().then((m) => {
          if (!disposed) cb(m);
        });
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  subscribeWindowCloseGuard(shouldBlock: () => boolean, onBlocked: () => void): () => void {
    let disposed = false;
    let unlisten: (() => void) | null = null;

    void getCurrentWindow()
      .onCloseRequested((ev) => {
        if (disposed) return;
        if (shouldBlock()) {
          ev.preventDefault();
          onBlocked();
        }
      })
      .then((fn) => {
        if (disposed) {
          fn();
        } else {
          unlisten = fn;
        }
      });

    return () => {
      disposed = true;
      unlisten?.();
    };
  }

  convertLocalFileSrc(filePath: string): string {
    return convertFileSrc(filePath);
  }
}
