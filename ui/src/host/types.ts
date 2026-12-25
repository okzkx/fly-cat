export type HostKind = "tauri" | "agy" | "web";
export type ShortcutProfile = "desktop_full" | "embedded_safe";

export interface HostBridge {
  readonly hostKind: HostKind;
  readonly shortcutProfile: ShortcutProfile;
  readonly canPickDirectory: boolean;
  readonly canControlWindow: boolean;
  readonly canToggleTheme: boolean;
  readonly canZoomUi: boolean;

  pickDirectory(title?: string, defaultPath?: string): Promise<string | null>;
  setWindowTitle(title: string): Promise<void>;
  setUiZoom?(zoom: number): Promise<number>;
  minimizeWindow?(): Promise<void>;
  toggleMaximizeWindow?(): Promise<boolean>;
  closeWindow?(): Promise<void>;
  forceCloseWindow?(): Promise<void>;
  isWindowMaximized?(): Promise<boolean>;
  subscribeWindowMaximized?(cb: (maximized: boolean) => void): () => void;
  subscribeWindowCloseGuard?(
    shouldBlock: () => boolean,
    onBlocked: () => void
  ): () => void;
  convertLocalFileSrc?(filePath: string): string;
  getHostThemeMode?(): "light" | "dark" | null;
  subscribeHostThemeMode?(cb: (mode: "light" | "dark") => void): () => void;
}
