use crate::feishu::{FeishuOpenApiClient, FeishuOpenApiConfig, FeishuWikiNode};
use crate::model::{
    AppSettings, KnowledgeBaseNode, ManifestRecord, SelectedSyncScope, StoredUserSession,
    SyncFailureSummary, SyncManifest, SyncRunError, SyncSelectionSummary, SyncSourceDocument,
};
use crate::security::{assert_inside_root, safe_delete_path};
use crate::storage::{load_manifest, remove_manifest_records, save_manifest};
use crate::sync::expected_output_path;
use chrono::{Local, TimeZone, Utc};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn now_epoch_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

pub fn format_iso_for_task_name(value: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(value)
        .map(|datetime| {
            datetime
                .with_timezone(&Local)
                .format("%Y-%m-%d %H:%M:%S")
                .to_string()
        })
        .unwrap_or_else(|_| value.to_string())
}

pub fn build_task_name(created_at: &str) -> String {
    format!("同步任务 - {}", format_iso_for_task_name(created_at))
}

fn parse_legacy_system_time_debug(value: &str) -> Option<String> {
    let intervals = value
        .strip_prefix("SystemTime { intervals: ")?
        .strip_suffix(" }")?
        .trim()
        .parse::<i128>()
        .ok()?;
    let unix_intervals = intervals.checked_sub(116_444_736_000_000_000)?;
    let seconds = (unix_intervals / 10_000_000) as i64;
    let nanos = ((unix_intervals % 10_000_000) * 100) as u32;
    Utc.timestamp_opt(seconds, nanos)
        .single()
        .map(|datetime| datetime.to_rfc3339())
}

pub fn normalize_timestamp_string(value: &str) -> String {
    if let Ok(datetime) = chrono::DateTime::parse_from_rfc3339(value) {
        return datetime.with_timezone(&Utc).to_rfc3339();
    }
    parse_legacy_system_time_debug(value).unwrap_or_else(now_iso)
}

pub fn summarize_failure_category(category: &str) -> &'static str {
    match category {
        "auth" => "授权",
        "discovery" => "发现",
        "content-fetch" => "内容抓取",
        "markdown-render" => "Markdown 渲染",
        "image-resolution" => "图片处理",
        "export-task" => "表格导出",
        "filesystem-write" | "filesystem" => "文件写入",
        _ => "未知",
    }
}

pub fn build_failure_summary(errors: &[SyncRunError]) -> Option<SyncFailureSummary> {
    if errors.is_empty() {
        return None;
    }

    let mut counts: HashMap<&str, u32> = HashMap::new();
    for error in errors {
        *counts.entry(error.category.as_str()).or_default() += 1;
    }

    let (dominant_category, count) = counts
        .into_iter()
        .max_by_key(|(_, count)| *count)
        .map(|(category, count)| (category.to_string(), count))?;
    let sample_error = errors
        .iter()
        .find(|error| error.category == dominant_category)
        .unwrap_or(&errors[0]);

    let message = if count == errors.len() as u32 {
        format!(
            "本次失败主要发生在{}阶段（{}项）。{}",
            summarize_failure_category(&dominant_category),
            count,
            sample_error.message
        )
    } else {
        format!(
            "本次共有 {} 项失败，主要集中在{}阶段（{}项）。{}",
            errors.len(),
            summarize_failure_category(&dominant_category),
            count,
            sample_error.message
        )
    };

    Some(SyncFailureSummary {
        category: dominant_category,
        message,
        count,
    })
}

/// 构造飞书在线浏览器访问 URL（根治 F-01：知识库内表格/多维表格打开页面不存在）。
///
/// 规则：
/// - 只要存在知识库 `node_token`，一律走 `https://feishu.cn/wiki/<node_token>`（飞书 Wiki 原生支持 `docx` / `sheet` / `bitable` / `folder`，绝不会因误把 wiki `node_token` 当 `/base/<app_token>` 导致 404）；
/// - 无 `node_token` 时按真实 `obj_type` 分流：`sheet` -> `/sheets/<doc_id>`，`bitable` -> `/base/<doc_id>`，`docx` -> `/docx/<doc_id>`。
pub fn build_feishu_online_url(
    kind: &str,
    obj_type: &str,
    node_token: Option<&str>,
    document_id: Option<&str>,
) -> Option<String> {
    let token = node_token.map(str::trim).filter(|s| !s.is_empty());
    let doc_id = document_id.map(str::trim).filter(|s| !s.is_empty());

    if let Some(nt) = token {
        return Some(format!("https://feishu.cn/wiki/{nt}"));
    }

    let id = doc_id?;
    let normalized_obj = obj_type.trim().to_ascii_lowercase();
    match normalized_obj.as_str() {
        "sheet" => Some(format!("https://feishu.cn/sheets/{id}")),
        "bitable" => Some(format!("https://feishu.cn/base/{id}")),
        "docx" | "doc" => Some(format!("https://feishu.cn/docx/{id}")),
        _ => match kind {
            "bitable" => Some(format!("https://feishu.cn/base/{id}")),
            "document" => Some(format!("https://feishu.cn/docx/{id}")),
            _ => None,
        },
    }
}

/// 计算任务进度百分比（根治 F-06：带跳过的任务按 `processed / total` 计算并在完成时归位 100%）。
pub fn calculate_task_progress(processed: u32, total: u32) -> u32 {
    if total == 0 {
        return 0;
    }
    (((processed.min(total) as f64) / (total as f64)) * 100.0).round() as u32
}

pub fn build_scope_key(kind: &str, space_id: &str, identifier: &str) -> String {
    format!("{kind}:{space_id}:{identifier}")
}

pub fn join_display_path(space_name: &str, path_segments: &[String]) -> String {
    if path_segments.is_empty() {
        space_name.to_string()
    } else {
        format!("{space_name} / {}", path_segments.join(" / "))
    }
}

pub fn selected_source_key(source: &SelectedSyncScope) -> String {
    match source.kind.as_str() {
        "space" => format!("space:{}", source.space_id),
        "document" => format!(
            "document:{}:{}",
            source.space_id,
            source
                .document_id
                .clone()
                .unwrap_or_else(|| source.title.clone())
        ),
        _ => format!(
            "{}:{}:{}",
            source.kind,
            source.space_id,
            source
                .node_token
                .clone()
                .unwrap_or_else(|| source.title.clone())
        ),
    }
}

pub fn dedupe_selected_sources(selected_sources: &[SelectedSyncScope]) -> Vec<SelectedSyncScope> {
    let mut index_by_key: HashMap<String, usize> = HashMap::new();
    let mut deduped: Vec<SelectedSyncScope> = Vec::new();
    for source in selected_sources {
        let key = selected_source_key(source);
        if let Some(index) = index_by_key.get(&key).copied() {
            if let Some(existing) = deduped.get_mut(index) {
                if source.includes_descendants && !existing.includes_descendants {
                    *existing = source.clone();
                }
            }
        } else {
            index_by_key.insert(key, deduped.len());
            deduped.push(source.clone());
        }
    }
    deduped
}

fn source_has_covered_descendants(source: &SelectedSyncScope) -> bool {
    source.kind == "space"
        || source.kind == "folder"
        || (source.kind == "document" && source.includes_descendants)
}

fn source_covers_descendant(ancestor: &SelectedSyncScope, descendant: &SelectedSyncScope) -> bool {
    if !source_has_covered_descendants(ancestor) || ancestor.space_id != descendant.space_id {
        return false;
    }
    if selected_source_key(ancestor) == selected_source_key(descendant) {
        return false;
    }
    if ancestor.kind == "space" {
        return descendant.kind != "space";
    }
    if ancestor.kind == "document" && descendant.kind != "document" && descendant.kind != "bitable"
    {
        return false;
    }
    ancestor.path_segments.len() < descendant.path_segments.len()
        && ancestor
            .path_segments
            .iter()
            .zip(descendant.path_segments.iter())
            .all(|(a, b)| a == b)
}

pub fn normalize_selected_sources(selected_sources: &[SelectedSyncScope]) -> Vec<SelectedSyncScope> {
    let mut normalized = Vec::new();
    for source in dedupe_selected_sources(selected_sources) {
        if normalized
            .iter()
            .any(|existing| source_covers_descendant(existing, &source))
        {
            continue;
        }
        if source_has_covered_descendants(&source) {
            normalized.retain(|existing| !source_covers_descendant(&source, existing));
        }
        normalized.push(source);
    }
    normalized
}

pub fn legacy_selected_scope(selected_sources: &[SelectedSyncScope]) -> Option<SelectedSyncScope> {
    (selected_sources.len() == 1).then(|| selected_sources[0].clone())
}

pub fn build_selection_summary(
    selected_sources: &[SelectedSyncScope],
    selected_scope: Option<&SelectedSyncScope>,
    effective_document_count: Option<u32>,
) -> Option<SyncSelectionSummary> {
    let sources = dedupe_selected_sources(selected_sources);
    if sources.is_empty() {
        return selected_scope.map(|scope| SyncSelectionSummary {
            kind: scope.kind.clone(),
            space_id: scope.space_id.clone(),
            space_name: scope.space_name.clone(),
            title: scope.title.clone(),
            display_path: scope.display_path.clone(),
            document_count: u32::from(scope.kind == "document" || scope.kind == "bitable"),
            preview_paths: vec![scope.display_path.clone()],
            includes_descendants: scope.includes_descendants,
            root_count: 1,
        });
    }

    if sources.len() == 1 {
        let source = &sources[0];
        return Some(SyncSelectionSummary {
            kind: source.kind.clone(),
            space_id: source.space_id.clone(),
            space_name: source.space_name.clone(),
            title: source.title.clone(),
            display_path: source.display_path.clone(),
            document_count: effective_document_count.unwrap_or(u32::from(
                source.kind == "document" || source.kind == "bitable",
            )),
            preview_paths: vec![source.display_path.clone()],
            includes_descendants: source.includes_descendants,
            root_count: 1,
        });
    }

    let first = &sources[0];
    let root_count = sources.len() as u32;
    let all_spaces = sources.iter().all(|source| source.kind == "space");
    if all_spaces {
        return Some(SyncSelectionSummary {
            kind: "multi-source".into(),
            space_id: first.space_id.clone(),
            space_name: "全部知识库".into(),
            title: format!("全部知识库（{} 个空间）", root_count),
            display_path: format!("全部知识库（已选 {} 个知识空间）", root_count),
            document_count: effective_document_count.unwrap_or(root_count),
            preview_paths: sources
                .iter()
                .take(4)
                .map(|s| s.display_path.clone())
                .collect(),
            includes_descendants: true,
            root_count,
        });
    }

    let all_documents = sources.iter().all(|source| source.kind == "document");
    let includes_descendants = sources.iter().any(|source| source.includes_descendants);
    Some(SyncSelectionSummary {
        kind: if all_documents {
            "multi-document".into()
        } else {
            "multi-source".into()
        },
        space_id: first.space_id.clone(),
        space_name: first.space_name.clone(),
        title: if all_documents {
            if includes_descendants {
                format!("{} 文档分支同步", first.space_name)
            } else {
                format!("{} 多文档同步", first.space_name)
            }
        } else {
            format!("{} 多来源同步", first.space_name)
        },
        display_path: if includes_descendants {
            if all_documents {
                format!("{}（已选 {} 个文档分支）", first.space_name, root_count)
            } else {
                format!("{}（已选 {} 个同步根）", first.space_name, root_count)
            }
        } else if all_documents {
            format!("{}（已选 {} 篇文档）", first.space_name, root_count)
        } else {
            format!("{}（已选 {} 个同步根）", first.space_name, root_count)
        },
        document_count: effective_document_count.unwrap_or(root_count),
        preview_paths: sources
            .iter()
            .take(3)
            .map(|source| source.display_path.clone())
            .collect(),
        includes_descendants,
        root_count,
    })
}

/// 校验同步范围选择（根治 F-02：全部为 `space` 级整库同步时允许跨多个知识空间；精细目录/文档组合仍限定在同一知识库内）。
pub fn validate_selected_sources(
    selected_sources: &[SelectedSyncScope],
) -> Result<Vec<SelectedSyncScope>, String> {
    let normalized = normalize_selected_sources(selected_sources);
    if normalized.is_empty() {
        return Err("请先选择一个同步范围。".into());
    }

    let all_spaces = normalized.iter().all(|source| source.kind == "space");
    if normalized.len() > 1 && !all_spaces {
        let space_id = normalized[0].space_id.clone();
        if normalized.iter().any(|source| source.space_id != space_id) {
            return Err("一次只能在同一知识库内组合选择目录或文档。".into());
        }
    }

    for source in &normalized {
        if (source.kind == "document" || source.kind == "bitable")
            && source
                .document_id
                .as_deref()
                .unwrap_or("")
                .trim()
                .is_empty()
        {
            return Err("缺少文档标识，无法创建同步任务。".into());
        }
    }

    Ok(normalized)
}

pub fn node_kind_from_obj_type(obj_type: &str, has_children: bool) -> String {
    let normalized = obj_type.trim().to_ascii_lowercase();
    match normalized.as_str() {
        "docx" => "document",
        "wiki" | "folder" => "folder",
        "bitable" | "sheet" => "bitable",
        _ if has_children => "folder",
        _ => "bitable",
    }
    .to_string()
}

pub fn is_expandable_node(kind: &str, has_children: bool) -> bool {
    has_children && kind != "bitable"
}

pub fn manifest_record_has_local_output(record: &ManifestRecord) -> bool {
    Path::new(&record.output_path).is_file()
}

pub fn infer_obj_type_from_manifest_record(record: &ManifestRecord) -> String {
    let sig = record.source_signature.as_str();
    if sig.starts_with("export:") {
        let ext = sig
            .trim_start_matches("export:")
            .trim()
            .to_ascii_lowercase();
        if ext == "xlsx" || ext == "csv" || ext.contains("sheet") {
            return "sheet".into();
        }
        return "bitable".into();
    }
    if record
        .output_path
        .to_ascii_lowercase()
        .ends_with(".xlsx")
    {
        return "sheet".into();
    }
    "docx".into()
}

pub fn knowledge_base_node_from_manifest_orphan(
    record: &ManifestRecord,
    space_name: &str,
) -> KnowledgeBaseNode {
    let obj_type = infer_obj_type_from_manifest_record(record);
    let kind = node_kind_from_obj_type(&obj_type, false);
    let document_id = record.document_id.clone();
    let key = build_scope_key(&kind, &record.space_id, document_id.as_str());
    let title = format!("{}（仅本地）", record.title);
    KnowledgeBaseNode {
        key,
        kind,
        space_id: record.space_id.clone(),
        space_name: space_name.to_string(),
        title,
        display_path: join_display_path(space_name, &record.path_segments),
        node_token: record.node_token.clone(),
        document_id: Some(document_id),
        path_segments: record.path_segments.clone(),
        wiki_list_version: String::new(),
        has_children: false,
        is_expandable: false,
        obj_type,
        local_only_not_on_remote: true,
        children: vec![],
    }
}

pub fn merge_remote_missing_manifest_nodes(
    mut remote: Vec<KnowledgeBaseNode>,
    space_id: &str,
    space_name: &str,
    parent_path: &[String],
    manifest: &SyncManifest,
) -> Vec<KnowledgeBaseNode> {
    let remote_doc_ids: HashSet<String> = remote
        .iter()
        .filter_map(|node| node.document_id.clone())
        .collect();
    let expected_depth = parent_path.len() + 1;
    let mut extras: Vec<KnowledgeBaseNode> = Vec::new();
    for record in &manifest.records {
        if record.status != "success"
            || !manifest_record_has_local_output(record)
            || record.space_id != space_id
            || record.path_segments.len() != expected_depth
        {
            continue;
        }
        if !parent_path
            .iter()
            .enumerate()
            .all(|(index, segment)| record.path_segments.get(index) == Some(segment))
        {
            continue;
        }
        if remote_doc_ids.contains(&record.document_id) {
            continue;
        }
        if extras
            .iter()
            .chain(remote.iter())
            .any(|node| node.document_id.as_deref() == Some(record.document_id.as_str()))
        {
            continue;
        }
        extras.push(knowledge_base_node_from_manifest_orphan(record, space_name));
    }
    extras.sort_by(|a, b| a.title.cmp(&b.title));
    remote.extend(extras);
    remote
}

fn resolve_space_name(client: &FeishuOpenApiClient, space_id: &str) -> Result<String, String> {
    client
        .list_spaces()
        .map_err(|err| err.to_string())?
        .into_iter()
        .find(|space| space.space_id == space_id)
        .map(|space| space.name)
        .ok_or_else(|| format!("未找到知识空间：{space_id}"))
}

fn resolve_path_segments_for_node(
    client: &FeishuOpenApiClient,
    space_id: &str,
    target_node_token: &str,
) -> Result<Vec<String>, String> {
    fn walk(
        client: &FeishuOpenApiClient,
        space_id: &str,
        parent_node_token: Option<&str>,
        parent_path: &[String],
        target_node_token: &str,
    ) -> Result<Option<Vec<String>>, String> {
        let nodes = client
            .list_child_nodes(space_id, parent_node_token)
            .map_err(|err| err.to_string())?;

        for node in nodes {
            let mut path_segments = parent_path.to_vec();
            path_segments.push(node.title.clone());
            if node.node_token == target_node_token {
                return Ok(Some(path_segments));
            }
            if node.has_child {
                if let Some(found) = walk(
                    client,
                    space_id,
                    Some(&node.node_token),
                    &path_segments,
                    target_node_token,
                )? {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    walk(client, space_id, None, &[], target_node_token)?
        .ok_or_else(|| format!("未找到知识库节点：{target_node_token}"))
}

fn resolve_wiki_node_by_token(
    client: &FeishuOpenApiClient,
    space_id: &str,
    target_node_token: &str,
) -> Result<FeishuWikiNode, String> {
    fn walk(
        client: &FeishuOpenApiClient,
        space_id: &str,
        parent_node_token: Option<&str>,
        target_node_token: &str,
    ) -> Result<Option<FeishuWikiNode>, String> {
        let nodes = client
            .list_child_nodes(space_id, parent_node_token)
            .map_err(|err| err.to_string())?;
        for node in nodes {
            if node.node_token == target_node_token {
                return Ok(Some(node));
            }
            if node.has_child {
                if let Some(found) =
                    walk(client, space_id, Some(&node.node_token), target_node_token)?
                {
                    return Ok(Some(found));
                }
            }
        }
        Ok(None)
    }

    walk(client, space_id, None, target_node_token)?
        .ok_or_else(|| format!("未找到知识库节点：{target_node_token}"))
}

fn build_tree_nodes_from_openapi(
    client: &FeishuOpenApiClient,
    space_id: &str,
    space_name: &str,
    parent_node_token: Option<&str>,
    parent_path: &[String],
) -> Result<Vec<KnowledgeBaseNode>, String> {
    let nodes = client
        .list_child_nodes(space_id, parent_node_token)
        .map_err(|err| err.to_string())?;
    let mut result = Vec::new();

    for node in nodes {
        let mut path_segments = parent_path.to_vec();
        path_segments.push(node.title.clone());
        let kind = node_kind_from_obj_type(&node.obj_type, node.has_child);
        let is_expandable = is_expandable_node(&kind, node.has_child);
        let identifier = if kind == "document" {
            node.obj_token.clone()
        } else {
            node.node_token.clone()
        };

        result.push(KnowledgeBaseNode {
            key: build_scope_key(&kind, space_id, &identifier),
            kind,
            space_id: space_id.to_string(),
            space_name: space_name.to_string(),
            title: node.title.clone(),
            display_path: join_display_path(space_name, &path_segments),
            node_token: node.node_token.clone(),
            document_id: matches!(node.obj_type.as_str(), "docx" | "sheet" | "bitable")
                .then_some(node.obj_token.clone()),
            path_segments,
            wiki_list_version: node.version.clone(),
            has_children: node.has_child,
            is_expandable,
            obj_type: node.obj_type.clone(),
            local_only_not_on_remote: false,
            children: vec![],
        });
    }

    Ok(result)
}

pub fn app_settings_to_openapi_config(
    settings: &AppSettings,
    session: &StoredUserSession,
) -> Option<FeishuOpenApiConfig> {
    if settings.app_id.trim().is_empty()
        || settings.app_secret.trim().is_empty()
        || session.access_token.trim().is_empty()
    {
        return None;
    }

    Some(FeishuOpenApiConfig {
        endpoint: settings.endpoint.clone(),
        access_token: session.access_token.clone(),
    })
}

pub fn list_space_source_tree_from_openapi(
    space_id: &str,
    parent_node_token: Option<&str>,
    settings: &AppSettings,
    session: &StoredUserSession,
    sync_root_for_manifest: Option<&Path>,
) -> Result<Vec<KnowledgeBaseNode>, String> {
    let config = app_settings_to_openapi_config(settings, session)
        .ok_or_else(|| "Feishu OpenAPI user session missing".to_string())?;
    let client = FeishuOpenApiClient::new(config);
    let space_name = resolve_space_name(&client, space_id)?;
    let parent_path = parent_node_token
        .map(|token| resolve_path_segments_for_node(&client, space_id, token))
        .transpose()?
        .unwrap_or_default();
    let mut nodes = build_tree_nodes_from_openapi(
        &client,
        space_id,
        &space_name,
        parent_node_token,
        &parent_path,
    )?;
    if let Some(root) = sync_root_for_manifest {
        let manifest = load_manifest(root).unwrap_or_default();
        nodes = merge_remote_missing_manifest_nodes(
            nodes,
            space_id,
            &space_name,
            &parent_path,
            &manifest,
        );
    }
    Ok(nodes)
}

fn looks_like_version_timestamp(value: &str) -> bool {
    let trimmed = value.trim();
    (trimmed.len() == 10 || trimmed.len() == 13) && trimmed.chars().all(|ch| ch.is_ascii_digit())
}

fn has_valid_discovery_version(version: &str, update_time: &str) -> bool {
    let version = version.trim();
    let update_time = update_time.trim();
    !version.is_empty()
        && !update_time.is_empty()
        && version != update_time
        && !looks_like_version_timestamp(version)
}

pub fn wiki_node_has_discovery_metadata(node: &FeishuWikiNode) -> bool {
    !node.title.trim().is_empty() && has_valid_discovery_version(&node.version, &node.update_time)
}

pub fn build_sync_document_from_wiki_node(
    space_name: &str,
    path_segments: &[String],
    node: &FeishuWikiNode,
) -> SyncSourceDocument {
    SyncSourceDocument {
        document_id: node.obj_token.clone(),
        space_id: node.space_id.clone(),
        space_name: space_name.to_string(),
        node_token: node.node_token.clone(),
        title: node.title.clone(),
        version: node.version.clone(),
        update_time: node.update_time.clone(),
        source_path: join_display_path(space_name, path_segments).replace(" / ", "/"),
        path_segments: path_segments.to_vec(),
        obj_type: node.obj_type.clone(),
        cleanup_local_only: false,
    }
}

fn find_manifest_record_for_cleanup<'a>(
    manifest: &'a SyncManifest,
    document_id: &str,
) -> Option<&'a ManifestRecord> {
    manifest.records.iter().find(|record| {
        record.document_id == document_id
            && record.status == "success"
            && manifest_record_has_local_output(record)
    })
}

fn sync_source_document_from_manifest_cleanup(record: &ManifestRecord) -> SyncSourceDocument {
    let obj_type = infer_obj_type_from_manifest_record(record);
    SyncSourceDocument {
        document_id: record.document_id.clone(),
        space_id: record.space_id.clone(),
        space_name: record.space_name.clone(),
        node_token: record.node_token.clone(),
        title: record.title.clone(),
        version: record.version.clone(),
        update_time: record.update_time.clone(),
        source_path: record.source_path.clone(),
        path_segments: record.path_segments.clone(),
        obj_type,
        cleanup_local_only: true,
    }
}

fn manifest_record_in_selected_scope(
    record: &ManifestRecord,
    selected_sources: &[SelectedSyncScope],
) -> bool {
    for scope in selected_sources {
        match scope.kind.as_str() {
            "space" => {
                if scope.space_id == record.space_id {
                    return true;
                }
            }
            "folder" => {
                if scope.space_id != record.space_id
                    || record.path_segments.len() <= scope.path_segments.len()
                {
                    continue;
                }
                if scope
                    .path_segments
                    .iter()
                    .enumerate()
                    .all(|(i, seg)| record.path_segments.get(i) == Some(seg))
                {
                    return true;
                }
            }
            "document" | "bitable" => {
                if scope.document_id.as_deref() == Some(record.document_id.as_str())
                    && scope.space_id == record.space_id
                {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn append_manifest_only_documents_missing_from_remote(
    documents: &mut Vec<SyncSourceDocument>,
    seen: &mut HashSet<String>,
    selected_sources: &[SelectedSyncScope],
    manifest: &SyncManifest,
) {
    for record in &manifest.records {
        if record.status != "success"
            || !manifest_record_has_local_output(record)
            || seen.contains(&record.document_id)
            || !manifest_record_in_selected_scope(record, selected_sources)
        {
            continue;
        }
        seen.insert(record.document_id.clone());
        documents.push(sync_source_document_from_manifest_cleanup(record));
    }
}

pub fn discover_documents_from_openapi(
    selected_scope: &SelectedSyncScope,
    settings: &AppSettings,
    session: &StoredUserSession,
    manifest: &SyncManifest,
) -> Result<Vec<SyncSourceDocument>, String> {
    let config = app_settings_to_openapi_config(settings, session)
        .ok_or_else(|| "Feishu OpenAPI user session missing".to_string())?;
    let client = FeishuOpenApiClient::new(config);

    fn collect_children(
        client: &FeishuOpenApiClient,
        scope: &SelectedSyncScope,
        base_path: &[String],
        manifest: &SyncManifest,
    ) -> Result<Vec<SyncSourceDocument>, String> {
        let nodes = client
            .list_child_nodes(&scope.space_id, scope.node_token.as_deref())
            .map_err(|err| err.to_string())?;
        let mut documents = Vec::new();

        for node in nodes {
            let mut path_segments = base_path.to_vec();
            path_segments.push(node.title.clone());
            let kind = node_kind_from_obj_type(&node.obj_type, node.has_child);
            let is_expandable = is_expandable_node(&kind, node.has_child);

            if kind == "document" {
                if wiki_node_has_discovery_metadata(&node) {
                    documents.push(build_sync_document_from_wiki_node(
                        &scope.space_name,
                        &path_segments,
                        &node,
                    ));
                } else {
                    let summary = client
                        .fetch_document_summary_with_retry(&node.obj_token)
                        .map_err(|err| err.to_string())?;
                    documents.push(SyncSourceDocument {
                        document_id: node.obj_token.clone(),
                        space_id: node.space_id.clone(),
                        space_name: scope.space_name.clone(),
                        node_token: node.node_token.clone(),
                        title: summary.title,
                        version: summary.version,
                        update_time: summary.update_time,
                        source_path: join_display_path(&scope.space_name, &path_segments)
                            .replace(" / ", "/"),
                        path_segments: path_segments.clone(),
                        obj_type: node.obj_type.clone(),
                        cleanup_local_only: false,
                    });
                }
            } else if kind == "bitable" {
                documents.push(SyncSourceDocument {
                    document_id: node.obj_token.clone(),
                    space_id: node.space_id.clone(),
                    space_name: scope.space_name.clone(),
                    node_token: node.node_token.clone(),
                    title: node.title.clone(),
                    version: node.version.clone(),
                    update_time: node.update_time.clone(),
                    source_path: join_display_path(&scope.space_name, &path_segments)
                        .replace(" / ", "/"),
                    path_segments: path_segments.clone(),
                    obj_type: node.obj_type.clone(),
                    cleanup_local_only: false,
                });
            }

            if is_expandable {
                let child_scope = SelectedSyncScope {
                    kind: if kind == "document" {
                        "document".into()
                    } else {
                        "folder".into()
                    },
                    space_id: scope.space_id.clone(),
                    space_name: scope.space_name.clone(),
                    title: node.title.clone(),
                    display_path: join_display_path(&scope.space_name, &path_segments),
                    node_token: Some(node.node_token.clone()),
                    document_id: (kind == "document").then_some(node.obj_token.clone()),
                    path_segments: path_segments.clone(),
                    includes_descendants: kind == "document",
                    obj_type: node.obj_type.clone(),
                };
                documents.extend(collect_children(client, &child_scope, &path_segments, manifest)?);
            }
        }
        Ok(documents)
    }

    if selected_scope.kind == "document" {
        let document_id = selected_scope
            .document_id
            .as_deref()
            .ok_or_else(|| "缺少文档标识，无法创建同步任务。".to_string())?;
        let mut documents = match client.fetch_document_summary_with_retry(document_id) {
            Ok(summary) => vec![SyncSourceDocument {
                document_id: document_id.to_string(),
                space_id: selected_scope.space_id.clone(),
                space_name: selected_scope.space_name.clone(),
                node_token: selected_scope.node_token.clone().unwrap_or_default(),
                title: summary.title,
                version: summary.version,
                update_time: summary.update_time,
                source_path: join_display_path(
                    &selected_scope.space_name,
                    &selected_scope.path_segments,
                )
                .replace(" / ", "/"),
                path_segments: selected_scope.path_segments.clone(),
                obj_type: "docx".into(),
                cleanup_local_only: false,
            }],
            Err(error) => {
                if let Some(record) = find_manifest_record_for_cleanup(manifest, document_id) {
                    vec![sync_source_document_from_manifest_cleanup(record)]
                } else {
                    return Err(error.to_string());
                }
            }
        };
        if selected_scope.includes_descendants {
            documents.extend(collect_children(
                &client,
                selected_scope,
                &selected_scope.path_segments,
                manifest,
            )?);
        }
        return Ok(documents);
    }

    if selected_scope.kind == "bitable" {
        let document_id = selected_scope
            .document_id
            .as_deref()
            .ok_or_else(|| "缺少文档标识，无法创建同步任务。".to_string())?;
        let node_token = selected_scope.node_token.as_deref().unwrap_or_default();
        let wiki_node =
            match resolve_wiki_node_by_token(&client, &selected_scope.space_id, node_token) {
                Ok(node) => node,
                Err(error) => {
                    if let Some(record) = manifest.records.iter().find(|candidate| {
                        candidate.document_id == document_id
                            && candidate.space_id == selected_scope.space_id
                            && candidate.status == "success"
                            && manifest_record_has_local_output(candidate)
                    }) {
                        return Ok(vec![sync_source_document_from_manifest_cleanup(record)]);
                    }
                    return Err(error);
                }
            };
        let path_segments = if selected_scope.path_segments.is_empty() {
            resolve_path_segments_for_node(&client, &selected_scope.space_id, node_token)?
        } else {
            selected_scope.path_segments.clone()
        };
        let source_path =
            join_display_path(&selected_scope.space_name, &path_segments).replace(" / ", "/");
        return Ok(vec![SyncSourceDocument {
            document_id: document_id.to_string(),
            space_id: selected_scope.space_id.clone(),
            space_name: selected_scope.space_name.clone(),
            node_token: node_token.to_string(),
            title: wiki_node.title,
            version: wiki_node.version,
            update_time: wiki_node.update_time,
            source_path,
            path_segments,
            obj_type: wiki_node.obj_type,
            cleanup_local_only: false,
        }]);
    }

    let base_path = if selected_scope.kind == "folder" {
        selected_scope.path_segments.clone()
    } else {
        vec![]
    };
    collect_children(&client, selected_scope, &base_path, manifest)
}

pub fn discover_documents_from_sources(
    selected_sources: &[SelectedSyncScope],
    settings: &AppSettings,
    session: &StoredUserSession,
    output_root: &Path,
) -> Result<Vec<SyncSourceDocument>, String> {
    let manifest = load_manifest(output_root).unwrap_or_default();
    let mut seen = HashSet::new();
    let mut documents = Vec::new();
    for source in selected_sources {
        for document in discover_documents_from_openapi(source, settings, session, &manifest)? {
            if seen.insert(document.document_id.clone()) {
                documents.push(document);
            }
        }
    }
    append_manifest_only_documents_missing_from_remote(
        &mut documents,
        &mut seen,
        selected_sources,
        &manifest,
    );
    Ok(documents)
}

pub fn is_document_unchanged(
    document: &SyncSourceDocument,
    output_root: &Path,
    manifest: &SyncManifest,
) -> bool {
    if document.cleanup_local_only {
        return false;
    }
    let expected = expected_output_path(output_root, document)
        .to_string_lossy()
        .to_string();
    manifest.records.iter().any(|record| {
        record.document_id == document.document_id
            && record.status == "success"
            && record.source_path == document.source_path
            && record.output_path == expected
            && manifest_record_has_local_output(record)
    })
}

pub fn uses_export_download(document: &SyncSourceDocument, openapi_config_available: bool) -> bool {
    openapi_config_available
        && matches!(
            document.obj_type.trim().to_ascii_lowercase().as_str(),
            "sheet" | "bitable"
        )
}

/// 删除受影响的本地图片资产（根治 F-04：同时支持 `sync_root/_assets/` 与旧版同级相对路径，且保留仍被其他文档引用的共享图片）。
fn delete_unreferenced_assets(
    sync_root: &Path,
    file_path: &Path,
    assets: &[String],
    still_referenced_assets: &HashSet<String>,
    use_trash: bool,
) {
    for asset in assets {
        if still_referenced_assets.contains(asset) {
            continue;
        }
        let candidates = [
            sync_root.join(asset),
            file_path.parent().unwrap_or(sync_root).join(asset),
        ];
        for cand in candidates {
            if let Ok(safe) = assert_inside_root(sync_root, &cand) {
                if safe.is_file() {
                    let _ = safe_delete_path(&safe, use_trash);
                }
            }
        }
    }
}

/// 批量清理本地已同步文档与清单记录（生产环境移入系统回收站，根治 F-04）。
pub fn purge_manifest_documents_for_ids(
    sync_root: &Path,
    manifest: &mut SyncManifest,
    document_ids: &[String],
    use_trash: bool,
) -> Result<u32, String> {
    let id_set: HashSet<&str> = document_ids.iter().map(String::as_str).collect();
    let still_referenced: HashSet<String> = manifest
        .records
        .iter()
        .filter(|r| !id_set.contains(r.document_id.as_str()))
        .flat_map(|r| r.image_assets.iter().cloned())
        .collect();

    let to_remove: Vec<(String, Vec<String>)> = document_ids
        .iter()
        .filter_map(|id| {
            manifest
                .records
                .iter()
                .find(|r| r.document_id == *id)
                .map(|r| (r.output_path.clone(), r.image_assets.clone()))
        })
        .collect();

    let mut deleted_count = 0u32;
    for (output_path, image_assets) in &to_remove {
        let file_path = Path::new(output_path);
        if let Ok(safe_file) = assert_inside_root(sync_root, file_path) {
            if safe_file.is_file() && safe_delete_path(&safe_file, use_trash)? {
                deleted_count += 1;
            }
        }
        delete_unreferenced_assets(sync_root, file_path, image_assets, &still_referenced, use_trash);
    }

    remove_manifest_records(manifest, document_ids);
    save_manifest(sync_root, manifest)?;
    clean_empty_dirs(sync_root);
    Ok(deleted_count)
}

/// 强制更新预处理：将旧本地副本、子目录及独享图片移入回收站，并清空清单版本号以便重拉。
pub fn prepare_force_repulled_documents_with_mode(
    sync_root: &Path,
    document_ids: &[String],
    use_trash: bool,
) -> Result<u32, String> {
    let mut manifest = load_manifest(sync_root).unwrap_or_default();
    let id_set: HashSet<&str> = document_ids.iter().map(String::as_str).collect();
    let still_referenced: HashSet<String> = manifest
        .records
        .iter()
        .filter(|r| !id_set.contains(r.document_id.as_str()))
        .flat_map(|r| r.image_assets.iter().cloned())
        .collect();

    let mut touched = 0u32;
    for id in document_ids {
        let Some(record) = manifest.records.iter_mut().find(|r| r.document_id == *id) else {
            continue;
        };

        let output_path = Path::new(&record.output_path);
        if let Ok(safe_file) = assert_inside_root(sync_root, output_path) {
            if safe_file.is_file() {
                let _ = safe_delete_path(&safe_file, use_trash);
            }
        }
        delete_unreferenced_assets(
            sync_root,
            output_path,
            &record.image_assets,
            &still_referenced,
            use_trash,
        );

        if output_path.extension().and_then(|e| e.to_str()) == Some("md") {
            if let Some(parent_dir) = output_path.parent() {
                if let Some(stem) = output_path.file_stem().and_then(|s| s.to_str()) {
                    let wiki_child_dir = parent_dir.join(stem);
                    if let Ok(safe_dir) = assert_inside_root(sync_root, &wiki_child_dir) {
                        if safe_dir.is_dir() {
                            let _ = safe_delete_path(&safe_dir, use_trash);
                        }
                    }
                }
            }
        }

        record.version.clear();
        record.update_time.clear();
        record.content_hash.clear();
        touched += 1;
    }

    save_manifest(sync_root, &manifest)?;
    clean_empty_dirs(sync_root);
    Ok(touched)
}

pub fn clean_empty_dirs(sync_root: &Path) {
    fn is_empty_dir(p: &Path) -> bool {
        fs::read_dir(p)
            .map(|mut entries| entries.next().is_none())
            .unwrap_or(false)
    }

    fn remove_empty_recursive(dir: &Path, root: &Path) {
        if !dir.is_dir() {
            return;
        }
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    remove_empty_recursive(&path, root);
                }
            }
        }
        if dir != root && is_empty_dir(dir) {
            let _ = fs::remove_dir(dir);
        }
    }

    remove_empty_recursive(sync_root, sync_root);
}
