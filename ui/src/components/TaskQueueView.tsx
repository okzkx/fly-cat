import React, { useState } from "react";
import type { SyncTask } from "@/types/models";
import {
  IconChevronDown,
  IconChevronRight,
  IconExternal,
  IconRefresh,
  IconSync,
  IconTrash
} from "@/components/Icons";
import {
  getFriendlyFailureSummary,
  parsePermissionFailure
} from "@/utils/syncFailurePresentation";

interface TaskQueueViewProps {
  tasks: SyncTask[];
  onStartTask: (taskId: string) => void;
  onRetryTask: (taskId: string) => void;
  onResumePending: () => void;
  onDeleteTask: (taskId: string) => void;
  onClearAllTasks: () => void;
  onBackToKnowledge: () => void;
  onOpenExternalUrl: (url: string) => void;
}

function statusMeta(task: SyncTask): { label: string; cls: string } {
  if (task.lifecycleState === "discovering") {
    return { label: "发现文档中", cls: "fds-badge-info" };
  }
  switch (task.status) {
    case "pending":
      return { label: "等待中", cls: "fds-badge-muted" };
    case "syncing":
      return { label: "同步中", cls: "fds-badge-info" };
    case "completed":
      return { label: "已完成", cls: "fds-badge-ok" };
    case "partial-failed":
      return { label: "部分失败", cls: "fds-badge-danger" };
    case "paused":
      return { label: "已暂停", cls: "fds-badge-warn" };
    default:
      return { label: task.status, cls: "fds-badge-muted" };
  }
}

export const TaskQueueView: React.FC<TaskQueueViewProps> = ({
  tasks,
  onStartTask,
  onRetryTask,
  onResumePending,
  onDeleteTask,
  onClearAllTasks,
  onBackToKnowledge,
  onOpenExternalUrl
}) => {
  const [expandedTaskIds, setExpandedTaskIds] = useState<Set<string>>(() => new Set());

  const pendingCount = tasks.filter((t) => t.status === "pending").length;

  const toggleExpand = (id: string) => {
    setExpandedTaskIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  return (
    <div className="fds-main">
      <div className="fds-subbar">
        <div className="fds-subbar-group">
          <span style={{ fontWeight: 650, fontSize: 13 }}>同步任务队列（{tasks.length}）</span>
          {pendingCount > 0 && (
            <span className="fds-badge fds-badge-info">{pendingCount} 个等待执行</span>
          )}
        </div>

        <div className="fds-subbar-group">
          <button type="button" className="fds-btn" onClick={onBackToKnowledge}>
            返回知识库同步
          </button>
          <button
            type="button"
            className="fds-btn fds-btn-soft"
            disabled={pendingCount === 0}
            onClick={onResumePending}
          >
            <IconSync size={13} />
            <span>开始等待任务</span>
          </button>
          <button
            type="button"
            className="fds-btn fds-btn-danger"
            disabled={tasks.length === 0}
            onClick={onClearAllTasks}
          >
            <IconTrash size={13} />
            <span>清空所有任务</span>
          </button>
        </div>
      </div>

      <div className="fds-scroll-col fds-tasks-wrap">
        {tasks.length === 0 ? (
          <div className="fds-card" style={{ flex: 1 }}>
            <div className="fds-empty">
              <IconSync size={26} />
              <div style={{ fontSize: 13, color: "var(--fg-secondary)", fontWeight: 500 }}>
                当前还没有同步任务记录
              </div>
              <div style={{ fontSize: 12 }}>
                前往「知识库同步」勾选文档或直接点击「开始同步」即可创建并自动执行同步任务。
              </div>
              <button
                type="button"
                className="fds-btn fds-btn-primary"
                style={{ marginTop: 6 }}
                onClick={onBackToKnowledge}
              >
                前往知识库同步
              </button>
            </div>
          </div>
        ) : (
          tasks.map((task) => {
            const st = statusMeta(task);
            const expanded = expandedTaskIds.has(task.id);
            const permFailure = task.errors
              .map((err) => parsePermissionFailure(err.message))
              .find(Boolean);
            const friendlyFailure = task.failureSummary
              ? getFriendlyFailureSummary(
                  task.failureSummary.category,
                  task.failureSummary.message
                )
              : null;

            return (
              <article key={task.id} className="fds-card fds-task-card">
                <div
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    gap: 10,
                    flexWrap: "wrap"
                  }}
                >
                  <div style={{ display: "flex", alignItems: "center", gap: 8, minWidth: 0 }}>
                    <button
                      type="button"
                      className="fds-icon-btn"
                      style={{ height: 24, minWidth: 24, padding: 0 }}
                      aria-label={expanded ? "收起任务详情" : "展开任务详情"}
                      onClick={() => toggleExpand(task.id)}
                    >
                      {expanded ? <IconChevronDown /> : <IconChevronRight />}
                    </button>
                    <span style={{ fontWeight: 600, fontSize: 13 }}>{task.name}</span>
                    <span className={`fds-badge ${st.cls}`}>{st.label}</span>
                    {task.selectionSummary && (
                      <span
                        className="fds-badge fds-badge-muted"
                        title={task.selectionSummary.displayPath}
                      >
                        {task.selectionSummary.displayPath}
                      </span>
                    )}
                  </div>

                  <div className="fds-subbar-group" style={{ gap: 6 }}>
                    {task.status === "pending" && (
                      <button
                        type="button"
                        className="fds-btn fds-btn-soft"
                        onClick={() => onStartTask(task.id)}
                      >
                        <IconSync size={12} />
                        <span>立即开始</span>
                      </button>
                    )}
                    {(task.status === "partial-failed" || task.status === "paused") && (
                      <button
                        type="button"
                        className="fds-btn fds-btn-soft"
                        onClick={() => onRetryTask(task.id)}
                      >
                        <IconRefresh size={12} />
                        <span>重试</span>
                      </button>
                    )}
                    <button
                      type="button"
                      className="fds-icon-btn"
                      title="删除任务记录"
                      aria-label={`删除 ${task.name}`}
                      onClick={() => onDeleteTask(task.id)}
                    >
                      <IconTrash size={13} />
                    </button>
                  </div>
                </div>

                <div className="fds-progress-track" role="progressbar" aria-valuenow={task.progress} aria-valuemin={0} aria-valuemax={100}>
                  <div
                    className={`fds-progress-fill${
                      task.status === "completed"
                        ? " is-ok"
                        : task.status === "partial-failed"
                          ? " is-warn"
                          : ""
                    }`}
                    style={{ width: `${Math.min(100, Math.max(0, task.progress))}%` }}
                  />
                </div>

                <div
                  className="mono"
                  style={{
                    display: "flex",
                    alignItems: "center",
                    justifyContent: "space-between",
                    fontSize: 11.5,
                    color: "var(--fg-muted)",
                    gap: 8,
                    flexWrap: "wrap"
                  }}
                >
                  <span>
                    进度 {task.progress}% · 已处理 {task.counters.processed}/{task.counters.total}
                    （成功 {task.counters.succeeded} · 跳过 {task.counters.skipped} · 失败{" "}
                    {task.counters.failed}）
                  </span>
                  <span>更新于 {task.updatedAt.slice(0, 19).replace("T", " ")}</span>
                </div>

                {friendlyFailure && (
                  <div className="fds-notice is-danger" style={{ fontSize: 12 }}>
                    <div>{friendlyFailure}</div>
                    {permFailure && (
                      <div style={{ marginTop: 6, display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
                        {permFailure.scopes.length > 0 && (
                          <span className="mono" style={{ fontSize: 11 }}>
                            缺失权限：{permFailure.scopes.join(", ")}
                          </span>
                        )}
                        {permFailure.applyUrl && (
                          <button
                            type="button"
                            className="fds-btn"
                            onClick={() => onOpenExternalUrl(permFailure.applyUrl!)}
                          >
                            <IconExternal size={12} />
                            <span>前往飞书开放平台开通权限</span>
                          </button>
                        )}
                      </div>
                    )}
                  </div>
                )}

                {expanded && (
                  <div
                    className="fds-notice"
                    style={{ fontSize: 12, display: "flex", flexDirection: "column", gap: 6 }}
                  >
                    {task.selectionSummary?.previewPaths?.length ? (
                      <div>
                        <strong>同步范围：</strong>
                        {task.selectionSummary.previewPaths.join("；")}
                      </div>
                    ) : null}
                    {task.errors.length === 0 ? (
                      <div style={{ color: "var(--fg-muted)" }}>无异常错误记录。</div>
                    ) : (
                      <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                        <strong>异常明细（前 6 条）：</strong>
                        {task.errors.slice(0, 6).map((err, i) => (
                          <div key={`${err.documentId}-${i}`} className="mono" style={{ fontSize: 11.5 }}>
                            [{err.category}] {err.title || err.documentId || "全局"}：{err.message}
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </article>
            );
          })
        )}
      </div>
    </div>
  );
};
