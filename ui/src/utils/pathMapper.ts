import type { DocumentSyncStatus, SyncScope } from "@/types/models";

function sanitizeSegment(input: string): string {
  const sanitized = input
    .replace(/[<>:"/\\|?*\x00-\x1f]/g, "_")
    .trim()
    .replace(/[. ]+$/, "")
    .trim();
  return sanitized || "untitled";
}

function joinPosix(base: string, segments: string[]): string {
  const cleanBase = base.replace(/\\/g, "/").replace(/\/+$/, "");
  return [cleanBase, ...segments].filter(Boolean).join("/");
}

/**
 * 解析节点对应的本地文件或目录路径（根治 F-03：优先使用后端 manifest 返回的真实 `.xlsx`/`.md` 路径，回退时按 `kind`/`objType` 区分扩展名）。
 */
export function resolveLocalPathForScope(
  syncRoot: string,
  scope: SyncScope,
  syncStatus?: DocumentSyncStatus | null
): string {
  if (syncStatus?.outputPath && syncStatus.outputPath.trim()) {
    return syncStatus.outputPath;
  }

  const spaceDir = sanitizeSegment(scope.spaceName || scope.spaceId);
  if (scope.kind === "space") {
    return joinPosix(syncRoot, [spaceDir]);
  }

  const cleanSegments = scope.pathSegments.map(sanitizeSegment);
  if (scope.kind === "folder") {
    return joinPosix(syncRoot, [spaceDir, ...cleanSegments]);
  }

  const ext =
    scope.kind === "bitable" ||
    scope.objType === "sheet" ||
    scope.objType === "bitable" ||
    syncStatus?.objType === "sheet" ||
    syncStatus?.objType === "bitable"
      ? ".xlsx"
      : ".md";

  const parents = cleanSegments.slice(0, Math.max(0, cleanSegments.length - 1));
  const leaf = cleanSegments[cleanSegments.length - 1] ?? sanitizeSegment(scope.title);
  return joinPosix(syncRoot, [spaceDir, ...parents, `${leaf}${ext}`]);
}
