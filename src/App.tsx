import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { createPortal } from "react-dom";
import { open, save } from "@tauri-apps/plugin-dialog";
import {
  Anchor,
  Search,
  Plus,
  Folder,
  FolderTree,
  Clock3,
  Star,
  Settings,
  ChevronRight,
  ChevronDown,
  MoreHorizontal,
  Pencil,
  Trash2,
  ArrowUpRight,
  Globe,
  LoaderCircle,
  RefreshCw,
  X,
  CircleAlert,
  Check,
  PanelLeftClose,
  Copy,
  Wrench,
  Archive,
} from "lucide-react";
import { api, desktop } from "./api";
import { errorMessage, translator } from "./i18n";
import {
  descendants,
  groupPath,
  removeGroup,
  searchWorkspaces,
} from "./library";
import type {
  Config,
  Diagnostics,
  Group,
  Snapshot,
  Tag,
  Workspace,
  WorkspaceStatusFilter,
} from "./types";
import { workspaceStatuses } from "./types";
import { Modal } from "./components/Modal";
import { Editors } from "./components/Editors";
import type { Editor } from "./components/Editors";
import { QuickSearch } from "./components/QuickSearch";
import { SettingsPage } from "./components/SettingsPage";
import { appShortcut } from "./shortcuts";

type Confirmation = {
  title: string;
  body: string;
  action: () => Promise<void>;
  destructive?: boolean;
  label?: "import" | "delete";
};
function initialRoute() {
  return location.hash.slice(1) || "/workspaces";
}

export default function App() {
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const snapshotRef = useRef(snapshot);
  snapshotRef.current = snapshot;
  const [loadError, setLoadError] = useState<unknown>(null);
  const [route, setRoute] = useState(initialRoute);
  const [query, setQuery] = useState("");
  const [sort, setSort] = useState("recent");
  const [statusFilter, setStatusFilter] =
    useState<WorkspaceStatusFilter>("development");
  const [editor, setEditor] = useState<Editor | null>(null);
  const [quick, setQuick] = useState(false);
  const [confirm, setConfirm] = useState<Confirmation | null>(null);
  const [busy, setBusy] = useState(false);
  const busyRef = useRef(false);
  const suppressRowClickUntil = useRef(0);
  const [opening, setOpening] = useState<string | null>(null);
  const [diagnostics, setDiagnostics] = useState<Diagnostics | null>(null);
  const [inspecting, setInspecting] = useState(false);
  const [toast, setToast] = useState<{
    message: string;
    detail?: string;
    error?: boolean;
  } | null>(null);
  const [collapsed, setCollapsed] = useState<Set<string>>(new Set());
  const [notices, setNotices] = useState(true);
  const dirtyRef = useRef(false);
  const onDirty = useCallback((v: boolean) => {
    dirtyRef.current = v;
  }, []);
  const language =
    snapshot?.config.settings.language ??
    (navigator.language.startsWith("zh") ? "zh" : "en");
  const t = translator(language);
  const report = useCallback((e: unknown) => {
    const msg = errorMessage(
      e,
      snapshotRef.current?.config.settings.language ?? "en",
    );
    setToast({ ...msg, error: true });
  }, []);
  const inspect = useCallback(async () => {
    setInspecting(true);
    try {
      setDiagnostics(await api.inspect());
    } catch (e) {
      report(e);
    } finally {
      setInspecting(false);
    }
  }, [report]);
  const load = useCallback(async () => {
    try {
      setSnapshot(await api.load());
      setLoadError(null);
      if (await api.takeSearch()) setQuick(true);
    } catch (e) {
      setLoadError(e);
    }
  }, []);
  useEffect(() => {
    void load();
    void inspect();
  }, [load, inspect]);
  useEffect(() => {
    const handler = () => {
      setRoute(initialRoute());
      setQuery("");
    };
    window.addEventListener("hashchange", handler);
    return () => window.removeEventListener("hashchange", handler);
  }, []);
  useEffect(() => {
    document.documentElement.lang = language === "zh" ? "zh-CN" : "en";
    document.documentElement.dataset.theme =
      snapshot?.config.settings.theme ?? "system";
    document.title = t("appName");
  }, [language, snapshot?.config.settings.theme]);
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), toast.error ? 15000 : 4500);
    return () => clearTimeout(timer);
  }, [toast]);
  const addWorkspace = useCallback(() => {
    const current = snapshotRef.current;
    if (!current || current.readOnly || busyRef.current) return;
    const [, kind, id] = route.split("/");
    setQuick(false);
    setEditor({
      kind: "workspace",
      value: {
        id: crypto.randomUUID(),
        name: "",
        target: "",
        groupId:
          kind === "group" && current.config.groups.some((g) => g.id === id)
            ? id
            : null,
        tagIds:
          kind === "tag" && current.config.tags.some((t) => t.id === id)
            ? [id]
            : [],
        notes: "",
        lastOpened: null,
        favorite: false,
        status: "development",
      },
    });
  }, [route]);
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const action = appShortcut(e);
      if (!action) return;
      e.preventDefault();
      if (!snapshotRef.current || editor || confirm) return;
      if (action === "search") {
        setQuick(true);
        const input = document.querySelector<HTMLInputElement>(
          '.quick-search input[role="combobox"]',
        );
        input?.focus();
        input?.select();
      } else if (action === "add") {
        addWorkspace();
      } else if (!dirtyRef.current || window.confirm(t("unsaved"))) {
        setQuick(false);
        location.hash = "/settings";
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [editor, confirm, addWorkspace, language]);
  useEffect(() => {
    if (!desktop) return;
    const promises = [
      listen<string>("navigate", (e) => {
        if (e.payload === "search") {
          setQuick(true);
          void api.takeSearch();
        }
      }),
      listen<Config>("config-reloaded", (e) => {
        setSnapshot((s) => (s ? { ...s, config: e.payload } : s));
        void load();
      }),
      listen("operation-error", (e) => report(e.payload)),
    ];
    void api.takeSearch().then((pending) => {
      if (pending) setQuick(true);
    });
    return () => {
      promises.forEach((p) => void p.then((unlisten) => unlisten()));
    };
  }, [load, report]);
  useEffect(() => {
    const handler = (e: BeforeUnloadEvent) => {
      if (dirtyRef.current) {
        e.preventDefault();
      }
    };
    window.addEventListener("beforeunload", handler);
    return () => window.removeEventListener("beforeunload", handler);
  }, []);

  function navigate(path: string) {
    if (dirtyRef.current && !window.confirm(t("unsaved"))) return;
    dirtyRef.current = false;
    location.hash = path;
  }
  async function persist(config: Config): Promise<boolean> {
    if (busyRef.current) {
      report({ detail: t("busy") });
      return false;
    }
    busyRef.current = true;
    setBusy(true);
    try {
      const result = await api.save(config);
      setSnapshot(result);
      setNotices(true);
      setToast({
        message: translator(result.config.settings.language)("saved"),
      });
      return true;
    } catch (e) {
      report(e);
      return false;
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }
  async function openWorkspace(w: Workspace) {
    if (busyRef.current) return;
    busyRef.current = true;
    setOpening(w.id);
    setBusy(true);
    try {
      const result = await api.open(w.id);
      setSnapshot((s) => (s ? { ...s, config: result.config } : s));
      setQuick(false);
      setToast({
        message: t(
          result.outcome === "activated"
            ? "workspaceActivated"
            : result.outcome === "protocol_requested"
              ? "protocolRequested"
              : "workspaceOpened",
        ),
      });
      void inspect();
    } catch (e) {
      report(e);
    } finally {
      busyRef.current = false;
      setOpening(null);
      setBusy(false);
    }
  }
  async function reload() {
    if (busyRef.current) return;
    if (dirtyRef.current && !window.confirm(t("unsaved"))) return;
    busyRef.current = true;
    setBusy(true);
    try {
      setSnapshot(await api.reload());
      setNotices(true);
      setToast({ message: t("reloaded") });
    } catch (e) {
      report(e);
    } finally {
      busyRef.current = false;
      setBusy(false);
    }
  }
  async function exportBackup() {
    if (!desktop) return report({ code: "preview" });
    try {
      const path = await save({
        defaultPath: "workspace-harbor-backup.json",
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (path) {
        await api.export(path);
        setToast({ message: t("exported") });
      }
    } catch (e) {
      report(e);
    }
  }
  async function importBackup() {
    if (!desktop) return report({ code: "preview" });
    try {
      const path = await open({
        multiple: false,
        filters: [{ name: "JSON", extensions: ["json"] }],
      });
      if (typeof path === "string")
        setConfirm({
          title: t("confirmImport"),
          body: t("importBody"),
          destructive: true,
          label: "import",
          action: async () => {
            busyRef.current = true;
            setBusy(true);
            try {
              setSnapshot(await api.import(path));
              setNotices(true);
              setConfirm(null);
              setToast({ message: t("imported") });
            } catch (e) {
              report(e);
            } finally {
              busyRef.current = false;
              setBusy(false);
            }
          },
        });
    } catch (e) {
      report(e);
    }
  }
  const config = snapshot?.config;
  const routeParts = route.split("/");
  const groupId = routeParts[1] === "group" ? routeParts[2] : null;
  const tagId = routeParts[1] === "tag" ? routeParts[2] : null;
  const group = groupId ? config?.groups.find((g) => g.id === groupId) : null;
  const tag = tagId ? config?.tags.find((t) => t.id === tagId) : null;
  const title =
    group?.name ??
    tag?.name ??
    t(
      route === "/recent"
        ? "recent"
        : route === "/favorites"
          ? "favorites"
          : "all",
    );
  const validRoute =
    route === "/workspaces" ||
    route === "/recent" ||
    route === "/favorites" ||
    route === "/settings" ||
    Boolean(group) ||
    Boolean(tag);
  const visible = useMemo(() => {
    if (!config) return [];
    let items = searchWorkspaces(config, query, statusFilter);
    if (groupId) {
      const ids = descendants(config.groups, groupId);
      items = items.filter((w) => w.groupId && ids.has(w.groupId));
    }
    if (tagId) items = items.filter((w) => w.tagIds.includes(tagId));
    if (route === "/recent") items = items.filter((w) => w.lastOpened);
    if (route === "/favorites") items = items.filter((w) => w.favorite);
    if (!query.trim())
      items.sort((a, b) =>
        sort === "name"
          ? a.name.localeCompare(b.name, language)
          : Number(b.favorite) - Number(a.favorite) ||
            (b.lastOpened ?? "").localeCompare(a.lastOpened ?? "") ||
            a.name.localeCompare(b.name, language),
      );
    return items;
  }, [config, query, statusFilter, groupId, tagId, route, sort, language]);
  if (!snapshot)
    return (
      <main className="boot-screen">
        <Anchor size={42} />
        {loadError ? (
          <>
            <h1>{t("errorTitle")}</h1>
            <p>{errorMessage(loadError, language).message}</p>
            <button className="primary" onClick={() => void load()}>
              {t("retry")}
            </button>
          </>
        ) : (
          <>
            <LoaderCircle className="spin" />
            <p>{t("loading")}</p>
          </>
        )}
      </main>
    );
  const c = snapshot.config;
  const locked = busy || snapshot.readOnly;
  function addGroup() {
    setEditor({
      kind: "group",
      value: { id: crypto.randomUUID(), name: "", parentId: groupId ?? null },
    });
  }
  function deleteWorkspace(w: Workspace) {
    setConfirm({
      title: t("confirmDeleteWorkspace", { name: w.name }),
      body: t("deleteWorkspaceBody"),
      destructive: true,
      action: async () => {
        if (
          await persist({
            ...c,
            workspaces: c.workspaces.filter((x) => x.id !== w.id),
          })
        )
          setConfirm(null);
      },
    });
  }
  function deleteGroup(g: Group) {
    setConfirm({
      title: t("confirmDeleteGroup", { name: g.name }),
      body: t("deleteGroupBody"),
      destructive: true,
      action: async () => {
        if (await persist(removeGroup(c, g.id))) {
          setConfirm(null);
          if (groupId === g.id) navigate("/workspaces");
        }
      },
    });
  }
  function deleteTag(tag: Tag) {
    setConfirm({
      title: t("confirmDeleteTag", { name: tag.name }),
      body: t("deleteTagBody"),
      destructive: true,
      action: async () => {
        if (
          await persist({
            ...c,
            tags: c.tags.filter((x) => x.id !== tag.id),
            workspaces: c.workspaces.map((w) => ({
              ...w,
              tagIds: w.tagIds.filter((id) => id !== tag.id),
            })),
          })
        ) {
          setConfirm(null);
          if (tagId === tag.id) navigate("/workspaces");
        }
      },
    });
  }
  function drop(e: React.DragEvent, id: string | null) {
    e.preventDefault();
    e.currentTarget.classList.remove("drop-target");
    if (locked) return;
    const workspaceId = e.dataTransfer.getData(
      "application/x-harbor-workspace",
    );
    const w = c.workspaces.find((w) => w.id === workspaceId);
    if (w && w.groupId !== id)
      void persist({
        ...c,
        workspaces: c.workspaces.map((w) =>
          w.id === workspaceId ? { ...w, groupId: id } : w,
        ),
      });
    const moved = e.dataTransfer.getData("application/x-harbor-group");
    if (moved && moved !== id && !descendants(c.groups, moved).has(id ?? ""))
      void persist({
        ...c,
        groups: c.groups.map((g) =>
          g.id === moved ? { ...g, parentId: id } : g,
        ),
      });
  }
  function tree(parent: string | null, depth = 0): React.ReactNode {
    return c.groups
      .filter((g) => g.parentId === parent)
      .map((g) => {
        const children = c.groups.some((x) => x.parentId === g.id);
        return (
          <div key={g.id}>
            <div
              className={`nav-group ${groupId === g.id ? "active" : ""}`}
              style={{ paddingLeft: 8 + Math.min(depth, 5) * 14 }}
              draggable={!locked}
              onDragStart={(e) => {
                e.dataTransfer.setData("application/x-harbor-group", g.id);
                e.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(e) => {
                e.preventDefault();
                e.currentTarget.classList.add("drop-target");
              }}
              onDragLeave={(e) =>
                e.currentTarget.classList.remove("drop-target")
              }
              onDrop={(e) => drop(e, g.id)}
            >
              {children ? (
                <button
                  className="tree-toggle"
                  aria-label={g.name}
                  aria-expanded={!collapsed.has(g.id)}
                  onClick={() =>
                    setCollapsed((old) => {
                      const next = new Set(old);
                      if (next.has(g.id)) next.delete(g.id);
                      else next.add(g.id);
                      return next;
                    })
                  }
                >
                  {collapsed.has(g.id) ? (
                    <ChevronRight size={14} />
                  ) : (
                    <ChevronDown size={14} />
                  )}
                </button>
              ) : (
                <span className="tree-spacer" />
              )}
              <button
                className="group-name"
                title={groupPath(c.groups, g.id)}
                onClick={() => navigate(`/group/${g.id}`)}
              >
                <Folder size={16} />
                <span>{g.name}</span>
              </button>
              <button
                className="nav-edit icon-button"
                disabled={locked}
                title={t("editGroup")}
                aria-label={`${t("editGroup")} ${g.name}`}
                onClick={() => setEditor({ kind: "group", value: g })}
              >
                <Pencil size={13} />
              </button>
            </div>
            {!collapsed.has(g.id) && tree(g.id, depth + 1)}
          </div>
        );
      });
  }
  return (
    <div className="app-shell">
      <aside className="sidebar">
        <div className="brand">
          <span className="brand-mark">
            <Anchor size={24} />
          </span>
          <div>
            <strong>{t("appName")}</strong>
            <span>{t("tagline")}</span>
          </div>
        </div>
        <button
          className="sidebar-search"
          aria-keyshortcuts="Control+f Meta+f"
          title={`${t("searchAll")} (Ctrl+F / ⌘F)`}
          onClick={() => setQuick(true)}
        >
          <Search size={17} />
          <span>{t("searchButton")}</span>
          <kbd>Ctrl F</kbd>
        </button>
        <nav className="primary-nav" aria-label={t("all")}>
          <button
            className={route === "/workspaces" ? "active" : ""}
            onClick={() => navigate("/workspaces")}
            onDragOver={(e) => e.preventDefault()}
            onDrop={(e) => drop(e, null)}
          >
            <FolderTree size={18} />
            {t("all")}
            <span className="nav-count">{c.workspaces.length}</span>
          </button>
          <button
            className={route === "/recent" ? "active" : ""}
            onClick={() => navigate("/recent")}
          >
            <Clock3 size={18} />
            {t("recent")}
          </button>
          <button
            className={route === "/favorites" ? "active" : ""}
            onClick={() => navigate("/favorites")}
          >
            <Star size={18} />
            {t("favorites")}
          </button>
        </nav>
        <div className="sidebar-library">
          <div className="nav-section-title">
            <span>{t("groups")}</span>
            <button
              className="icon-button"
              aria-label={t("addGroup")}
              title={t("addGroup")}
              disabled={locked}
              onClick={addGroup}
            >
              <Plus size={16} />
            </button>
          </div>
          <nav aria-label={t("groups")}>
            {c.groups.length ? (
              tree(null)
            ) : (
              <p className="sidebar-empty">{t("noGroups")}</p>
            )}
          </nav>
          <div className="nav-section-title tags-title">
            <span>{t("tags")}</span>
            <button
              className="icon-button"
              aria-label={t("addTag")}
              title={t("addTag")}
              disabled={locked}
              onClick={() =>
                setEditor({
                  kind: "tag",
                  value: {
                    id: crypto.randomUUID(),
                    name: "",
                    color: "#245b85",
                  },
                })
              }
            >
              <Plus size={16} />
            </button>
          </div>
          <nav aria-label={t("tags")}>
            {c.tags.length ? (
              c.tags.map((tag) => (
                <div
                  key={tag.id}
                  className={`nav-tag ${tagId === tag.id ? "active" : ""}`}
                >
                  <button
                    className="group-name"
                    onClick={() => navigate(`/tag/${tag.id}`)}
                  >
                    <span
                      className="tag-dot"
                      style={{ background: tag.color }}
                    />
                    <span>{tag.name}</span>
                  </button>
                  <button
                    className="nav-edit icon-button"
                    disabled={locked}
                    title={t("editTag")}
                    aria-label={`${t("editTag")} ${tag.name}`}
                    onClick={() => setEditor({ kind: "tag", value: tag })}
                  >
                    <Pencil size={13} />
                  </button>
                </div>
              ))
            ) : (
              <p className="sidebar-empty">{t("noTags")}</p>
            )}
          </nav>
        </div>
        <div className="sidebar-bottom">
          <button
            className={`settings-nav ${route === "/settings" ? "active" : ""}`}
            onClick={() => navigate("/settings")}
          >
            <Settings size={18} />
            {t("settings")}
          </button>
          {desktop && (
            <button
              className="icon-button"
              title={t("hide")}
              aria-label={t("hide")}
              onClick={() => void api.hide().catch(report)}
            >
              <PanelLeftClose size={18} />
            </button>
          )}
        </div>
      </aside>
      <div className="main-column">
        <header className="topbar">
          <div className="breadcrumb">
            <Anchor size={16} />
            <ChevronRight size={14} />
            <span>{route === "/settings" ? t("settings") : title}</span>
          </div>
          <div className="button-row">
            <button
              className="icon-button"
              title={t("search")}
              aria-label={t("search")}
              onClick={() => setQuick(true)}
            >
              <Search size={20} />
            </button>
            <button
              className="primary"
              aria-keyshortcuts="Control+n Meta+n"
              title={`${t("addWorkspace")} (Ctrl+N / ⌘N)`}
              disabled={locked}
              onClick={addWorkspace}
            >
              <Plus size={18} />
              <span>{t("addWorkspace")}</span>
            </button>
          </div>
        </header>
        <main className="main-scroll">
          {!desktop && <div className="preview-banner">{t("preview")}</div>}
          {snapshot.readOnly && (
            <div className="warning-banner">
              <CircleAlert size={18} />
              {t("readOnly")}
            </div>
          )}
          {notices && snapshot.warnings.length > 0 && (
            <div className="notices">
              <div className="notice-heading">
                <strong>
                  {t("issueCount", { count: snapshot.warnings.length })}
                </strong>
                <button
                  className="icon-button"
                  aria-label={t("dismiss")}
                  onClick={() => setNotices(false)}
                >
                  <X size={16} />
                </button>
              </div>
              {snapshot.warnings.map((e, i) => (
                <details key={`${e.code}-${i}`}>
                  <summary>{errorMessage(e, language).message}</summary>
                  <p>{e.detail}</p>
                </details>
              ))}
            </div>
          )}
          {route === "/settings" ? (
            <SettingsPage
              snapshot={snapshot}
              diagnostics={diagnostics}
              busy={busy || inspecting}
              onSave={persist}
              onInspect={() => void inspect()}
              onExport={() => void exportBackup()}
              onImport={() => void importBackup()}
              onReload={() => void reload()}
              onError={report}
              onDirty={onDirty}
            />
          ) : !validRoute ? (
            <div className="empty-state">
              <Folder size={42} />
              <h1>{t("invalidRoute")}</h1>
              <button
                className="secondary"
                onClick={() => navigate("/workspaces")}
              >
                {t("backAll")}
              </button>
            </div>
          ) : (
            <div className="workspace-page">
              <header className="page-heading">
                <div>
                  <h1>{title}</h1>
                  <p role="status">{t("count", { count: visible.length })}</p>
                </div>
                {(group || tag) && (
                  <div className="button-row">
                    <button
                      className="icon-button"
                      disabled={locked}
                      aria-label={t("edit")}
                      title={t("edit")}
                      onClick={() =>
                        setEditor(
                          group
                            ? { kind: "group", value: group }
                            : { kind: "tag", value: tag! },
                        )
                      }
                    >
                      <Pencil size={18} />
                    </button>
                    <button
                      className="icon-button danger-text"
                      disabled={locked}
                      aria-label={t("delete")}
                      title={t("delete")}
                      onClick={() =>
                        group ? deleteGroup(group) : deleteTag(tag!)
                      }
                    >
                      <Trash2 size={18} />
                    </button>
                  </div>
                )}
              </header>
              <div className="list-toolbar">
                <div className="filter-input">
                  <Search size={18} />
                  <input
                    aria-label={t("filter")}
                    placeholder={t("filter")}
                    value={query}
                    onChange={(e) => setQuery(e.target.value)}
                  />
                  {query && (
                    <button
                      className="icon-button"
                      aria-label={t("clear")}
                      onClick={() => setQuery("")}
                    >
                      <X size={16} />
                    </button>
                  )}
                </div>
                <label className="status-filter">
                  {t("workspaceStatus")}
                  <select
                    value={statusFilter}
                    onChange={(e) =>
                      setStatusFilter(e.target.value as WorkspaceStatusFilter)
                    }
                  >
                    {workspaceStatuses.map((status) => (
                      <option key={status} value={status}>
                        {t(status)}
                      </option>
                    ))}
                    <option value="all">{t("allStatuses")}</option>
                  </select>
                </label>
                <select
                  aria-label={t("sortName")}
                  value={sort}
                  onChange={(e) => setSort(e.target.value)}
                >
                  <option value="recent">{t("sortRecent")}</option>
                  <option value="name">{t("sortName")}</option>
                </select>
              </div>
              {visible.length ? (
                <>
                  <div className="list-header">
                    <span>{t("name")}</span>
                    <span>{t("lastOpened")}</span>
                  </div>
                  <div className="workspace-list">
                    {visible.map((w) => (
                      <article
                        key={w.id}
                        className="workspace-row"
                        aria-busy={opening === w.id}
                        onClick={(e) => {
                          if (
                            busy ||
                            Date.now() < suppressRowClickUntil.current
                          )
                            return;
                          if (
                            (e.target as Element).closest(
                              "button, details, a, input, select, textarea",
                            )
                          )
                            return;
                          void openWorkspace(w);
                        }}
                        draggable={!locked}
                        onDragStart={(e) => {
                          suppressRowClickUntil.current =
                            Number.POSITIVE_INFINITY;
                          e.dataTransfer.setData(
                            "application/x-harbor-workspace",
                            w.id,
                          );
                          e.dataTransfer.effectAllowed = "move";
                        }}
                        onDragEnd={() => {
                          suppressRowClickUntil.current = Date.now() + 250;
                        }}
                      >
                        <span
                          className={`workspace-symbol ${w.target.includes("://") ? "remote-symbol" : ""}`}
                        >
                          {w.target.includes("://") ? (
                            <Globe size={23} />
                          ) : (
                            <Folder size={23} />
                          )}
                        </span>
                        <div className="workspace-copy">
                          <div className="workspace-name">
                            <button
                              onClick={() => void openWorkspace(w)}
                              disabled={busy}
                            >
                              {w.name}
                            </button>
                            <span className="kind-label">
                              {t(w.target.includes("://") ? "remote" : "local")}
                            </span>
                          </div>
                          <p className="workspace-path" title={w.target}>
                            {w.target}
                          </p>
                          <div className="workspace-meta">
                            <span
                              className={`workspace-status status-${w.status}`}
                            >
                              {t(w.status)}
                            </span>
                            {w.groupId && (
                              <button
                                onClick={() => navigate(`/group/${w.groupId}`)}
                              >
                                <Folder size={12} />
                                {groupPath(c.groups, w.groupId)}
                              </button>
                            )}
                            {w.tagIds.map((id) => {
                              const tag = c.tags.find((t) => t.id === id);
                              return (
                                tag && (
                                  <button
                                    key={id}
                                    className="tag-chip"
                                    onClick={() => navigate(`/tag/${id}`)}
                                  >
                                    <i style={{ background: tag.color }} />
                                    {tag.name}
                                  </button>
                                )
                              );
                            })}
                          </div>
                          {w.notes && (
                            <p className="workspace-notes" title={w.notes}>
                              {w.notes}
                            </p>
                          )}
                        </div>
                        <time
                          className="last-opened"
                          dateTime={w.lastOpened ?? undefined}
                        >
                          {w.lastOpened
                            ? new Intl.DateTimeFormat(language, {
                                month: "short",
                                day: "numeric",
                                hour: "2-digit",
                                minute: "2-digit",
                              }).format(new Date(w.lastOpened))
                            : t("never")}
                        </time>
                        <div className="row-actions">
                          {w.status !== "archived" && (
                            <button
                              className="status-button"
                              disabled={locked}
                              aria-label={t(
                                w.status === "development"
                                  ? "moveToMaintenance"
                                  : "moveToArchived",
                                { name: w.name },
                              )}
                              title={t(
                                w.status === "development"
                                  ? "moveToMaintenance"
                                  : "moveToArchived",
                                { name: w.name },
                              )}
                              onClick={() =>
                                void persist({
                                  ...c,
                                  workspaces: c.workspaces.map((x) =>
                                    x.id === w.id
                                      ? {
                                          ...x,
                                          status:
                                            w.status === "development"
                                              ? "maintenance"
                                              : "archived",
                                        }
                                      : x,
                                  ),
                                })
                              }
                            >
                              {w.status === "development" ? (
                                <Wrench size={16} />
                              ) : (
                                <Archive size={16} />
                              )}
                              {t(
                                w.status === "development"
                                  ? "maintenance"
                                  : "archived",
                              )}
                            </button>
                          )}
                          <button
                            className={`icon-button favorite-button ${w.favorite ? "is-favorite" : ""}`}
                            aria-label={t(
                              w.favorite ? "removeFavorite" : "addFavorite",
                            )}
                            title={t(
                              w.favorite ? "removeFavorite" : "addFavorite",
                            )}
                            aria-pressed={w.favorite}
                            disabled={locked}
                            onClick={() =>
                              void persist({
                                ...c,
                                workspaces: c.workspaces.map((x) =>
                                  x.id === w.id
                                    ? { ...x, favorite: !x.favorite }
                                    : x,
                                ),
                              })
                            }
                          >
                            <Star
                              size={17}
                              fill={w.favorite ? "currentColor" : "none"}
                            />
                          </button>
                          <button
                            className="open-button"
                            disabled={busy}
                            onClick={() => void openWorkspace(w)}
                          >
                            {opening === w.id ? (
                              <LoaderCircle className="spin" size={16} />
                            ) : (
                              <ArrowUpRight size={16} />
                            )}
                            <span>
                              {t(opening === w.id ? "opening" : "open")}
                            </span>
                          </button>
                          <details className="row-menu">
                            <summary
                              aria-label={`${t("more")} ${w.name}`}
                              title={t("more")}
                            >
                              <MoreHorizontal size={20} />
                            </summary>
                            <div className="menu-content">
                              <button
                                disabled={locked}
                                onClick={(e) => {
                                  e.currentTarget
                                    .closest("details")
                                    ?.removeAttribute("open");
                                  setEditor({ kind: "workspace", value: w });
                                }}
                              >
                                <Pencil size={15} />
                                {t("edit")}
                              </button>
                              <button
                                onClick={(e) => {
                                  e.currentTarget
                                    .closest("details")
                                    ?.removeAttribute("open");
                                  void navigator.clipboard
                                    .writeText(w.target)
                                    .then(() =>
                                      setToast({ message: t("copied") }),
                                    )
                                    .catch(report);
                                }}
                              >
                                <Copy size={15} />
                                {t("copyPath")}
                              </button>
                              <button
                                className="danger-text"
                                disabled={locked}
                                onClick={(e) => {
                                  e.currentTarget
                                    .closest("details")
                                    ?.removeAttribute("open");
                                  deleteWorkspace(w);
                                }}
                              >
                                <Trash2 size={15} />
                                {t("delete")}
                              </button>
                            </div>
                          </details>
                        </div>
                      </article>
                    ))}
                  </div>
                  <p className="list-hint">{t("moveHint")}</p>
                </>
              ) : (
                <div className="empty-state">
                  <div className="empty-illustration">
                    <FolderTree size={42} />
                  </div>
                  <h2>
                    {t(
                      c.workspaces.length || query ? "noResults" : "emptyTitle",
                    )}
                  </h2>
                  <p>
                    {t(
                      c.workspaces.length || query
                        ? "noResultsBody"
                        : "emptyBody",
                    )}
                  </p>
                  <button
                    className="primary"
                    disabled={locked}
                    onClick={addWorkspace}
                  >
                    <Plus size={18} />
                    {t("addWorkspace")}
                  </button>
                </div>
              )}
            </div>
          )}
        </main>
        <footer className="statusbar">
          <span>
            {busy ? (
              <LoaderCircle size={13} className="spin" />
            ) : (
              <Check size={13} />
            )}
            <span>{t(busy ? "saving" : "saved")}</span>
          </span>
          <button
            onClick={() => navigate("/settings")}
            title={diagnostics?.executable ?? t("notDetected")}
          >
            <i
              className={`status-dot ${diagnostics?.executable ? "ok" : ""}`}
            />
            {t(diagnostics?.executable ? "detected" : "notDetected")}
          </button>
          <button
            className="status-refresh"
            aria-label={t("detect")}
            title={t("detect")}
            onClick={() => void inspect()}
            disabled={inspecting}
          >
            <RefreshCw size={13} className={inspecting ? "spin" : ""} />
          </button>
        </footer>
      </div>
      {editor && (
        <Editors
          key={`${editor.kind}-${editor.value.id}`}
          editor={editor}
          config={c}
          busy={busy}
          onSave={persist}
          onClose={() => setEditor(null)}
          onError={report}
        />
      )}
      {quick && !editor && !confirm && (
        <QuickSearch
          config={c}
          busy={opening}
          onOpen={(w) => void openWorkspace(w)}
          onClose={() => setQuick(false)}
        />
      )}
      {confirm && (
        <Modal
          title={confirm.title}
          closeLabel={t("cancel")}
          onClose={() => !busy && setConfirm(null)}
        >
          <div className="form-body">
            <p className="confirmation-body">{confirm.body}</p>
          </div>
          <footer className="modal-footer">
            <button
              className="secondary"
              disabled={busy}
              onClick={() => setConfirm(null)}
            >
              {t("cancel")}
            </button>
            <button
              className={confirm.destructive ? "danger" : "primary"}
              disabled={busy}
              onClick={() => void confirm.action()}
            >
              {busy && <LoaderCircle className="spin" size={16} />}{" "}
              {t(confirm.label ?? (confirm.destructive ? "delete" : "confirm"))}
            </button>
          </footer>
        </Modal>
      )}
      {toast &&
        createPortal(
          <div
            className={`toast ${toast.error ? "error-toast" : ""}`}
            role={toast.error ? "alert" : "status"}
          >
            {toast.error ? <CircleAlert size={20} /> : <Check size={20} />}
            <div>
              <strong>{toast.message}</strong>
              {toast.detail && (
                <details>
                  <summary>{t("more")}</summary>
                  <p>{toast.detail}</p>
                </details>
              )}
            </div>
            <button
              className="icon-button"
              aria-label={t("dismiss")}
              onClick={() => setToast(null)}
            >
              <X size={16} />
            </button>
          </div>,
          (editor || quick || confirm
            ? document.querySelector("dialog[open]")
            : null) ?? document.body,
        )}
    </div>
  );
}
