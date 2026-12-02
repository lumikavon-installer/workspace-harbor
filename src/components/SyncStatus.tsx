import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RefreshCw } from "lucide-react";
import { desktop } from "../api";

interface Status {
  registered: boolean;
  enabled: boolean;
  running: boolean;
  last_synced_at: string | null;
  error_code: string | null;
}

export function SyncStatus({
  language,
  onOpen,
}: {
  language: string;
  onOpen: () => void;
}) {
  const [status, setStatus] = useState<Status | null>(null);
  const [available, setAvailable] = useState<boolean | null>(null);
  const zh = language.startsWith("zh");
  useEffect(() => {
    if (!desktop) return;
    let active = true;
    const refresh = async () => {
      try {
        const next = await invoke<Status>("config_sync", { action: "status" });
        if (active) {
          setStatus(next);
          setAvailable(true);
        }
      } catch {
        if (active) {
          setStatus(null);
          setAvailable(false);
        }
      }
    };
    void refresh();
    const timer = window.setInterval(() => void refresh(), 10000);
    return () => {
      active = false;
      window.clearInterval(timer);
    };
  }, []);
  if (!desktop) return null;
  const text =
    available === null
      ? zh
        ? "正在检测同步"
        : "Checking sync"
      : !available
        ? zh
          ? "同步管理器未连接"
          : "Sync manager offline"
        : !status?.registered
          ? zh
            ? "等待注册"
            : "Waiting for registration"
          : !status.enabled
            ? zh
              ? "同步已关闭"
              : "Sync disabled"
            : status.running
              ? zh
                ? "同步中"
                : "Syncing"
              : status.error_code
                ? zh
                  ? "同步异常"
                  : "Sync error"
                : zh
                  ? "同步就绪"
                  : "Sync ready";
  return (
    <button
      onClick={onOpen}
      title={`AI Config Manager · ${text}${status?.last_synced_at ? ` · ${status.last_synced_at}` : ""}`}
    >
      <RefreshCw size={13} className={status?.running ? "spin" : ""} />
      <span>AI {text}</span>
    </button>
  );
}
