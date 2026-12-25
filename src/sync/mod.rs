use crate::feishu::{
    ExportTaskResult, FeishuOpenApiClient, FeishuOpenApiConfig, FixtureMcpClient, McpError,
    RawBlock, RetryPolicy, fetch_openapi_with_retry, fetch_with_retry,
};
use crate::model::{
    CanonicalBlock, CanonicalDocument, ManifestRecord, SyncManifest, SyncSourceDocument,
};
use crate::render::{markdown_output_path, render_markdown, source_signature, stable_hash};
#[cfg(test)]
use crate::storage::{load_manifest, save_manifest, upsert_manifest_record};
use chrono::Utc;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const MAX_EXPORT_POLL_ATTEMPTS: u32 = 60;

fn normalize_block(raw_block: RawBlock) -> CanonicalBlock {
    match raw_block {
        RawBlock::Heading { level, text } => CanonicalBlock::Heading { level, text },
        RawBlock::Paragraph { text } => CanonicalBlock::Paragraph { text },
        RawBlock::Image { media_id, alt } => CanonicalBlock::Image { media_id, alt },
        RawBlock::OrderedList { items } => CanonicalBlock::OrderedList { items },
        RawBlock::BulletList { items } => CanonicalBlock::BulletList { items },
        RawBlock::CodeBlock { language, code } => CanonicalBlock::CodeBlock { language, code },
        RawBlock::Quote { text } => CanonicalBlock::Quote { text },
        RawBlock::Table { rows } => CanonicalBlock::Table { rows },
        RawBlock::Divider => CanonicalBlock::Divider,
        RawBlock::Todo { items } => CanonicalBlock::Todo { items },
    }
}

pub fn fetch_canonical_document(
    document_id: &str,
    mcp_server_name: &str,
    openapi_config: Option<&FeishuOpenApiConfig>,
) -> Result<CanonicalDocument, McpError> {
    let retry_policy = RetryPolicy {
        max_attempts: 2,
        backoff_ms: 150,
    };

    let raw_document = if let Some(config) = openapi_config {
        let client = FeishuOpenApiClient::new(config.clone());
        fetch_openapi_with_retry(&client, document_id, &retry_policy)?
    } else {
        let client = FixtureMcpClient::new(mcp_server_name.to_string());
        fetch_with_retry(&client, document_id, &retry_policy)?
    };

    let blocks = raw_document
        .blocks
        .into_iter()
        .map(normalize_block)
        .collect::<Vec<_>>();

    Ok(CanonicalDocument {
        document_id: raw_document.document_id,
        space_id: raw_document.space_id,
        title: raw_document.title,
        blocks,
    })
}

pub struct SyncWriteResult {
    pub output_path: String,
    pub image_assets: Vec<String>,
    pub content_hash: String,
    pub source_signature: String,
}

#[derive(Clone, Debug)]
pub struct SyncPipelineError {
    pub stage: String,
    pub message: String,
}

impl std::fmt::Display for SyncPipelineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for SyncPipelineError {}

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

/// 将飞书 `obj_type` 映射为默认导出文件后缀。
pub fn default_extension(obj_type: &str) -> &'static str {
    match obj_type.trim().to_ascii_lowercase().as_str() {
        "doc" | "docx" => "docx",
        "sheet" | "bitable" => "xlsx",
        "mindnote" => "pdf",
        "slides" => "pptx",
        _ => "docx",
    }
}

pub fn expected_output_path(sync_root: &Path, source_document: &SyncSourceDocument) -> PathBuf {
    match source_document
        .obj_type
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "sheet" | "bitable" => {
            let mut output_path = markdown_output_path(sync_root, source_document);
            let extension = default_extension(&source_document.obj_type);
            output_path.set_extension(extension);
            output_path
        }
        _ => markdown_output_path(sync_root, source_document),
    }
}

/// 带最大次数上限的导出状态轮询（根治 F-05 死循环挂起）。
pub fn poll_export_task_bounded<F>(
    max_attempts: u32,
    sleep_interval: Duration,
    mut poll_once: F,
) -> Result<ExportTaskResult, SyncPipelineError>
where
    F: FnMut() -> Result<Option<ExportTaskResult>, McpError>,
{
    let attempts = max_attempts.max(1);
    for attempt in 1..=attempts {
        match poll_once() {
            Ok(Some(result)) => return Ok(result),
            Ok(None) => {
                if attempt < attempts && !sleep_interval.is_zero() {
                    std::thread::sleep(sleep_interval);
                }
            }
            Err(err) => return Err(classify_export_error(err)),
        }
    }

    Err(SyncPipelineError {
        stage: "export-task".into(),
        message: format!("表格导出任务轮询超过 {attempts} 次仍未完成，已超时中止，请稍后重试。"),
    })
}

/// 通过飞书 Drive Export Task 接口异步导出表格/多维表格为 `.xlsx`。
pub fn sync_document_via_export(
    source_document: &SyncSourceDocument,
    sync_root: &Path,
    openapi_config: &FeishuOpenApiConfig,
    manifest: &SyncManifest,
) -> Result<ManifestRecord, SyncPipelineError> {
    let obj_type = if source_document.obj_type.is_empty() {
        "docx"
    } else {
        &source_document.obj_type
    };
    let extension = default_extension(obj_type);
    let client = FeishuOpenApiClient::new(openapi_config.clone());

    let response = client
        .create_export_task(&source_document.document_id, extension, obj_type)
        .map_err(classify_export_error)?;
    let ticket = response.ticket;

    let result = poll_export_task_bounded(
        MAX_EXPORT_POLL_ATTEMPTS,
        Duration::from_secs(1),
        || client.get_export_task_status(&ticket, &source_document.document_id),
    )?;

    let file_bytes = client
        .download_export_file(&result.file_token)
        .map_err(classify_export_error)?;

    let output_path = expected_output_path(sync_root, source_document);
    let output_path_string = output_path.to_string_lossy().to_string();

    if let Some(previous_output_path) = manifest
        .records
        .iter()
        .find(|record| record.document_id == source_document.document_id)
        .map(|record| record.output_path.clone())
    {
        if previous_output_path != output_path_string && Path::new(&previous_output_path).exists() {
            let _ = fs::remove_file(previous_output_path);
        }
    }

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(filesystem_error)?;
    }
    fs::write(&output_path, &file_bytes).map_err(filesystem_error)?;

    let content_hash = stable_hash(&file_bytes);

    Ok(ManifestRecord {
        document_id: source_document.document_id.clone(),
        space_id: source_document.space_id.clone(),
        space_name: source_document.space_name.clone(),
        node_token: source_document.node_token.clone(),
        title: source_document.title.clone(),
        version: source_document.version.clone(),
        update_time: source_document.update_time.clone(),
        source_path: source_document.source_path.clone(),
        path_segments: source_document.path_segments.clone(),
        output_path: output_path_string,
        content_hash,
        source_signature: format!("export:{extension}"),
        status: "success".into(),
        image_assets: Vec::new(),
        last_synced_at: now_iso(),
    })
}

fn classify_export_error(error: McpError) -> SyncPipelineError {
    let message = error.to_string();
    let stage = if is_auth_related_message(&message) {
        "auth"
    } else {
        "export-task"
    };
    SyncPipelineError {
        stage: stage.into(),
        message,
    }
}

pub fn is_auth_related_message(message: &str) -> bool {
    let normalized = message.to_lowercase();
    [
        "access denied",
        "authorization",
        "unauthorized",
        "permission",
        "scope",
        "token",
        "登录",
        "授权",
        "权限",
    ]
    .iter()
    .any(|keyword| normalized.contains(keyword))
}

fn classify_fetch_error(error: McpError) -> SyncPipelineError {
    let message = error.to_string();
    let stage = if is_auth_related_message(&message) {
        "auth"
    } else {
        "content-fetch"
    };
    SyncPipelineError {
        stage: stage.into(),
        message,
    }
}

fn classify_render_error(error: McpError) -> SyncPipelineError {
    let message = error.to_string();
    let lower = message.to_lowercase();
    let stage = if is_auth_related_message(&message) {
        "auth"
    } else if lower.contains("image") || lower.contains("media") {
        "image-resolution"
    } else {
        "markdown-render"
    };
    SyncPipelineError {
        stage: stage.into(),
        message,
    }
}

fn filesystem_error(err: std::io::Error) -> SyncPipelineError {
    SyncPipelineError {
        stage: "filesystem-write".into(),
        message: err.to_string(),
    }
}

#[cfg(test)]
fn storage_error(err: String) -> SyncPipelineError {
    SyncPipelineError {
        stage: "filesystem-write".into(),
        message: err,
    }
}

/// 抓取、渲染并将 Docx 文档及本地图片落盘，返回写入结果与待合并的清单记录。
pub fn sync_document_content(
    source_document: &SyncSourceDocument,
    sync_root: &Path,
    image_dir_name: &str,
    mcp_server_name: &str,
    openapi_config: Option<&FeishuOpenApiConfig>,
    manifest: &SyncManifest,
) -> Result<(SyncWriteResult, ManifestRecord), SyncPipelineError> {
    let canonical = fetch_canonical_document(
        &source_document.document_id,
        mcp_server_name,
        openapi_config,
    )
    .map_err(classify_fetch_error)?;
    let output_path = markdown_output_path(sync_root, source_document);
    let markdown_dir = output_path.parent().unwrap_or(sync_root);
    let rendered = if let Some(config) = openapi_config {
        let client = FeishuOpenApiClient::new(config.clone());
        render_markdown(&canonical, markdown_dir, sync_root, image_dir_name, &client)
            .map_err(classify_render_error)?
    } else {
        let client = FixtureMcpClient::new(mcp_server_name.to_string());
        render_markdown(&canonical, markdown_dir, sync_root, image_dir_name, &client)
            .map_err(classify_render_error)?
    };
    let output_path_string = output_path.to_string_lossy().to_string();

    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent).map_err(filesystem_error)?;
    }
    if let Some(previous_output_path) = manifest
        .records
        .iter()
        .find(|record| record.document_id == source_document.document_id)
        .map(|record| record.output_path.clone())
    {
        if previous_output_path != output_path_string && Path::new(&previous_output_path).exists() {
            let _ = fs::remove_file(previous_output_path);
        }
    }

    fs::write(&output_path, &rendered.markdown).map_err(filesystem_error)?;

    let mut written_assets = Vec::new();
    for asset in rendered.image_assets {
        let asset_path = sync_root.join(&asset.relative_path);
        if let Some(parent) = asset_path.parent() {
            fs::create_dir_all(parent).map_err(filesystem_error)?;
        }
        if !asset_path.exists() {
            fs::write(&asset_path, asset.bytes).map_err(filesystem_error)?;
        }
        written_assets.push(asset.relative_path);
    }

    let content_hash = stable_hash(rendered.markdown.as_bytes());
    let source_signature = source_signature(&canonical);
    let record = ManifestRecord {
        document_id: source_document.document_id.clone(),
        space_id: source_document.space_id.clone(),
        space_name: source_document.space_name.clone(),
        node_token: source_document.node_token.clone(),
        title: source_document.title.clone(),
        version: source_document.version.clone(),
        update_time: source_document.update_time.clone(),
        source_path: source_document.source_path.clone(),
        path_segments: source_document.path_segments.clone(),
        output_path: output_path_string.clone(),
        content_hash: content_hash.clone(),
        source_signature: source_signature.clone(),
        status: "success".into(),
        image_assets: written_assets.clone(),
        last_synced_at: now_iso(),
    };

    Ok((
        SyncWriteResult {
            output_path: output_path_string,
            image_assets: written_assets,
            content_hash,
            source_signature,
        },
        record,
    ))
}

#[cfg(test)]
pub fn sync_document_to_disk(
    source_document: &SyncSourceDocument,
    sync_root: &Path,
    image_dir_name: &str,
    mcp_server_name: &str,
    openapi_config: Option<&FeishuOpenApiConfig>,
) -> Result<SyncWriteResult, SyncPipelineError> {
    let manifest = load_manifest(sync_root).unwrap_or_default();
    let (result, record) = sync_document_content(
        source_document,
        sync_root,
        image_dir_name,
        mcp_server_name,
        openapi_config,
        &manifest,
    )?;
    let mut manifest = manifest;
    upsert_manifest_record(&mut manifest, record);
    save_manifest(sync_root, &manifest).map_err(storage_error)?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CanonicalBlock;

    #[test]
    fn maps_raw_document_to_canonical_model() {
        let document = fetch_canonical_document("doc-eng-api", "user-feishu-mcp", None)
            .expect("canonical fetch should succeed");

        assert_eq!(document.document_id, "doc-eng-api");
        assert_eq!(document.space_id, "kb-eng");
        assert_eq!(document.title, "研发API概览");
        assert!(matches!(document.blocks[0], CanonicalBlock::Heading { .. }));
        assert!(matches!(document.blocks[2], CanonicalBlock::Image { .. }));
    }

    #[test]
    fn syncs_document_to_disk_and_updates_manifest() {
        let dir = tempfile::tempdir().expect("tempdir");

        let source = SyncSourceDocument {
            document_id: "doc-eng-api".into(),
            space_id: "kb-eng".into(),
            space_name: "研发知识库".into(),
            node_token: "node-doc-eng-api".into(),
            title: "研发API概览".into(),
            version: "v1".into(),
            update_time: "t1".into(),
            path_segments: vec!["研发规范".into(), "研发API概览".into()],
            source_path: "研发知识库/研发规范/研发API概览".into(),
            obj_type: String::new(),
            cleanup_local_only: false,
        };

        let result = sync_document_to_disk(&source, dir.path(), "_assets", "user-feishu-mcp", None)
            .expect("sync to disk should succeed");

        assert!(result.output_path.ends_with(".md"));
        assert_eq!(result.image_assets.len(), 1);
        assert!(result.image_assets[0].starts_with("_assets/"));
    }

    #[test]
    fn export_only_output_path_uses_parent_segments_without_duplicate_leaf_folder() {
        let source = SyncSourceDocument {
            document_id: "bitable-product-demand-pool".into(),
            space_id: "kb-product".into(),
            space_name: "产品知识库".into(),
            node_token: "node-bitable-product-demand-pool".into(),
            title: "需求池".into(),
            version: "v1".into(),
            update_time: "t1".into(),
            path_segments: vec!["方案库".into(), "产品方案总览".into(), "需求池".into()],
            source_path: "产品知识库/方案库/产品方案总览/需求池".into(),
            obj_type: "bitable".into(),
            cleanup_local_only: false,
        };

        let output = expected_output_path(Path::new("C:/tmp/sync-target"), &source);

        assert_eq!(
            output,
            Path::new("C:/tmp/sync-target")
                .join("产品知识库")
                .join("方案库")
                .join("产品方案总览")
                .join("需求池.xlsx")
        );
    }

    #[test]
    fn classifies_permission_fetch_failures_as_auth() {
        let error = classify_fetch_error(McpError::Transport(
            "Access denied. One of the following scopes is required".into(),
        ));
        assert_eq!(error.stage, "auth");
    }

    #[test]
    fn classifies_media_render_failures_as_image_resolution() {
        let error = classify_render_error(McpError::Transport(
            "Image resource `media-1` not found".into(),
        ));
        assert_eq!(error.stage, "image-resolution");
    }

    #[test]
    fn export_polling_stops_with_timeout_error_instead_of_infinite_loop() {
        let mut calls = 0u32;
        let err = poll_export_task_bounded(3, Duration::ZERO, || {
            calls += 1;
            Ok(None)
        })
        .expect_err("should timeout after 3 attempts");
        assert_eq!(calls, 3);
        assert_eq!(err.stage, "export-task");
        assert!(err.message.contains("超时"));
    }
}
