import { useEffect, useState } from "react";
import { api, desktop } from "../api";
import { translator } from "../i18n";
import { BrandMark } from "./BrandMark";

type WindowAction =
  "minimize" | "toggle_maximize" | "close" | "start_dragging" | "is_maximized";

export function TitleBar({
  appName,
  pageTitle,
  language,
}: {
  appName: string;
  pageTitle: string;
  language: "en" | "zh";
}) {
  const t = translator(language);
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!desktop) return;
    let active = true;
    const update = () => {
      void api
        .windowControl("is_maximized")
        .then((value) => active && setMaximized(value))
        .catch(() => {});
    };
    update();
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void import("@tauri-apps/api/window")
      .then(({ getCurrentWindow }) => getCurrentWindow().onResized(update))
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      active = false;
      cancelled = true;
      unlisten?.();
    };
  }, []);
  function control(action: WindowAction) {
    void api
      .windowControl(action)
      .then((value) => {
        if (action === "toggle_maximize") setMaximized(value);
      })
      .catch(() => {});
  }
  return (
    <header className="titlebar">
      <div
        className="titlebar-drag"
        onMouseDown={(e) => {
          if (e.button === 0 && e.detail === 1) control("start_dragging");
        }}
        onDoubleClick={() => control("toggle_maximize")}
      >
        <span className="titlebar-mark">
          <BrandMark size="sm" />
        </span>
        <strong>{appName}</strong>
        <span className="titlebar-page">{pageTitle}</span>
      </div>
      {desktop && (
        <div
          className="window-controls"
          role="group"
          aria-label={t("windowControls")}
        >
          <button
            type="button"
            aria-label={t("minimize")}
            title={t("minimize")}
            onClick={() => control("minimize")}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path d="M3 8h10" />
            </svg>
          </button>
          <button
            type="button"
            aria-label={maximized ? t("restore") : t("maximize")}
            title={maximized ? t("restore") : t("maximize")}
            onClick={() => control("toggle_maximize")}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true">
              {maximized ? (
                <path d="M5 5V3h8v8h-2M3 5h8v8H3z" />
              ) : (
                <path d="M3 3h10v10H3z" />
              )}
            </svg>
          </button>
          <button
            type="button"
            className="window-close"
            aria-label={t("closeWindow")}
            title={t("closeWindow")}
            onClick={() => control("close")}
          >
            <svg viewBox="0 0 16 16" aria-hidden="true">
              <path d="m3 3 10 10M13 3 3 13" />
            </svg>
          </button>
        </div>
      )}
    </header>
  );
}
