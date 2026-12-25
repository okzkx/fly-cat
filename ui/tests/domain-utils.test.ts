import { describe, expect, it } from "vitest";
import type { KnowledgeBaseNode, SyncScope } from "@/types/models";
import { buildFeishuBrowserUrl } from "@/utils/feishuBrowserUrl";
import {
  getSupportedExternalPreviewUrl,
  rewritePreviewImages
} from "@/utils/markdownPreview";
import { resolveLocalPathForScope } from "@/utils/pathMapper";
import { parsePermissionFailure } from "@/utils/syncFailurePresentation";
import {
  buildAllKnowledgeSpaceScopes,
  buildSelectionSummary
} from "@/utils/syncSelection";
import {
  buildScopeFromNode,
  computeTriState,
  getNodeCheckVisualState,
  toggleSourceSelection,
  trySubtractCoveredDescendant
} from "@/utils/treeSelection";

describe("F-01: 飞书在线链接构造", () => {
  it("知识库节点（含电子表格与多维表格）统一优先走 /wiki/<nodeToken>", () => {
    expect(
      buildFeishuBrowserUrl({
        kind: "bitable",
        objType: "sheet",
        nodeToken: "wikcnSheet01",
        documentId: "shtcn123"
      })
    ).toEqual({ url: "https://feishu.cn/wiki/wikcnSheet01" });

    expect(
      buildFeishuBrowserUrl({
        kind: "bitable",
        objType: "bitable",
        nodeToken: "wikcnBase01",
        documentId: "bascn123"
      })
    ).toEqual({ url: "https://feishu.cn/wiki/wikcnBase01" });
  });

  it("无 nodeToken 时按 objType 分流 /sheets /base /docx", () => {
    expect(
      buildFeishuBrowserUrl({ kind: "bitable", objType: "sheet", documentId: "shtcn123" })
    ).toEqual({ url: "https://feishu.cn/sheets/shtcn123" });
    expect(
      buildFeishuBrowserUrl({ kind: "bitable", objType: "bitable", documentId: "bascn123" })
    ).toEqual({ url: "https://feishu.cn/base/bascn123" });
    expect(
      buildFeishuBrowserUrl({ kind: "document", objType: "docx", documentId: "doxcn123" })
    ).toEqual({ url: "https://feishu.cn/docx/doxcn123" });
  });
});

describe("F-03: 本地打开路径映射（表格 .xlsx vs 文档 .md）", () => {
  it("优先返回 manifest 真实 outputPath，回退时表格用 .xlsx", () => {
    const scope: SyncScope = {
      kind: "bitable",
      objType: "sheet",
      spaceId: "kb-ops",
      spaceName: "运维知识库",
      title: "值班表",
      displayPath: "运维知识库 / 值班表",
      pathSegments: ["值班表"]
    };
    expect(resolveLocalPathForScope("C:/sync", scope)).toBe("C:/sync/运维知识库/值班表.xlsx");
    expect(
      resolveLocalPathForScope("C:/sync", scope, {
        status: "synced",
        lastSyncedAt: "2026-12-25T00:00:00Z",
        outputPath: "D:/custom/表.xlsx"
      })
    ).toBe("D:/custom/表.xlsx");
  });
});

describe("F-07: Markdown 预览双宿本地图与外链解析", () => {
  it("优先使用后端内联 data URI 渲染本地图，其次走 Tauri convertFileSrc", () => {
    const html = '<p><img src="../../_assets/a.png" alt="a" /><img src="../../_assets/b.png" alt="b" /></p>';
    const rewritten = rewritePreviewImages(
      html,
      "C:/sync/KB/Sub/doc.md",
      { "../../_assets/a.png": "data:image/png;base64,AAA" },
      (p) => `asset://localhost/${p.replace(/\\/g, "/")}`
    );
    expect(rewritten).toContain('src="data:image/png;base64,AAA"');
    expect(rewritten).toContain('src="asset://localhost/C:/sync/_assets/b.png"');
  });

  it("外链支持 http/https/mailto/协议相对与无 scheme 域名，拒绝相对路径", () => {
    expect(getSupportedExternalPreviewUrl("https://feishu.cn/wiki/abc")).toBe(
      "https://feishu.cn/wiki/abc"
    );
    expect(getSupportedExternalPreviewUrl("//open.feishu.cn/doc")).toBe(
      "https://open.feishu.cn/doc"
    );
    expect(getSupportedExternalPreviewUrl("feishu.cn/doc")).toBe("https://feishu.cn/doc");
    expect(getSupportedExternalPreviewUrl("./local.md")).toBeNull();
  });
});

describe("gou.md 脱钩三态复选框与多空间整库摘要", () => {
  const docA: KnowledgeBaseNode = {
    key: "document:kb-eng:doc-a",
    kind: "document",
    spaceId: "kb-eng",
    spaceName: "研发知识库",
    title: "文档 A",
    displayPath: "研发知识库 / 目录 / 文档 A",
    nodeToken: "n-a",
    documentId: "doc-a",
    pathSegments: ["目录", "文档 A"],
    hasChildren: false,
    isExpandable: false,
    objType: "docx"
  };
  const docB: KnowledgeBaseNode = {
    ...docA,
    key: "document:kb-eng:doc-b",
    title: "文档 B",
    displayPath: "研发知识库 / 目录 / 文档 B",
    nodeToken: "n-b",
    documentId: "doc-b",
    pathSegments: ["目录", "文档 B"]
  };
  const folder: KnowledgeBaseNode = {
    key: "folder:kb-eng:dir-1",
    kind: "folder",
    spaceId: "kb-eng",
    spaceName: "研发知识库",
    title: "目录",
    displayPath: "研发知识库 / 目录",
    nodeToken: "dir-1",
    pathSegments: ["目录"],
    hasChildren: true,
    isExpandable: true,
    objType: "folder",
    children: [docA, docB]
  };

  it("父目录勾选后子节点全选中，取消一个子节点后拆分为其余兄弟并令父节点呈半选", () => {
    const folderScope = buildScopeFromNode(folder);
    const { sources: checkedAll } = toggleSourceSelection([], folderScope, true);
    expect(getNodeCheckVisualState(folder, checkedAll)).toBe("checked");
    expect(getNodeCheckVisualState(docA, checkedAll)).toBe("checked");
    expect(getNodeCheckVisualState(docB, checkedAll)).toBe("checked");

    const subtracted = trySubtractCoveredDescendant(
      checkedAll,
      buildScopeFromNode(docA),
      docA.key,
      { "kb-eng": [folder] }
    );
    expect(subtracted).not.toBeNull();
    const nextSources = subtracted!.sources;
    expect(getNodeCheckVisualState(docA, nextSources)).toBe("unchecked");
    expect(getNodeCheckVisualState(docB, nextSources)).toBe("checked");
    expect(getNodeCheckVisualState(folder, nextSources)).toBe("indeterminate");
  });

  it("三态计算与多空间整库摘要正确", () => {
    expect(computeTriState(new Set(["a"]), "a", ["b"])).toBe("mixed");
    const scopes = buildAllKnowledgeSpaceScopes([
      { id: "s1", name: "空间1", selected: true },
      { id: "s2", name: "空间2", selected: false }
    ]);
    const summary = buildSelectionSummary(scopes);
    expect(summary?.spaceName).toBe("全部知识库");
    expect(summary?.rootCount).toBe(2);
  });

  it("解析飞书权限缺口提示与申请链接", () => {
    const parsed = parsePermissionFailure(
      "Access denied. required: [docx:document, drive:file:download] https://open.feishu.cn/app/cli_x/auth"
    );
    expect(parsed?.scopes).toEqual(["docx:document", "drive:file:download"]);
    expect(parsed?.applyUrl).toBe("https://open.feishu.cn/app/cli_x/auth");
  });
});
