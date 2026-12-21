import { useEffect, useRef, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  CheckCircle2,
  CircleAlert,
  RefreshCw,
  Download,
  Upload,
  LoaderCircle,
  FolderOpen,
} from "lucide-react";
import { desktop } from "../api";
import { ConfigSync } from "./ConfigSync";
import { translator } from "../i18n";
import type { Config, Diagnostics, Settings, Snapshot } from "../types";
export function SettingsPage({
  snapshot,
  diagnostics,
  busy,
  onSave,
  onInspect,
  onExport,
  onImport,
  onReload,
  onError,
  onDirty,
}: {
  snapshot: Snapshot;
  diagnostics: Diagnostics | null;
  busy: boolean;
  onSave: (c: Config) => Promise<boolean>;
  onInspect: () => void;
  onExport: () => void;
  onImport: () => void;
  onReload: () => void;
  onError: (e: unknown) => void;
  onDirty: (v: boolean) => void;
}) {
  const config = snapshot.config;
  const [draft, setDraft] = useState(config.settings);
  const baseline = useRef(config.settings);
  const [stale, setStale] = useState(false);
  const t = translator(config.settings.language);
  const dirty = JSON.stringify(draft) !== JSON.stringify(config.settings);
  useEffect(() => {
    if (JSON.stringify(config.settings) === JSON.stringify(baseline.current))
      return;
    if (
      JSON.stringify(draft) !== JSON.stringify(baseline.current) &&
      JSON.stringify(draft) !== JSON.stringify(config.settings)
    ) {
      setStale(true);
      return;
    }
    baseline.current = config.settings;
    setDraft(config.settings);
    setStale(false);
  }, [config.settings]);
  useEffect(() => {
    onDirty(dirty);
    return () => onDirty(false);
  }, [dirty, onDirty]);
  function change(patch: Partial<Settings>) {
    setDraft((s) => ({ ...s, ...patch }));
  }
  async function browse() {
    if (!desktop) return onError({ code: "preview" });
    try {
      const p = await open({ multiple: false, directory: false });
      if (typeof p === "string") change({ codePath: p });
    } catch (e) {
      onError(e);
    }
  }
  async function browseBrowser() {
    if (!desktop) return onError({ code: "preview" });
    try {
      const p = await open({ multiple: false, directory: false });
      if (typeof p === "string") change({ browserPath: p });
    } catch (e) {
      onError(e);
    }
  }
  return (
    <div className="settings-page">
      <header className="page-heading">
        <div>
          <h1>{t("settings")}</h1>
          <p>{t("privacy")}</p>
        </div>
        <button
          className="primary"
          disabled={!dirty || busy || snapshot.readOnly || stale}
          onClick={() => void onSave({ ...config, settings: draft })}
        >
          {busy && <LoaderCircle size={16} className="spin" />}
          {t(busy ? "saving" : "save")}
        </button>
      </header>
      {stale && (
        <div role="alert">
          <p>
            {config.settings.language === "zh"
              ? "设置已同步更新。草稿已保留，请重新加载后继续编辑。"
              : "Settings changed during sync. Your draft is preserved; reload before editing again."}
          </p>
          <button
            onClick={() => {
              baseline.current = config.settings;
              setDraft(config.settings);
              setStale(false);
            }}
          >
            {config.settings.language === "zh"
              ? "放弃草稿并重新加载"
              : "Discard draft and reload"}
          </button>
        </div>
      )}
      <section className="settings-section">
        <div>
          <h2>{t("general")}</h2>
        </div>
        <div className="settings-fields two-fields">
          <label>
            {t("language")}
            <select
              value={draft.language}
              onChange={(e) =>
                change({ language: e.target.value as Settings["language"] })
              }
            >
              <option value="en">English</option>
              <option value="zh">简体中文</option>
            </select>
          </label>
          <label>
            {t("appearance")}
            <select
              value={draft.theme}
              onChange={(e) =>
                change({ theme: e.target.value as Settings["theme"] })
              }
            >
              <option value="system">{t("system")}</option>
              <option value="light">{t("light")}</option>
              <option value="dark">{t("dark")}</option>
            </select>
          </label>
        </div>
      </section>
      <section className="settings-section">
        <div>
          <h2>{t("lifecycle")}</h2>
        </div>
        <div className="settings-fields">
          <label className="check-label">
            <input
              type="checkbox"
              checked={draft.closeToTray}
              onChange={(e) => change({ closeToTray: e.target.checked })}
            />
            {t("closeToTray")}
          </label>
          <label className="check-label">
            <input
              type="checkbox"
              checked={draft.autostart}
              onChange={(e) => change({ autostart: e.target.checked })}
            />
            {t("autostart")}
          </label>
        </div>
      </section>
      <section className="settings-section">
        <div>
          <h2>{t("shortcuts")}</h2>
          <p className="help">{t("shortcutHint")}</p>
        </div>
        <div className="settings-fields">
          <label>
            {t("mainShortcut")}
            <input
              spellCheck={false}
              maxLength={100}
              value={draft.mainShortcut}
              onChange={(e) => change({ mainShortcut: e.target.value })}
            />
          </label>
          <div className="local-shortcuts">
            <h3>{t("appShortcuts")}</h3>
            <p>
              <kbd>Ctrl / ⌘ + F</kbd>
              <span>{t("searchAll")}</span>
            </p>
            <p>
              <kbd>Ctrl / ⌘ + P</kbd>
              <span>{t("quickMenu")}</span>
            </p>
            <p>
              <kbd>Ctrl / ⌘ + I</kbd>
              <span>{t("aiAssistant")}</span>
            </p>
            <p>
              <kbd>Ctrl / ⌘ + N</kbd>
              <span>{t("addWorkspace")}</span>
            </p>
          </div>
        </div>
      </section>
      <section className="settings-section">
        <div>
          <h2>{t("codeIntegration")}</h2>
          <p className="help">{t("codePathHint")}</p>
        </div>
        <div className="settings-fields">
          <label>
            {t("codePath")}
            <div className="input-button">
              <input
                className="path-input"
                value={draft.codePath}
                onChange={(e) => change({ codePath: e.target.value })}
              />
              <button
                className="icon-button"
                aria-label={t("browseExecutable")}
                title={t("browseExecutable")}
                onClick={() => void browse()}
              >
                <FolderOpen size={20} />
              </button>
            </div>
          </label>
          <button className="secondary fit" onClick={onInspect} disabled={busy}>
            <RefreshCw size={16} />
            {t("detect")}
          </button>
          {diagnostics && (
            <div className="diagnostics">
              <div className="detection-title">
                {diagnostics.executable ? (
                  <CheckCircle2 size={18} />
                ) : (
                  <CircleAlert size={18} />
                )}
                <strong>
                  {t(diagnostics.executable ? "detected" : "notDetected")}
                </strong>
              </div>
              {diagnostics.executable && <code>{diagnostics.executable}</code>}
              <p className="help">
                {t(
                  diagnostics.activation === "windows"
                    ? "activationWindows"
                    : diagnostics.activation === "macos"
                      ? "activationMacos"
                      : "activationLinux",
                )}
              </p>
              <h3>
                {t("instances")} ({diagnostics.instances.length})
              </h3>
              {diagnostics.instances.length ? (
                <ul>
                  {diagnostics.instances.map((i, index) => (
                    <li key={`${i.pid}-${index}`}>
                      <span>{i.title || `PID ${i.pid}`}</span>
                      <small>{i.targets.join(", ")}</small>
                    </li>
                  ))}
                </ul>
              ) : (
                <p className="help">{t("noInstances")}</p>
              )}
            </div>
          )}
        </div>
      </section>
      <section className="settings-section">
        <div>
          <h2>{t("browserIntegration")}</h2>
          <p className="help">{t("browserPathHint")}</p>
        </div>
        <div className="settings-fields">
          <label>
            {t("browserPath")}
            <div className="input-button">
              <input
                className="path-input"
                value={draft.browserPath ?? ""}
                onChange={(e) => change({ browserPath: e.target.value })}
              />
              <button
                className="icon-button"
                aria-label={t("browseExecutable")}
                title={t("browseExecutable")}
                onClick={() => void browseBrowser()}
              >
                <FolderOpen size={20} />
              </button>
            </div>
          </label>
        </div>
      </section>
      <section className="settings-section">
        <div>
          <h2>{t("data")}</h2>
          <p className="help">{t("dataHint")}</p>
        </div>
        <div className="settings-fields">
          <label>
            {t("configLocation")}
            <code className="config-path">{snapshot.configPath}</code>
          </label>
          <div className="button-row">
            <button className="secondary" disabled={busy} onClick={onExport}>
              <Download size={16} />
              {t("export")}
            </button>
            <button
              className="secondary"
              disabled={busy || snapshot.readOnly}
              onClick={onImport}
            >
              <Upload size={16} />
              {t("import")}
            </button>
            <button className="secondary" disabled={busy} onClick={onReload}>
              <RefreshCw size={16} />
              {t("reload")}
            </button>
          </div>
        </div>
      </section>
      <ConfigSync language={config.settings.language} />
      <p className="settings-about">{t("about")}</p>
    </div>
  );
}
