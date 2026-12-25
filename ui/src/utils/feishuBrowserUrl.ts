export interface BrowserOpenTarget {
  kind: "document" | "bitable" | "folder";
  objType?: string;
  documentId?: string;
  nodeToken?: string;
}

/**
 * 构造飞书在线浏览器访问地址（根治 F-01：表格/多维表格打开页面不存在）。
 *
 * - 知识库内节点只要具备 `nodeToken`，统一优先走 `https://feishu.cn/wiki/<nodeToken>`（飞书 Wiki 原生路由 `docx`/`sheet`/`bitable`/`folder` 均有效）；
 * - 缺失 `nodeToken` 时按真实 `objType` 分流：`sheet` -> `/sheets/<docId>`、`bitable` -> `/base/<docId>`、`docx` -> `/docx/<docId>`。
 */
export function buildFeishuBrowserUrl(target: BrowserOpenTarget): { url?: string; error?: string } {
  const token = target.nodeToken?.trim();
  const docId = target.documentId?.trim();
  const objType = target.objType?.trim().toLowerCase() ?? "";

  if (token) {
    return { url: `https://feishu.cn/wiki/${token}` };
  }

  if (target.kind === "folder") {
    return { error: "该文件夹缺少知识库节点标识，无法在浏览器中打开" };
  }

  if (!docId) {
    return { error: "无效的文档标识" };
  }

  if (objType === "sheet") {
    return { url: `https://feishu.cn/sheets/${docId}` };
  }
  if (objType === "bitable" || target.kind === "bitable") {
    return { url: `https://feishu.cn/base/${docId}` };
  }
  return { url: `https://feishu.cn/docx/${docId}` };
}
