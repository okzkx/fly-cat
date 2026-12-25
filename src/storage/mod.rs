use crate::model::{
    AppPreferences, AppSettings, DocumentFreshnessResult, ManifestRecord, StoredUserSession,
    SyncManifest, SyncTask, clamp_ui_zoom,
};
use crate::security::normalize_lexical_path;
use rusqlite::{Connection, params};
use serde::{Serialize, de::DeserializeOwned};
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub const APP_DATA_DIR_NAME: &str = "feishu-docs-sync";
pub const LEGACY_TAURI_IDENTIFIER: &str = "com.feishu-docs-sync";

/// 解析应用共享原生数据目录（Tauri 桌面端与 MCP 插件端默认 100% 共享）：
/// - 若传入显式 `override_dir`（测试或沙箱隔离）则优先使用；
/// - 否则统一落 `%LOCALAPPDATA%\feishu-docs-sync\`（无 local data dir 时退回 config dir）。
pub fn resolve_app_data_dir(override_dir: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(dir) = override_dir {
        let raw = dir.to_string_lossy();
        if !raw.trim().is_empty() {
            return Ok(normalize_lexical_path(dir));
        }
    }

    let base = dirs::data_local_dir()
        .or_else(dirs::config_dir)
        .ok_or_else(|| "无法解析系统原生应用数据目录".to_string())?;
    Ok(base.join(APP_DATA_DIR_NAME))
}

/// 默认同步根目录基准（系统「文档」目录，缺失时回落当前工作目录）。
pub fn default_sync_root_base() -> Result<PathBuf, String> {
    if let Some(doc_dir) = dirs::document_dir() {
        return Ok(doc_dir);
    }
    std::env::current_dir().map_err(|e| e.to_string())
}

pub fn resolve_sync_root_from_base(base: &Path, configured_path: &str) -> Result<PathBuf, String> {
    let configured = configured_path.trim();
    if configured.is_empty() {
        return Err("请输入同步目录".into());
    }
    let path = PathBuf::from(configured);
    let resolved = if path.is_absolute() {
        path
    } else {
        base.join(path)
    };
    Ok(normalize_lexical_path(&resolved))
}

pub fn resolve_sync_root_path(configured_path: &str) -> Result<PathBuf, String> {
    resolve_sync_root_from_base(&default_sync_root_base()?, configured_path)
}

pub fn resolve_sync_root_string(configured_path: &str) -> Result<String, String> {
    Ok(resolve_sync_root_path(configured_path)?
        .to_string_lossy()
        .replace('\\', "/"))
}

/// 首次升级到新共享原生目录时，自动从旧版 Tauri `%APPDATA%\com.feishu-docs-sync\` 无损复制配置与登录态（只复制不删除旧文件）。
pub fn migrate_legacy_appdata_if_needed(target_data_dir: &Path) -> bool {
    let Some(roaming_base) = dirs::config_dir() else {
        return false;
    };
    let legacy_dir = roaming_base.join(LEGACY_TAURI_IDENTIFIER);
    migrate_legacy_files_from(&legacy_dir, target_data_dir)
}

pub fn migrate_legacy_files_from(legacy_dir: &Path, target_data_dir: &Path) -> bool {
    if !legacy_dir.is_dir() || legacy_dir == target_data_dir {
        return false;
    }

    let mut copied_any = false;
    for filename in ["app-settings.json", "auth-session.json", "sync-tasks.json"] {
        let src = legacy_dir.join(filename);
        let dst = target_data_dir.join(filename);
        if src.is_file() && !dst.exists() {
            if fs::create_dir_all(target_data_dir).is_ok() && fs::copy(&src, &dst).is_ok() {
                copied_any = true;
            }
        }
    }
    copied_any
}

/// 原子写入 UTF-8 无 BOM 文本（先落同目录临时文件再覆盖替换，防止半写损坏）。
pub fn atomic_write_utf8(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("目标路径缺少父目录：{}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败：{} ({e})", parent.display()))?;

    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("file"),
        Uuid::new_v4()
    );
    let tmp_path = parent.join(tmp_name);
    fs::write(&tmp_path, content.as_bytes())
        .map_err(|e| format!("写入临时文件失败：{} ({e})", tmp_path.display()))?;

    if let Err(err) = fs::rename(&tmp_path, path) {
        // Windows 上目标已存在时 rename 可能报错，先删再替换
        if path.exists() {
            let _ = fs::remove_file(path);
            if fs::rename(&tmp_path, path).is_ok() {
                return Ok(());
            }
        }
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("替换文件失败：{} ({err})", path.display()));
    }
    Ok(())
}

pub fn load_json_file<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    if !path.exists() {
        return Ok(None);
    }
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let trimmed = raw.trim_start_matches('\u{feff}');
    let parsed = serde_json::from_str(trimmed).map_err(|e| e.to_string())?;
    Ok(Some(parsed))
}

pub fn save_json_file<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let content = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    atomic_write_utf8(path, &format!("{content}\n"))
}

// === 应用配置、偏好、会话与任务存储（全部接受任意 data_dir: &Path） ===

pub fn preferences_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("preferences.json")
}

pub fn settings_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("app-settings.json")
}

pub fn session_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("auth-session.json")
}

pub fn tasks_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join("sync-tasks.json")
}

pub fn load_preferences(data_dir: &Path) -> AppPreferences {
    let mut prefs = load_json_file::<AppPreferences>(&preferences_file_path(data_dir))
        .ok()
        .flatten()
        .unwrap_or_default();
    prefs.ui_zoom = clamp_ui_zoom(prefs.ui_zoom);
    prefs.sidebar_width = prefs.sidebar_width.clamp(220, 420);
    prefs
}

pub fn save_preferences(data_dir: &Path, prefs: &AppPreferences) -> Result<AppPreferences, String> {
    let mut clean = prefs.clone();
    clean.ui_zoom = clamp_ui_zoom(clean.ui_zoom);
    clean.sidebar_width = clean.sidebar_width.clamp(220, 420);
    save_json_file(&preferences_file_path(data_dir), &clean)?;
    Ok(clean)
}

pub fn load_settings(data_dir: &Path) -> Result<Option<AppSettings>, String> {
    load_json_file(&settings_file_path(data_dir))
}

pub fn save_settings(data_dir: &Path, settings: &AppSettings) -> Result<(), String> {
    save_json_file(&settings_file_path(data_dir), settings)
}

pub fn load_user_session(data_dir: &Path) -> Result<Option<StoredUserSession>, String> {
    load_json_file(&session_file_path(data_dir))
}

pub fn save_user_session(data_dir: &Path, session: &StoredUserSession) -> Result<(), String> {
    save_json_file(&session_file_path(data_dir), session)
}

pub fn clear_user_session(data_dir: &Path) -> Result<(), String> {
    let path = session_file_path(data_dir);
    if path.exists() {
        fs::remove_file(&path).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn load_raw_tasks(data_dir: &Path) -> Result<Vec<SyncTask>, String> {
    Ok(load_json_file::<Vec<SyncTask>>(&tasks_file_path(data_dir))?.unwrap_or_default())
}

pub fn save_raw_tasks(data_dir: &Path, tasks: &[SyncTask]) -> Result<(), String> {
    save_json_file(&tasks_file_path(data_dir), &tasks)
}

// === Manifest 与版本号对齐（100% 兼容同步目录内的 .feishu-sync-manifest.json） ===

pub fn manifest_path(sync_root: &Path) -> PathBuf {
    sync_root.join(".feishu-sync-manifest.json")
}

pub fn load_manifest(sync_root: &Path) -> Result<SyncManifest, String> {
    let path = manifest_path(sync_root);
    if !path.exists() {
        return Ok(SyncManifest::default());
    }
    let content = fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(content.trim_start_matches('\u{feff}')).map_err(|err| err.to_string())
}

pub fn save_manifest(sync_root: &Path, manifest: &SyncManifest) -> Result<(), String> {
    fs::create_dir_all(sync_root).map_err(|err| err.to_string())?;
    let path = manifest_path(sync_root);
    let content = serde_json::to_string_pretty(manifest).map_err(|err| err.to_string())?;
    atomic_write_utf8(&path, &content)
}

pub fn upsert_manifest_record(manifest: &mut SyncManifest, record: ManifestRecord) {
    if let Some(existing) = manifest
        .records
        .iter_mut()
        .find(|existing| existing.document_id == record.document_id)
    {
        *existing = record;
        return;
    }
    manifest.records.push(record);
}

pub fn remove_manifest_records(manifest: &mut SyncManifest, document_ids: &[String]) {
    let id_set: HashSet<&str> = document_ids.iter().map(|s| s.as_str()).collect();
    manifest
        .records
        .retain(|r| !id_set.contains(r.document_id.as_str()));
}

fn looks_like_version_timestamp(version: &str) -> bool {
    let trimmed = version.trim();
    (trimmed.len() == 10 || trimmed.len() == 13) && trimmed.chars().all(|ch| ch.is_ascii_digit())
}

fn compare_feishu_versions(local: &str, remote: &str) -> Ordering {
    let local = local.trim();
    let remote = remote.trim();

    let local_is_numeric = !local.is_empty() && local.chars().all(|ch| ch.is_ascii_digit());
    let remote_is_numeric = !remote.is_empty() && remote.chars().all(|ch| ch.is_ascii_digit());

    if local_is_numeric && remote_is_numeric {
        return local
            .len()
            .cmp(&remote.len())
            .then_with(|| local.cmp(remote));
    }

    local.cmp(remote)
}

fn should_align_local_version(freshness: &DocumentFreshnessResult, force: bool) -> bool {
    if freshness.status == "error" || freshness.error.is_some() {
        return false;
    }

    if force {
        return freshness.local_version.trim() != freshness.remote_version.trim()
            || freshness.local_update_time.trim() != freshness.remote_update_time.trim();
    }

    let local = freshness.local_version.trim();
    let remote = freshness.remote_version.trim();

    if local.is_empty() && !remote.is_empty() {
        return true;
    }
    if !local.is_empty() && remote.is_empty() {
        return true;
    }
    if !local.is_empty() && !remote.is_empty() {
        if looks_like_version_timestamp(local) && !looks_like_version_timestamp(remote) {
            return true;
        }
        return compare_feishu_versions(local, remote) == Ordering::Less;
    }

    false
}

fn aligned_freshness_result(
    freshness: &DocumentFreshnessResult,
    force: bool,
) -> DocumentFreshnessResult {
    if !should_align_local_version(freshness, force) {
        return freshness.clone();
    }

    let mut aligned = freshness.clone();
    aligned.status = "current".into();
    aligned.local_version = aligned.remote_version.clone();
    aligned.local_update_time = aligned.remote_update_time.clone();
    aligned.error = None;
    aligned
}

pub fn align_manifest_versions(
    sync_root: &Path,
    metadata: &HashMap<String, DocumentFreshnessResult>,
    force: bool,
) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
    if metadata.is_empty() {
        return Ok(HashMap::new());
    }

    let mut manifest = load_manifest(sync_root)?;
    let mut aligned_metadata = metadata.clone();
    let mut changed = false;

    for record in manifest.records.iter_mut() {
        let Some(freshness) = aligned_metadata.get_mut(&record.document_id) else {
            continue;
        };

        if !should_align_local_version(freshness, force) {
            continue;
        }

        let aligned = aligned_freshness_result(freshness, force);
        record.version = aligned.local_version.clone();
        record.update_time = aligned.local_update_time.clone();
        *freshness = aligned;
        changed = true;
    }

    if changed {
        save_manifest(sync_root, &manifest)?;
    }

    Ok(aligned_metadata)
}

// === 新鲜度元数据 SQLite（100% 兼容 .freshness-metadata.db） ===

pub fn freshness_db_path(sync_root: &Path) -> PathBuf {
    sync_root.join(".freshness-metadata.db")
}

fn init_freshness_db(conn: &Connection) -> Result<(), String> {
    conn.execute(
        "CREATE TABLE IF NOT EXISTS freshness_metadata (
            document_id TEXT PRIMARY KEY,
            status TEXT NOT NULL,
            local_version TEXT NOT NULL,
            remote_version TEXT NOT NULL,
            local_update_time TEXT NOT NULL,
            remote_update_time TEXT NOT NULL,
            last_checked_at TEXT NOT NULL,
            error_message TEXT
        )",
        [],
    )
    .map_err(|e| format!("Failed to create freshness_metadata table: {e}"))?;
    Ok(())
}

pub fn load_all_freshness_metadata(
    sync_root: &Path,
) -> Result<HashMap<String, DocumentFreshnessResult>, String> {
    let db_path = freshness_db_path(sync_root);
    if !db_path.exists() {
        return Ok(HashMap::new());
    }

    let conn = Connection::open(&db_path)
        .map_err(|e| format!("Failed to open freshness database: {e}"))?;
    let mut stmt = conn
        .prepare(
            "SELECT document_id, status, local_version, remote_version,
                    local_update_time, remote_update_time, last_checked_at, error_message
             FROM freshness_metadata",
        )
        .map_err(|e| format!("Failed to prepare statement: {e}"))?;

    let rows = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                DocumentFreshnessResult {
                    status: row.get(1)?,
                    local_version: row.get(2)?,
                    remote_version: row.get(3)?,
                    local_update_time: row.get(4)?,
                    remote_update_time: row.get(5)?,
                    error: row.get::<_, Option<String>>(7)?,
                },
            ))
        })
        .map_err(|e| format!("Failed to query freshness metadata: {e}"))?;

    let mut result = HashMap::new();
    for row in rows {
        let (document_id, freshness) = row.map_err(|e| format!("Failed to read row: {e}"))?;
        result.insert(document_id, freshness);
    }
    Ok(result)
}

pub fn save_freshness_metadata(
    sync_root: &Path,
    metadata: &HashMap<String, DocumentFreshnessResult>,
) -> Result<(), String> {
    if metadata.is_empty() {
        return Ok(());
    }

    let db_path = freshness_db_path(sync_root);
    fs::create_dir_all(sync_root).map_err(|e| format!("Failed to create sync root: {e}"))?;
    let conn = Connection::open(&db_path)
        .map_err(|e| format!("Failed to open freshness database: {e}"))?;
    init_freshness_db(&conn)?;

    let last_checked_at = chrono::Utc::now().to_rfc3339();
    for (document_id, freshness) in metadata {
        conn.execute(
            "INSERT OR REPLACE INTO freshness_metadata
             (document_id, status, local_version, remote_version,
              local_update_time, remote_update_time, last_checked_at, error_message)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                document_id,
                freshness.status,
                freshness.local_version,
                freshness.remote_version,
                freshness.local_update_time,
                freshness.remote_update_time,
                last_checked_at,
                freshness.error,
            ],
        )
        .map_err(|e| format!("Failed to save freshness metadata: {e}"))?;
    }
    Ok(())
}

pub fn clear_freshness_metadata(sync_root: &Path, document_ids: &[String]) -> Result<(), String> {
    if document_ids.is_empty() {
        return Ok(());
    }
    let db_path = freshness_db_path(sync_root);
    if !db_path.exists() {
        return Ok(());
    }

    let conn = Connection::open(&db_path)
        .map_err(|e| format!("Failed to open freshness database: {e}"))?;
    for document_id in document_ids {
        conn.execute(
            "DELETE FROM freshness_metadata WHERE document_id = ?1",
            params![document_id],
        )
        .map_err(|e| format!("Failed to delete freshness metadata: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ThemeMode;

    fn sample_record(version: &str, update_time: &str) -> ManifestRecord {
        ManifestRecord {
            document_id: "doc-1".into(),
            space_id: "kb-eng".into(),
            space_name: "研发知识库".into(),
            node_token: "node-doc-1".into(),
            title: "Doc".into(),
            version: version.into(),
            update_time: update_time.into(),
            source_path: "研发知识库/Doc".into(),
            path_segments: vec!["Doc".into()],
            output_path: "a.md".into(),
            content_hash: "hash".into(),
            source_signature: "sig".into(),
            status: "success".into(),
            image_assets: vec![],
            last_synced_at: "now".into(),
        }
    }

    #[test]
    fn saves_and_loads_manifest() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut manifest = SyncManifest::default();
        upsert_manifest_record(&mut manifest, sample_record("v1", "t1"));

        save_manifest(dir.path(), &manifest).expect("save manifest");
        let loaded = load_manifest(dir.path()).expect("load manifest");
        assert_eq!(loaded.records.len(), 1);
    }

    #[test]
    fn aligns_manifest_version_when_remote_is_newer() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut manifest = SyncManifest::default();
        upsert_manifest_record(&mut manifest, sample_record("100", "t1"));
        save_manifest(dir.path(), &manifest).expect("save manifest");

        let metadata = HashMap::from([(
            "doc-1".to_string(),
            DocumentFreshnessResult {
                status: "updated".into(),
                local_version: "100".into(),
                remote_version: "101".into(),
                local_update_time: "t1".into(),
                remote_update_time: "t2".into(),
                error: None,
            },
        )]);

        let aligned =
            align_manifest_versions(dir.path(), &metadata, false).expect("align manifest");
        let loaded = load_manifest(dir.path()).expect("load manifest");
        assert_eq!(loaded.records[0].version, "101");
        assert_eq!(loaded.records[0].update_time, "t2");
        assert_eq!(aligned["doc-1"].status, "current");
    }

    #[test]
    fn keeps_local_version_when_normal_refresh_sees_older_remote() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut manifest = SyncManifest::default();
        upsert_manifest_record(&mut manifest, sample_record("101", "t2"));
        save_manifest(dir.path(), &manifest).expect("save manifest");

        let metadata = HashMap::from([(
            "doc-1".to_string(),
            DocumentFreshnessResult {
                status: "updated".into(),
                local_version: "101".into(),
                remote_version: "100".into(),
                local_update_time: "t2".into(),
                remote_update_time: "t1".into(),
                error: None,
            },
        )]);

        let aligned =
            align_manifest_versions(dir.path(), &metadata, false).expect("align manifest");
        let loaded = load_manifest(dir.path()).expect("load manifest");
        assert_eq!(loaded.records[0].version, "101");
        assert_eq!(aligned["doc-1"].status, "updated");
    }

    #[test]
    fn aligns_manifest_version_when_local_version_looks_like_timestamp() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut manifest = SyncManifest::default();
        upsert_manifest_record(&mut manifest, sample_record("1773111360", "1773111360"));
        save_manifest(dir.path(), &manifest).expect("save manifest");

        let metadata = HashMap::from([(
            "doc-1".to_string(),
            DocumentFreshnessResult {
                status: "updated".into(),
                local_version: "1773111360".into(),
                remote_version: "100".into(),
                local_update_time: "1773111360".into(),
                remote_update_time: "t1".into(),
                error: None,
            },
        )]);

        let aligned =
            align_manifest_versions(dir.path(), &metadata, false).expect("align manifest");
        let loaded = load_manifest(dir.path()).expect("load manifest");
        assert_eq!(loaded.records[0].version, "100");
        assert_eq!(aligned["doc-1"].status, "current");
    }

    #[test]
    fn force_aligns_manifest_version_even_when_remote_is_older() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut manifest = SyncManifest::default();
        upsert_manifest_record(&mut manifest, sample_record("101", "t2"));
        save_manifest(dir.path(), &manifest).expect("save manifest");

        let metadata = HashMap::from([(
            "doc-1".to_string(),
            DocumentFreshnessResult {
                status: "updated".into(),
                local_version: "101".into(),
                remote_version: "100".into(),
                local_update_time: "t2".into(),
                remote_update_time: "t1".into(),
                error: None,
            },
        )]);

        let aligned =
            align_manifest_versions(dir.path(), &metadata, true).expect("align manifest");
        let loaded = load_manifest(dir.path()).expect("load manifest");
        assert_eq!(loaded.records[0].version, "100");
        assert_eq!(aligned["doc-1"].status, "current");
    }

    #[test]
    fn migrates_legacy_files_without_overwriting_existing() {
        let legacy = tempfile::tempdir().expect("legacy");
        let target = tempfile::tempdir().expect("target");
        fs::write(legacy.path().join("app-settings.json"), r#"{"appId":"old"}"#).unwrap();
        fs::write(legacy.path().join("auth-session.json"), r#"{"accessToken":"tok"}"#).unwrap();
        fs::write(target.path().join("app-settings.json"), r#"{"appId":"new"}"#).unwrap();

        let migrated = migrate_legacy_files_from(legacy.path(), target.path());
        assert!(migrated);
        // Existing target settings untouched, missing session copied, legacy intact
        assert!(fs::read_to_string(target.path().join("app-settings.json"))
            .unwrap()
            .contains("new"));
        assert!(target.path().join("auth-session.json").is_file());
        assert!(legacy.path().join("auth-session.json").is_file());
    }

    #[test]
    fn saves_and_clamps_preferences() {
        let dir = tempfile::tempdir().expect("tempdir");
        let saved = save_preferences(
            dir.path(),
            &AppPreferences {
                theme: ThemeMode::WarmBeige,
                ui_zoom: 2.25,
                sidebar_width: 900,
                ..AppPreferences::default()
            },
        )
        .expect("save prefs");
        assert_eq!(saved.theme, ThemeMode::WarmBeige);
        assert_eq!(saved.ui_zoom, 1.5);
        assert_eq!(saved.sidebar_width, 420);

        let loaded = load_preferences(dir.path());
        assert_eq!(loaded, saved);
    }

    #[test]
    fn freshness_sqlite_roundtrip_and_clear() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut map = HashMap::new();
        map.insert(
            "doc-a".to_string(),
            DocumentFreshnessResult {
                status: "updated".into(),
                local_version: "1".into(),
                remote_version: "2".into(),
                local_update_time: "t1".into(),
                remote_update_time: "t2".into(),
                error: None,
            },
        );
        save_freshness_metadata(dir.path(), &map).expect("save freshness");
        let loaded = load_all_freshness_metadata(dir.path()).expect("load freshness");
        assert_eq!(loaded.get("doc-a").unwrap().remote_version, "2");

        clear_freshness_metadata(dir.path(), &["doc-a".into()]).expect("clear freshness");
        let after = load_all_freshness_metadata(dir.path()).expect("load after");
        assert!(after.is_empty());
    }
}
