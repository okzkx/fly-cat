import type { KnowledgeBaseNode, SyncScope } from "@/types/models";
import { dedupeSelectedSources, scopeKey } from "@/utils/syncSelection";

export function buildScopeFromNode(node: KnowledgeBaseNode): SyncScope {
  return {
    kind: node.kind,
    spaceId: node.spaceId,
    spaceName: node.spaceName,
    title: node.title,
    displayPath: node.displayPath,
    nodeToken: node.nodeToken,
    documentId: node.documentId,
    pathSegments: node.pathSegments,
    includesDescendants: node.kind === "document" && node.hasChildren,
    objType: node.objType
  };
}

export function collectDocumentScopes(nodes: KnowledgeBaseNode[]): SyncScope[] {
  const scopes: SyncScope[] = [];
  for (const node of nodes) {
    if (node.kind === "document" || node.kind === "bitable") {
      scopes.push(buildScopeFromNode(node));
    }
    if (node.children?.length) {
      scopes.push(...collectDocumentScopes(node.children));
    }
  }
  return scopes;
}

export function sourceHasCoveredDescendants(scope: SyncScope): boolean {
  return (
    scope.kind === "space" ||
    scope.kind === "folder" ||
    (scope.kind === "document" && Boolean(scope.includesDescendants))
  );
}

export function sourceCoversDescendant(ancestor: SyncScope, descendant: SyncScope): boolean {
  if (!sourceHasCoveredDescendants(ancestor)) {
    return false;
  }
  if (ancestor.spaceId !== descendant.spaceId || scopeKey(ancestor) === scopeKey(descendant)) {
    return false;
  }
  if (ancestor.kind === "space") {
    return descendant.kind !== "space";
  }
  if (
    ancestor.kind === "document" &&
    descendant.kind !== "document" &&
    descendant.kind !== "bitable"
  ) {
    return false;
  }
  if (ancestor.pathSegments.length >= descendant.pathSegments.length) {
    return false;
  }
  return ancestor.pathSegments.every((segment, index) => descendant.pathSegments[index] === segment);
}

export function normalizeSelectedSources(sources: SyncScope[]): SyncScope[] {
  const deduped = dedupeSelectedSources(sources);
  let normalized: SyncScope[] = [];

  for (const source of deduped) {
    if (normalized.some((existing) => sourceCoversDescendant(existing, source))) {
      continue;
    }
    if (sourceHasCoveredDescendants(source)) {
      normalized = normalized.filter((existing) => !sourceCoversDescendant(source, existing));
    }
    normalized.push(source);
  }

  return normalized;
}

export function selectSourceRoots(
  existingSources: SyncScope[],
  nextSource: SyncScope
): { replacedCrossSpaceSelection: boolean; sources: SyncScope[] } {
  const replacedCrossSpaceSelection = existingSources.some(
    (source) => source.spaceId !== nextSource.spaceId
  );
  const baseSources = replacedCrossSpaceSelection
    ? []
    : existingSources.filter((source) => source.spaceId === nextSource.spaceId);

  return {
    replacedCrossSpaceSelection,
    sources: normalizeSelectedSources([...baseSources, nextSource])
  };
}

export function unselectSourceRoots(
  existingSources: SyncScope[],
  targetSource: SyncScope
): SyncScope[] {
  return normalizeSelectedSources(
    existingSources.filter((source) => scopeKey(source) !== scopeKey(targetSource))
  );
}

export function toggleSourceSelection(
  existingSources: SyncScope[],
  targetSource: SyncScope,
  checked: boolean
): { replacedCrossSpaceSelection: boolean; sources: SyncScope[] } {
  if (checked) {
    return selectSourceRoots(existingSources, targetSource);
  }
  return {
    replacedCrossSpaceSelection: false,
    sources: unselectSourceRoots(existingSources, targetSource)
  };
}

export type TriState = "all-checked" | "none-checked" | "mixed";

export function collectAllDescendantKeys(nodes: KnowledgeBaseNode[], targetKey: string): string[] {
  const result: string[] = [];
  let found = false;

  function addChildrenKeys(children: KnowledgeBaseNode[] | undefined): void {
    if (!children) return;
    for (const child of children) {
      result.push(child.key);
      addChildrenKeys(child.children);
    }
  }

  function walk(currentNodes: KnowledgeBaseNode[]): void {
    for (const node of currentNodes) {
      if (found) return;
      if (node.key === targetKey) {
        found = true;
        addChildrenKeys(node.children);
        return;
      }
      if (node.children?.length) {
        walk(node.children);
      }
    }
  }

  walk(nodes);
  return result;
}

export function computeTriState(
  currentCheckedKeys: Set<string>,
  nodeKey: string,
  allDescendantKeys: string[]
): TriState {
  const allKeys = [nodeKey, ...allDescendantKeys];
  const checkedCount = allKeys.filter((key) => currentCheckedKeys.has(key)).length;
  if (checkedCount === allKeys.length) return "all-checked";
  if (checkedCount === 0) return "none-checked";
  return "mixed";
}

function descendantContainsKey(node: KnowledgeBaseNode, key: string): boolean {
  if (node.key === key) return true;
  return node.children?.some((c) => descendantContainsKey(c, key)) ?? false;
}

export function scopesAfterRemovingExcluded(
  parent: KnowledgeBaseNode,
  excludedKey: string
): SyncScope[] {
  const out: SyncScope[] = [];
  if (!parent.children?.length) return out;
  for (const child of parent.children) {
    if (child.key === excludedKey) continue;
    if (descendantContainsKey(child, excludedKey)) {
      out.push(...scopesAfterRemovingExcluded(child, excludedKey));
    } else {
      out.push(buildScopeFromNode(child));
    }
  }
  return out;
}

export function scopesForRootsExcludingKey(
  roots: KnowledgeBaseNode[],
  excludedKey: string
): SyncScope[] {
  const out: SyncScope[] = [];
  for (const root of roots) {
    if (root.key === excludedKey) continue;
    if (descendantContainsKey(root, excludedKey)) {
      out.push(...scopesAfterRemovingExcluded(root, excludedKey));
    } else {
      out.push(buildScopeFromNode(root));
    }
  }
  return normalizeSelectedSources(out);
}

function findNodeMatchingScope(
  nodes: KnowledgeBaseNode[],
  target: SyncScope
): KnowledgeBaseNode | null {
  for (const n of nodes) {
    const s = buildScopeFromNode(n);
    if (scopeKey(s) === scopeKey(target)) return n;
    if (n.children?.length) {
      const f = findNodeMatchingScope(n.children, target);
      if (f) return f;
    }
  }
  return null;
}

/**
 * gou.md 反选拆分：当某子节点因祖先被选而处于选中状态时，取消勾选会把祖先拆分为其余兄弟显式范围。
 */
export function trySubtractCoveredDescendant(
  selectedSources: SyncScope[],
  excludedScope: SyncScope,
  excludedNodeKey: string,
  spaceTrees: Record<string, KnowledgeBaseNode[]>
): { sources: SyncScope[] } | null {
  const covering = selectedSources.find(
    (s) => sourceCoversDescendant(s, excludedScope) && scopeKey(s) !== scopeKey(excludedScope)
  );
  if (!covering) return null;

  const roots = spaceTrees[excludedScope.spaceId];
  if (!roots?.length) return null;

  let newPieces: SyncScope[];
  if (covering.kind === "space") {
    newPieces = scopesForRootsExcludingKey(roots, excludedNodeKey);
  } else {
    const match = findNodeMatchingScope(roots, covering);
    if (!match?.children?.length) return null;
    newPieces = normalizeSelectedSources(scopesAfterRemovingExcluded(match, excludedNodeKey));
  }

  const rest = selectedSources.filter((s) => scopeKey(s) !== scopeKey(covering));
  return { sources: normalizeSelectedSources([...rest, ...newPieces]) };
}

export function attachLoadedChildren(
  nodes: KnowledgeBaseNode[],
  parentNodeToken: string,
  children: KnowledgeBaseNode[]
): KnowledgeBaseNode[] {
  return nodes.map((node) => {
    if (node.nodeToken === parentNodeToken) {
      return { ...node, children };
    }
    if (!node.children?.length) return node;
    return {
      ...node,
      children: attachLoadedChildren(node.children, parentNodeToken, children)
    };
  });
}

/** 计算节点在 gou.md 规则下的复选框视觉态（checked / indeterminate / unchecked）。 */
export function getNodeCheckVisualState(
  node: KnowledgeBaseNode,
  selectedSources: SyncScope[]
): "checked" | "indeterminate" | "unchecked" {
  const selfScope = buildScopeFromNode(node);
  const selfKey = scopeKey(selfScope);
  const explicitlySelected = selectedSources.some((s) => scopeKey(s) === selfKey);
  const coveredByAncestor = selectedSources.some((s) => sourceCoversDescendant(s, selfScope));
  if (explicitlySelected || coveredByAncestor) {
    return "checked";
  }

  if (node.children && node.children.length > 0) {
    const states = node.children.map((child) => getNodeCheckVisualState(child, selectedSources));
    if (states.every((s) => s === "checked")) return "checked";
    if (states.some((s) => s === "checked" || s === "indeterminate")) return "indeterminate";
  }
  return "unchecked";
}
