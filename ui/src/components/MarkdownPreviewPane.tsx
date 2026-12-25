import React, { useMemo } from "react";
import DOMPurify from "dompurify";
import { marked } from "marked";
import type { HostBridge } from "@/host/types";
import type {
  DocumentSyncStatus,
  SyncScope,
  SyncedMarkdownPreview
} from "@/types/models";
import {
  IconCopy,
  IconDoc,
  IconExternal,
  IconFolder,
  IconSync,
  IconTable,
  IconWinClose
} from "@/components/Icons";
import { copyTextToClipboard } from "@/utils/clipboard";
import { buildFeishuBrowserUrl } from "@/utils/feishuBrowserUrl";
import {
  getSupportedExternalPreviewUrl,
  rewritePreviewImages
} from "@/utils/markdownPreview";
import { resolveLocalPathForScope } from "@/utils/pathMapper";

interface MarkdownPreviewPaneProps {
  hostBridge: HostBridge;
  previewScope: SyncScope | null;
  syncRoot: string | null;
  syncStatus: DocumentSyncStatus | null;
  preview: SyncedMarkdownPreview | null;
  loading: boolean;
  error: string | null;
  onCloseSplit: () => void;
  onSyncScopeNow: (scope: SyncScope) => void;
  onOpenLocalDefault: (path: string) => void;
  onRevealInExplorer: (path: string) => void;
  onOpenExternalUrl: (url: string) => void;
  onNotify: (msg: string, level?: "info" | "ok" | "warn" | "error") => void;
}

export const MarkdownPreviewPane: React.FC<MarkdownPreviewPaneProps> = ({
  hostBridge,
  previewScope,
  syncRoot,
  syncStatus,
  preview,
  loading,
  error,
  onCloseSplit,
  onSyncScopeNow,
  onOpenLocalDefault,
  onRevealInExplorer,
  onOpenExternalUrl,
  onNotify
}) => {
  const renderedHtml = useMemo(() => {
    if (!preview?.markdown) return "";
    const rawHtml = marked.parse(preview.markdown, { gfm: true, async: false }) as string;
    const sanitized = DOMPurify.sanitize(rawHtml);
    return rewritePreviewImages(
      sanitized,
      preview.outputPath,
      preview.inlineImages,
      hostBridge.convertLocalFileSrc
    );
  }, [preview, hostBridge]);

  const localPath = useMemo(() => {
    if (preview?.outputPath) return preview.outputPath;
    if (!previewScope || !syncRoot) return null;
    return resolveLocalPathForScope(syncRoot, previewScope, syncStatus);
  }, [preview, previewScope, syncRoot, syncStatus]);

  const onlineUrl = useMemo(() => {
    if (!previewScope || previewScope.kind === "space") return null;
    return (
      buildFeishuBrowserUrl({
        kind: previewScope.kind,
        objType: previewScope.objType,
        documentId: previewScope.documentId,
        nodeToken: previewScope.nodeToken
      }).url ?? null
    );
  }, [previewScope]);

  const handleMarkdownClick = (e: React.MouseEvent<HTMLDivElement>) => {
    const anchor = (e.target as HTMLElement | null)?.closest("a");
    if (!anchor) return;
    e.preventDefault();
    const href = anchor.getAttribute("href");
    const safeUrl = getSupportedExternalPreviewUrl(href);
    if (!safeUrl) {
      onNotify("当前预览仅支持打开 http、https 或 mailto 外部链接。", "info");
      return;
    }
    onOpenExternalUrl(safeUrl);
  };

  return (
    <section className="fds-card fds-preview-pane" aria-label="Markdown 文档只读预览">
      <div className="fds-card-head">
        <div className="fds-card-title">
          {previewScope?.kind === "bitable" ? (
            <IconTable size={14} />
          ) : previewScope?.kind === "folder" ? (
            <IconFolder size={14} />
          ) : (
            <IconDoc size={14} />
          )}
          <span className="fds-card-title-text" title={previewScope?.displayPath ?? "文档预览"}>
            {preview?.title || previewScope?.title || "文档预览"}
          </span>
        </div>

        <div className="fds-subbar-group" style={{ gap: 3 }}>
          {localPath && (preview || syncStatus?.status === "synced") && (
            <>
              <button
                type="button"
                className="fds-icon-btn"
                style={{ height: 24, minWidth: 24 }}
                title="用默认应用打开本地文件"
                onClick={() => onOpenLocalDefault(localPath)}
              >
                <IconFolder size={13} />
              </button>
              <button
                type="button"
                className="fds-icon-btn"
                style={{ height: 24, minWidth: 24 }}
                title="复制本地文件路径"
                onClick={async () => {
                  await copyTextToClipboard(localPath);
                  onNotify("已复制本地文件路径", "ok");
                }}
              >
                <IconCopy size={13} />
              </button>
            </>
          )}
          {onlineUrl && (
            <button
              type="button"
              className="fds-icon-btn"
              style={{ height: 24, minWidth: 24 }}
              title="在飞书网页中打开"
              onClick={() => onOpenExternalUrl(onlineUrl)}
            >
              <IconExternal size={13} />
            </button>
          )}
          <button
            type="button"
            className="fds-icon-btn"
            style={{ height: 24, minWidth: 24 }}
            title="收起预览分屏"
            aria-label="收起预览分屏"
            onClick={onCloseSplit}
          >
            <IconWinClose />
          </button>
        </div>
      </div>

      <div className="fds-scroll-col">
        {!previewScope ? (
          <div className="fds-empty">
            <IconDoc size={26} />
            <div style={{ fontSize: 13, color: "var(--fg-secondary)", fontWeight: 500 }}>
              点击左侧目录中的文档标题即可在此只读预览
            </div>
            <div style={{ fontSize: 12 }}>
              点击文档名称仅用于预览，不会触发复选框勾选；本地图片支持桌面端与 AGY MCP App 双宿显示。
            </div>
          </div>
        ) : previewScope.kind === "folder" ? (
          <div className="fds-empty">
            <IconFolder size={26} />
            <div style={{ fontSize: 13, color: "var(--fg-secondary)", fontWeight: 500 }}>
              {previewScope.title}（目录节点）
            </div>
            <div style={{ fontSize: 12 }}>
              请选择目录下的具体 Markdown 文档进行预览，或直接打开本地目录查看。
            </div>
            <div className="fds-subbar-group" style={{ marginTop: 6 }}>
              {localPath && (
                <button
                  type="button"
                  className="fds-btn"
                  onClick={() => onOpenLocalDefault(localPath)}
                >
                  <IconFolder size={13} />
                  <span>打开本地文件夹</span>
                </button>
              )}
              {onlineUrl && (
                <button
                  type="button"
                  className="fds-btn"
                  onClick={() => onOpenExternalUrl(onlineUrl)}
                >
                  <IconExternal size={13} />
                  <span>在飞书打开</span>
                </button>
              )}
            </div>
          </div>
        ) : previewScope.kind === "bitable" ? (
          <div className="fds-empty">
            <IconTable size={26} />
            <div style={{ fontSize: 13, color: "var(--fg-secondary)", fontWeight: 500 }}>
              {previewScope.title}（{previewScope.objType === "sheet" ? "电子表格" : "多维表格"}）
            </div>
            <div style={{ fontSize: 12 }}>
              表格类文档会通过飞书导出接口同步为本地 <span className="mono">.xlsx</span> 文件。
            </div>
            <div className="fds-subbar-group" style={{ marginTop: 6 }}>
              {syncStatus?.status === "synced" && localPath ? (
                <>
                  <button
                    type="button"
                    className="fds-btn fds-btn-primary"
                    onClick={() => onOpenLocalDefault(localPath)}
                  >
                    <IconFolder size={13} />
                    <span>用默认应用打开 .xlsx</span>
                  </button>
                  <button
                    type="button"
                    className="fds-btn"
                    onClick={() => onRevealInExplorer(localPath)}
                  >
                    <span>在资源管理器中定位</span>
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  className="fds-btn fds-btn-primary"
                  onClick={() => onSyncScopeNow(previewScope)}
                >
                  <IconSync size={13} />
                  <span>立即同步此表格</span>
                </button>
              )}
              {onlineUrl && (
                <button
                  type="button"
                  className="fds-btn"
                  onClick={() => onOpenExternalUrl(onlineUrl)}
                >
                  <IconExternal size={13} />
                  <span>在飞书网页打开</span>
                </button>
              )}
            </div>
          </div>
        ) : loading ? (
          <div className="fds-empty">
            <div>正在加载本地 Markdown 预览…</div>
          </div>
        ) : error ? (
          <div className="fds-empty">
            <IconDoc size={24} />
            <div style={{ fontSize: 13, color: "var(--fg-secondary)", fontWeight: 500 }}>
              {error}
            </div>
            <div className="fds-subbar-group" style={{ marginTop: 6 }}>
              <button
                type="button"
                className="fds-btn fds-btn-primary"
                onClick={() => onSyncScopeNow(previewScope)}
              >
                <IconSync size={13} />
                <span>立即同步此文档</span>
              </button>
              {onlineUrl && (
                <button
                  type="button"
                  className="fds-btn"
                  onClick={() => onOpenExternalUrl(onlineUrl)}
                >
                  <IconExternal size={13} />
                  <span>在飞书网页打开</span>
                </button>
              )}
            </div>
          </div>
        ) : preview ? (
          <div
            className="fds-md-body"
            onClick={handleMarkdownClick}
            dangerouslySetInnerHTML={{ __html: renderedHtml }}
          />
        ) : null}
      </div>
    </section>
  );
};
