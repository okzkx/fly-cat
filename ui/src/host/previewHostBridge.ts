import type { HostBridge } from "@/host/types";

export class PreviewHostBridge implements HostBridge {
  readonly hostKind = "web" as const;
  readonly shortcutProfile = "desktop_full" as const;
  readonly canPickDirectory = false;
  readonly canControlWindow = false;
  readonly canToggleTheme = true;
  readonly canZoomUi = false;

  constructor() {
    document.documentElement.dataset.host = "browser";
  }

  async pickDirectory(): Promise<string | null> {
    return null;
  }

  async setWindowTitle(title: string): Promise<void> {
    document.title = title;
  }
}
