import { useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { desktop } from "../api";

interface Status {
  registered: boolean;
  enabled: boolean;
  auto_sync: boolean;
  manager_auto_sync: boolean;
  running: boolean;
  last_synced_at: string | null;
  error_code: string | null;
}
export function ConfigSync({ language }: { language: string }) {
  const zh = language.startsWith("zh");
  const [status, setStatus] = useState<Status>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const pending = useRef(false);
  async function run(action = "status", enabled?: boolean) {
    if (pending.current || !desktop) return;
    pending.current = true;
    setBusy(true);
    setError("");
    try {
      setStatus(await invoke<Status>("config_sync", { action, enabled }));
    } catch {
      setError(
        zh
          ? "同步不可用。请检查 AI Config Manager 后刷新状态。"
          : "Sync unavailable. Check AI Config Manager, then refresh status.",
      );
    } finally {
      pending.current = false;
      setBusy(false);
    }
  }
  useEffect(() => {
    void run();
    const timer = window.setInterval(() => void run(), 30000);
    return () => window.clearInterval(timer);
  }, []);
  return (
    <section className="settings-section" aria-label="AI Config Manager">
      <div>
        <h2>AI Config Manager</h2>
        <p>
          {zh
            ? "同步完整工作区配置。自动同步由管理器的计划控制。"
            : "Sync the complete workspace configuration. Automatic sync follows the manager schedule."}
        </p>
      </div>
      <div className="settings-fields">
        <p role="status">
          {!desktop
            ? zh
              ? "请使用桌面应用"
              : "Open the desktop app"
            : status?.registered
              ? zh
                ? "已注册"
                : "Registered"
              : zh
                ? "等待注册"
                : "Waiting for registration"}
        </p>
        {(error || status?.error_code) && (
          <p role="alert">
            {error ||
              `${zh ? "同步错误" : "Sync error"}: ${status?.error_code}`}
          </p>
        )}
        <label className="check-label">
          <input
            type="checkbox"
            checked={status?.enabled ?? false}
            disabled={busy || !status?.registered}
            onChange={(e) => void run("enabled", e.target.checked)}
          />
          {zh ? "参与配置同步" : "Participate in configuration sync"}
        </label>
        <label className="check-label">
          <input
            type="checkbox"
            checked={status?.auto_sync ?? false}
            disabled={busy || !status?.registered}
            onChange={(e) => void run("automatic", e.target.checked)}
          />
          {zh ? "允许此应用自动同步" : "Allow automatic sync for this app"}
        </label>
        {status?.auto_sync && !status.manager_auto_sync && (
          <p>
            {zh
              ? "管理器尚未启用自动计划。"
              : "The manager's automatic schedule is currently off."}
          </p>
        )}
        <p>
          {zh ? "最近同步" : "Last sync"}: {status?.last_synced_at ?? "—"}
        </p>
        <div className="button-row">
          <button
            disabled={busy || !status?.enabled || status.running}
            onClick={() => void run("now")}
          >
            {zh ? "立即同步" : "Sync now"}
          </button>
          <button disabled={busy || !desktop} onClick={() => void run()}>
            {zh ? "刷新状态" : "Refresh status"}
          </button>
        </div>
      </div>
    </section>
  );
}
