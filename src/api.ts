import { invoke, isTauri } from "@tauri-apps/api/core";
import type {
  AiReply,
  AiStatus,
  ChatMessage,
  Config,
  Diagnostics,
  Snapshot,
} from "./types";
import { emptyConfig } from "./library";
export const desktop = isTauri();
function previewSnapshot(): Snapshot {
  let config = emptyConfig();
  try {
    const stored = localStorage.getItem("harbor-preview");
    if (stored) {
      config = JSON.parse(stored);
      if (config.schemaVersion < 3) {
        config = {
          ...config,
          schemaVersion: 3,
          workspaces: config.workspaces.map((w) => ({
            ...w,
            status: w.status ?? "development",
            openCount: w.openCount ?? 0,
          })),
          settings: {
            ...config.settings,
            browserPath: config.settings.browserPath ?? "",
          },
        };
      }
      config.workspaces = config.workspaces.map((w) => ({
        ...w,
        openCount: w.openCount ?? 0,
      }));
      config.settings = {
        ...config.settings,
        browserPath: config.settings.browserPath ?? "",
      };
    }
  } catch {
    /* Preview storage may be unavailable; never affects native data. */
  }
  return {
    config,
    warnings: [],
    configPath: "Browser preview",
    readOnly: false,
  };
}
export const api = {
  load: (): Promise<Snapshot> =>
    desktop ? invoke("load_config") : Promise.resolve(previewSnapshot()),
  save: (config: Config): Promise<Snapshot> => {
    if (desktop) return invoke("save_config", { config });
    const next = { ...config, revision: config.revision + 1 };
    localStorage.setItem("harbor-preview", JSON.stringify(next));
    return Promise.resolve({ ...previewSnapshot(), config: next });
  },
  reload: (): Promise<Snapshot> =>
    desktop ? invoke("reload_config") : Promise.resolve(previewSnapshot()),
  inspect: (): Promise<Diagnostics> =>
    desktop
      ? invoke("inspect_code")
      : Promise.resolve({
          executable: null,
          instances: [],
          platform: "browser",
          activation: "browser",
        }),
  open: (id: string): Promise<{ outcome: string; config: Config }> =>
    desktop
      ? invoke("open_workspace", { id })
      : Promise.reject({ code: "preview", detail: "" }),
  openTerminal: (id: string): Promise<void> =>
    desktop
      ? invoke("open_terminal", { id })
      : Promise.reject({ code: "preview", detail: "" }),
  windowControl: (action: string): Promise<boolean> =>
    desktop ? invoke("window_control", { action }) : Promise.resolve(false),
  aiStatus: (): Promise<AiStatus> =>
    desktop
      ? invoke("ai_status")
      : Promise.resolve({
          ready: false,
          model: null,
          baseUrl: null,
          error: { code: "preview", detail: "" },
          configPath: "Browser preview",
        }),
  aiChat: (
    messages: ChatMessage[],
    pageTitle: string,
    language: string,
  ): Promise<AiReply> =>
    desktop
      ? invoke("ai_chat", { messages, pageTitle, language })
      : Promise.reject({ code: "preview", detail: "" }),
  export: (path: string): Promise<void> => invoke("export_config", { path }),
  import: (path: string): Promise<Snapshot> =>
    invoke("import_config", { path }),
  hide: (): Promise<void> => invoke("hide_window"),
  takeSearch: (): Promise<boolean> =>
    desktop ? invoke("consume_search_request") : Promise.resolve(false),
};
