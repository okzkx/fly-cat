import {
  applyDocumentTheme,
  applyHostFonts,
  applyHostStyleVariables,
  type McpUiHostContext
} from "@modelcontextprotocol/ext-apps";
import type { HostBridge } from "@/host/types";

export class AgyHostBridge implements HostBridge {
  readonly hostKind = "agy" as const;
  readonly shortcutProfile = "embedded_safe" as const;
  readonly canPickDirectory = false;
  readonly canControlWindow = false;
  readonly canToggleTheme = false;
  readonly canZoomUi = false;

  private lastHostTheme: "light" | "dark" | null = null;
  private themeListeners = new Set<(mode: "light" | "dark") => void>();

  constructor() {
    document.documentElement.dataset.host = "mcp";
  }

  applyHostContext(ctx: McpUiHostContext | null | undefined): void {
    if (!ctx) return;
    if (ctx.theme === "light" || ctx.theme === "dark") {
      this.lastHostTheme = ctx.theme;
      applyDocumentTheme(ctx.theme);
      document.documentElement.style.colorScheme = ctx.theme;
      for (const cb of this.themeListeners) {
        cb(ctx.theme);
      }
    }
    if (ctx.styles?.variables) {
      applyHostStyleVariables(ctx.styles.variables);
    }
    if (ctx.styles?.css?.fonts) {
      applyHostFonts(ctx.styles.css.fonts);
    }
  }

  async pickDirectory(): Promise<string | null> {
    return null;
  }

  async setWindowTitle(title: string): Promise<void> {
    document.title = title;
  }

  getHostThemeMode(): "light" | "dark" | null {
    return this.lastHostTheme;
  }

  subscribeHostThemeMode(cb: (mode: "light" | "dark") => void): () => void {
    this.themeListeners.add(cb);
    if (this.lastHostTheme) {
      cb(this.lastHostTheme);
    }
    return () => this.themeListeners.delete(cb);
  }
}
