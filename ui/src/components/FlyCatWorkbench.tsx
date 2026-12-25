import React, { useEffect, useState } from "react";
import type { HostBridge } from "@/host/types";
import type { Transport } from "@/transport/types";
import {
  DEFAULT_PREFERENCES,
  type AppBootstrap,
  type AppPreferences,
  type LaunchOptions,
  type OAuthFlowStatus,
  type SettingsTabId
} from "@/types/models";
import { ContextMenuProvider } from "@/components/ContextMenu";
import { SettingsModal } from "@/components/SettingsModal";
import { StatusBar } from "@/components/StatusBar";
import { TopBar } from "@/components/TopBar";

export interface WorkbenchProps {
  transport: Transport;
  hostBridge: HostBridge;
  initialLaunchOptions?: LaunchOptions;
}

/** 2.4.3 壳层集成基线（将在 2.5 替换为完整知识库同步与任务队列工作台）。 */
export const FlyCatWorkbench: React.FC<WorkbenchProps> = ({
  transport,
  hostBridge,
  initialLaunchOptions
}) => {
  const [prefs, setPrefs] = useState<AppPreferences>(DEFAULT_PREFERENCES);
  const [prefsLoaded, setPrefsLoaded] = useState(false);
  const [bootstrap, setBootstrap] = useState<AppBootstrap | null>(null);
  const [settingsOpen, setSettingsOpen] = useState(Boolean(initialLaunchOptions?.openSettings));
  const [settingsTab, setSettingsTab] = useState<SettingsTabId>(
    initialLaunchOptions?.openSettings ?? "appearance"
  );
  const [windowMaximized, setWindowMaximized] = useState(false);
  const [oauthStatus, setOAuthStatus] = useState<OAuthFlowStatus>({ state: "idle" });

  useEffect(() => {
    let active = true;
    void Promise.all([
      transport.getPreferences().catch(() => DEFAULT_PREFERENCES),
      transport.getAppBootstrap().catch(() => null),
      transport.getLaunchOptions().catch((): LaunchOptions => ({}))
    ]).then(([loadedPrefs, boot, launch]) => {
      if (!active) return;
      const hostTheme = hostBridge.getHostThemeMode?.() ?? null;
      const mergedTheme =
        !hostBridge.canToggleTheme && hostTheme ? hostTheme : loadedPrefs.theme;
      setPrefs({ ...DEFAULT_PREFERENCES, ...loadedPrefs, theme: mergedTheme });
      setPrefsLoaded(true);
      setBootstrap(boot);
      if (launch.openSettings) {
        setSettingsTab(launch.openSettings);
        setSettingsOpen(true);
      }
    });
    return () => {
      active = false;
    };
  }, [transport, hostBridge]);

  useEffect(() => {
    const colorScheme = prefs.theme === "dark" ? "dark" : "light";
    document.documentElement.style.colorScheme = colorScheme;
  }, [prefs.theme]);

  useEffect(() => {
    if (!prefsLoaded || !hostBridge.canZoomUi) return;
    void hostBridge.setUiZoom?.(prefs.uiZoom);
  }, [prefsLoaded, prefs.uiZoom, hostBridge]);

  useEffect(() => {
    const unsubMax = hostBridge.subscribeWindowMaximized?.(setWindowMaximized);
    const unsubTheme = hostBridge.subscribeHostThemeMode?.((mode) => {
      setPrefs((prev) => ({ ...prev, theme: mode }));
    });
    const unsubOAuth = transport.subscribeOAuthEvents(setOAuthStatus);
    return () => {
      unsubMax?.();
      unsubTheme?.();
      unsubOAuth();
    };
  }, [hostBridge, transport]);

  const updatePreferences = (patch: Partial<AppPreferences>) => {
    setPrefs((prev) => {
      const next = { ...prev, ...patch };
      void transport.savePreferences(next);
      return next;
    });
  };

  return (
    <div className="fds-root" data-theme={prefs.theme}>
      <ContextMenuProvider>
        <TopBar
          hostBridge={hostBridge}
          activeTopic={prefs.activeTopic}
          sidebarCollapsed={prefs.sidebarCollapsed}
          activeTasksCount={0}
          user={bootstrap?.user ?? null}
          connected={Boolean(bootstrap?.connectionValidation?.usable)}
          windowMaximized={windowMaximized}
          refreshing={false}
          onToggleSidebar={() => updatePreferences({ sidebarCollapsed: !prefs.sidebarCollapsed })}
          onSelectTopic={(topic) => updatePreferences({ activeTopic: topic })}
          onOpenSearch={() => {}}
          onRefreshAll={() => void transport.getAppBootstrap().then(setBootstrap)}
          onOpenSettings={(tab = "appearance") => {
            setSettingsTab(tab);
            setSettingsOpen(true);
          }}
        />
        <main className="fds-body">
          <div className="fds-empty">
            <div>飞猫助手双宿壳层已就绪，业务工作台将在 2.5 装配。</div>
          </div>
        </main>
        <StatusBar
          hostBridge={hostBridge}
          syncRoot={bootstrap?.resolvedSyncRoot ?? null}
          syncedCount={0}
          updatedCount={0}
          theme={prefs.theme}
          uiZoom={prefs.uiZoom}
          onOpenSettings={(tab) => {
            setSettingsTab(tab);
            setSettingsOpen(true);
          }}
          onOpenShortcuts={() => {}}
          onOpenInExplorer={(p) => void transport.openInExplorer(p)}
          onOpenInTerminal={(p) => void transport.openInTerminal(p)}
          onNotify={() => {}}
        />
        <SettingsModal
          open={settingsOpen}
          initialTab={settingsTab}
          hostBridge={hostBridge}
          bootstrap={bootstrap}
          preferences={prefs}
          oauthStatus={oauthStatus}
          onClose={() => setSettingsOpen(false)}
          onUpdatePreferences={updatePreferences}
          onSaveAppSettings={async (req) => {
            await transport.saveAppSettings(req);
            setBootstrap(await transport.getAppBootstrap());
          }}
          onStartOAuth={async () => {
            await transport.startInteractiveOAuth();
          }}
          onCancelOAuth={() => transport.cancelInteractiveOAuth()}
          onValidateConnection={async () => {
            await transport.validateFeishuConnection();
            setBootstrap(await transport.getAppBootstrap());
          }}
          onLogout={async () => {
            await transport.logoutUser();
            setBootstrap(await transport.getAppBootstrap());
          }}
          onOpenInExplorer={(p) => void transport.openInExplorer(p)}
          onOpenShortcuts={() => {}}
          onNotify={() => {}}
        />
      </ContextMenuProvider>
    </div>
  );
};
