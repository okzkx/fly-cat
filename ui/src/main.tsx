import React from "react";
import ReactDOM from "react-dom/client";
import "@/styles/fonts.css";
import "@/styles/desktop-host.css";
import "@/styles/theme.css";
import "@/styles/shell.css";
import { TauriTransport } from "@/transport/tauriTransport";
import { PreviewTransport } from "@/transport/previewTransport";
import { TauriHostBridge } from "@/host/tauriHostBridge";
import { PreviewHostBridge } from "@/host/previewHostBridge";
import { FlyCatWorkbench } from "@/components/FlyCatWorkbench";

const isTauri = typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
const transport = isTauri ? new TauriTransport() : new PreviewTransport();
const hostBridge = isTauri ? new TauriHostBridge() : new PreviewHostBridge();

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <FlyCatWorkbench transport={transport} hostBridge={hostBridge} />
  </React.StrictMode>
);
