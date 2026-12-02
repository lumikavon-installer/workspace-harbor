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
  FolderPlus,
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
  Server,
  SquareTerminal,
  CheckSquare,
  Square,
  LoaderCircle,
  RefreshCw,
  X,
  CircleAlert,
  Check,
  PanelLeftClose,
  Copy,
  Wrench,
  Archive,
  Trophy,
  Tag as TagIcon,
  Download,
  Upload,
  LayoutGrid,
  List as ListIcon,
} from "lucide-react";
import { api, desktop } from "./api";
import { errorMessage, translator } from "./i18n";
import {
  descendants,
  groupPath,
  reorder,
  removeGroup,
  searchWorkspaces,
  workspaceKind,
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
import { TitleBar } from "./components/TitleBar";
import { AiDrawer } from "./components/AiDrawer";
import { Pokeball } from "./components/Pokeball";
import { PokeballIcon } from "./components/PokeballIcon";
import { BrandMark } from "./components/BrandMark";
import { CommandPalette } from "./components/CommandPalette";
import type { QuickCommand } from "./components/CommandPalette";
import { Leaderboard } from "./components/Leaderboard";
import { ContextMenu } from "./components/ContextMenu";
import { SyncStatus } from "./components/SyncStatus";
import { appShortcut } from "./shortcuts";

type Confirmation = {
  title: string;
  body: string;
  action: () => Promise<void>;
  destructive?: boolean;
  label?: "import" | "delete";
};
type ContextTarget =
  | { kind: "workspace"; value: Workspace }
  | { kind: "group"; value: Group }
  | { kind: "tag"; value: Tag };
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
  const [sort, setSort] = useState("manual");
  const [viewMode, setViewMode] = useState<"list" | "grid">(() => {
    try {
      return localStorage.getItem("harbor-view") === "grid" ? "grid" : "list";
    } catch {
      return "list";
    }
  });
  const [statusFilter, setStatusFilter] =
    useState<WorkspaceStatusFilter>("development");
  const [editor, setEditor] = useState<Editor | null>(null);
  const [quick, setQuick] = useState(false);
  const [palette, setPalette] = useState(false);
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
  const [selectionMode, setSelectionMode] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [terminalOpening, setTerminalOpening] = useState<string | null>(null);
  const [aiOpen, setAiOpen] = useState(false);
  const [contextMenu, setContextMenu] = useState<{
    x: number;
    y: number;
    target: ContextTarget;
  } | null>(null);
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
      if (await api.takeSearch()) {
        setPalette(false);
        setAiOpen(false);
        setQuick(true);
      }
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
    if (selectionMode) setSelected(new Set());
  }, [route, query, statusFilter, sort, selectionMode]);
  useEffect(() => {
    document.documentElement.lang = language === "zh" ? "zh-CN" : "en";
    document.documentElement.dataset.theme =
      snapshot?.config.settings.theme ?? "system";
    document.title = t("appName");
  }, [language, snapshot?.config.settings.theme]);
  useEffect(() => {
    try {
      localStorage.setItem("harbor-view", viewMode);
    } catch {
      /* View persistence is optional. */
    }
  }, [viewMode]);
  useEffect(() => {
    if (!toast) return;
    const timer = setTimeout(() => setToast(null), toast.error ? 15000 : 4500);
    return () => clearTimeout(timer);
  }, [toast]);
  const startNewWorkspace = useCallback(
    (groupId: string | null, tagId: string | null = null) => {
      const current = snapshotRef.current;
      if (!current || current.readOnly || busyRef.current) return;
      setContextMenu(null);
      setQuick(false);
      setPalette(false);
      setEditor({
        kind: "workspace",
        value: {
          id: crypto.randomUUID(),
          name: "",
          target: "",
          groupId,
          tagIds: tagId ? [tagId] : [],
          notes: "",
          lastOpened: null,
          favorite: false,
          status: "development",
          openCount: 0,
        },
      });
    },
    [],
  );
  const addWorkspace = useCallback(() => {
    const current = snapshotRef.current;
    if (!current || current.readOnly || busyRef.current) return;
    const [, kind, id] = route.split("/");
    const groupId =
      kind === "group" && current.config.groups.some((g) => g.id === id)
        ? id
        : null;
    const tagId =
      kind === "tag" && current.config.tags.some((t) => t.id === id)
        ? id
        : null;
    startNewWorkspace(groupId, tagId);
  }, [route, startNewWorkspace]);
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      const action = appShortcut(e);
      if (!action) return;
      e.preventDefault();
      if (!snapshotRef.current || editor || confirm) return;
      if (action === "search") {
        setContextMenu(null);
        setPalette(false);
        setAiOpen(false);
        setQuick(true);
        const input = document.querySelector<HTMLInputElement>(
          '.quick-search input[role="combobox"]',
        );
        input?.focus();
        input?.select();
      } else if (action === "add") {
        addWorkspace();
      } else if (action === "palette") {
        setContextMenu(null);
        setQuick(false);
        setAiOpen(false);
        setPalette(true);
      } else if (action === "assistant") {
        setContextMenu(null);
        setQuick(false);
        setPalette(false);
        setAiOpen(true);
      } else if (!dirtyRef.current || window.confirm(t("unsaved"))) {
        setContextMenu(null);
        setQuick(false);
        setPalette(false);
        setAiOpen(false);
        location.hash = "/settings";
      }
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [editor, confirm, addWorkspace, language]);
  useEffect(() => {
    if (!desktop) return;
    let active = true;
    const takePendingSearch = () => {
      void api.takeSearch().then((pending) => {
        if (active && pending) {
          setPalette(false);
          setAiOpen(false);
          setQuick(true);
        }
      });
    };
    const promises = [
      listen<string>("navigate", (e) => {
        if (e.payload === "search") {
          setContextMenu(null);
          setPalette(false);
          setAiOpen(false);
          setQuick(true);
          void api.takeSearch();
        }
      }).then((unlisten) => {
        if (active) takePendingSearch();
        return unlisten;
      }),
      listen<Config>("config-reloaded", (e) => {
        setSnapshot((s) => (s ? { ...s, config: e.payload } : s));
        void load();
      }),
      listen("operation-error", (e) => report(e.payload)),
    ];
    return () => {
      active = false;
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
  function applyAssistantConfig(config: Config) {
    setSnapshot((current) => (current ? { ...current, config } : current));
    const [, kind, id] = route.split("/");
    if (kind === "group" && !config.groups.some((group) => group.id === id))
      navigate("/workspaces");
    else if (kind === "tag" && !config.tags.some((tag) => tag.id === id))
      navigate("/workspaces");
  }
  function openQuickSearch() {
    setContextMenu(null);
    setPalette(false);
    setAiOpen(false);
    setQuick(true);
  }
  function openAssistant() {
    setContextMenu(null);
    setQuick(false);
    setPalette(false);
    setAiOpen(true);
  }
  function openContextMenu(event: React.MouseEvent, target: ContextTarget) {
    event.preventDefault();
    event.stopPropagation();
    setContextMenu({ x: event.clientX, y: event.clientY, target });
  }
  function runContext(action: () => void) {
    setContextMenu(null);
    action();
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
              : result.outcome === "browser_opened"
                ? "browserOpened"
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
  async function openTerminal(w: Workspace) {
    if (busyRef.current) return;
    busyRef.current = true;
    setTerminalOpening(w.id);
    setBusy(true);
    try {
      await api.openTerminal(w.id);
      setToast({ message: t("terminalOpened") });
    } catch (e) {
      report(e);
    } finally {
      busyRef.current = false;
      setTerminalOpening(null);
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
          : route === "/leaderboard"
            ? "leaderboard"
            : "all",
    );
  const validRoute =
    route === "/workspaces" ||
    route === "/recent" ||
    route === "/favorites" ||
    route === "/leaderboard" ||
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
    if (!query.trim() && sort === "manual") {
      const order = new Map(config.workspaces.map((w, i) => [w.id, i]));
      items.sort((a, b) => order.get(a.id)! - order.get(b.id)!);
    } else if (!query.trim())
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
      <div className="app-root">
        <TitleBar
          appName={t("appName")}
          pageTitle={t("loading")}
          language={language}
        />
        <main className="boot-screen">
          <BrandMark size="lg" />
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
      </div>
    );
  const c = snapshot.config;
  const locked = busy || snapshot.readOnly;
  const allSelected =
    visible.length > 0 && visible.every((w) => selected.has(w.id));
  function addGroup() {
    setEditor({
      kind: "group",
      value: { id: crypto.randomUUID(), name: "", parentId: groupId ?? null },
    });
  }
  function addTag() {
    setEditor({
      kind: "tag",
      value: { id: crypto.randomUUID(), name: "", color: "#245b85" },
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
  function toggleFavorite(w: Workspace) {
    void persist({
      ...c,
      workspaces: c.workspaces.map((item) =>
        item.id === w.id ? { ...item, favorite: !item.favorite } : item,
      ),
    });
  }
  function setWorkspaceStatus(w: Workspace, status: Workspace["status"]) {
    void persist({
      ...c,
      workspaces: c.workspaces.map((item) =>
        item.id === w.id ? { ...item, status } : item,
      ),
    });
  }
  function advanceStatus(w: Workspace) {
    setWorkspaceStatus(
      w,
      w.status === "development" ? "maintenance" : "archived",
    );
  }
  function copyTarget(w: Workspace) {
    void navigator.clipboard
      .writeText(w.target)
      .then(() => setToast({ message: t("copied") }))
      .catch(report);
  }
  function toggleSelected(id: string) {
    setSelected((old) => {
      const next = new Set(old);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  }
  function deleteSelected() {
    const count = selected.size;
    if (!count) return;
    setConfirm({
      title: t("confirmDeleteSelected", { count }),
      body: t("deleteSelectedBody"),
      destructive: true,
      action: async () => {
        if (
          await persist({
            ...c,
            workspaces: c.workspaces.filter((w) => !selected.has(w.id)),
          })
        ) {
          setConfirm(null);
          setSelectionMode(false);
          setSelected(new Set());
          setToast({ message: t("deletedCount", { count }) });
        }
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
  function dropPosition(e: React.DragEvent): "before" | "inside" | "after" {
    const rect = e.currentTarget.getBoundingClientRect();
    const fraction = (e.clientY - rect.top) / rect.height;
    return fraction < 0.3 ? "before" : fraction > 0.7 ? "after" : "inside";
  }
  function clearDrop(e: React.DragEvent) {
    e.currentTarget.classList.remove(
      "drop-target",
      "drop-before",
      "drop-after",
    );
  }
  function markDrop(
    e: React.DragEvent,
    position: "before" | "inside" | "after",
  ) {
    e.preventDefault();
    clearDrop(e);
    e.currentTarget.classList.add(
      position === "inside" ? "drop-target" : `drop-${position}`,
    );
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
              onContextMenu={(e) =>
                openContextMenu(e, { kind: "group", value: g })
              }
              draggable={!locked}
              onDragStart={(e) => {
                e.dataTransfer.setData("application/x-harbor-group", g.id);
                e.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(e) => {
                markDrop(
                  e,
                  e.dataTransfer.types.includes("application/x-harbor-group")
                    ? dropPosition(e)
                    : "inside",
                );
              }}
              onDragLeave={clearDrop}
              onDrop={(e) => {
                const position = dropPosition(e);
                const moved = e.dataTransfer.getData(
                  "application/x-harbor-group",
                );
                clearDrop(e);
                if (moved && position !== "inside") {
                  e.preventDefault();
                  const source = c.groups.find((item) => item.id === moved);
                  if (
                    !locked &&
                    source &&
                    source.id !== g.id &&
                    !descendants(c.groups, moved).has(g.id)
                  ) {
                    const groups = c.groups.map((item) =>
                      item.id === moved
                        ? { ...item, parentId: g.parentId }
                        : item,
                    );
                    void persist({
                      ...c,
                      groups: reorder(
                        groups,
                        moved,
                        g.id,
                        position === "after",
                      ),
                    });
                  }
                } else drop(e, g.id);
              }}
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
  function contextMenuBody() {
    if (!contextMenu) return null;
    const target = contextMenu.target;
    if (target.kind === "workspace") {
      const w = target.value;
      return (
        <>
          <div className="context-title">{w.name}</div>
          <button onClick={() => runContext(() => void openWorkspace(w))}>
            <ArrowUpRight size={15} />
            {t("open")}
          </button>
          {workspaceKind(w.target) !== "web" && (
            <button onClick={() => runContext(() => void openTerminal(w))}>
              <SquareTerminal size={15} />
              {t("openTerminal")}
            </button>
          )}
          <button
            disabled={locked}
            onClick={() =>
              runContext(() => setEditor({ kind: "workspace", value: w }))
            }
          >
            <Pencil size={15} />
            {t("edit")}
          </button>
          <button
            disabled={locked}
            onClick={() => runContext(() => toggleFavorite(w))}
          >
            <Star size={15} fill={w.favorite ? "currentColor" : "none"} />
            {t(w.favorite ? "removeFavorite" : "addFavorite")}
          </button>
          {w.status === "archived" ? (
            <button
              disabled={locked}
              onClick={() =>
                runContext(() => setWorkspaceStatus(w, "development"))
              }
            >
              <Wrench size={15} />
              {t("restoreDevelopment")}
            </button>
          ) : (
            <button
              disabled={locked}
              onClick={() => runContext(() => advanceStatus(w))}
            >
              {w.status === "development" ? (
                <Wrench size={15} />
              ) : (
                <Archive size={15} />
              )}
              {t(
                w.status === "development"
                  ? "moveToMaintenance"
                  : "moveToArchived",
                { name: w.name },
              )}
            </button>
          )}
          <button onClick={() => runContext(() => copyTarget(w))}>
            <Copy size={15} />
            {t("copyPath")}
          </button>
          <div className="context-separator" />
          <button
            className="danger-text"
            disabled={locked}
            onClick={() => runContext(() => deleteWorkspace(w))}
          >
            <Trash2 size={15} />
            {t("delete")}
          </button>
        </>
      );
    }
    if (target.kind === "group") {
      const group = target.value;
      return (
        <>
          <div className="context-title">{group.name}</div>
          <button
            onClick={() => runContext(() => navigate(`/group/${group.id}`))}
          >
            <Folder size={15} />
            {t("openGroup")}
          </button>
          <button
            disabled={locked}
            onClick={() => runContext(() => startNewWorkspace(group.id))}
          >
            <Plus size={15} />
            {t("newWorkspaceHere")}
          </button>
          <button
            disabled={locked}
            onClick={() =>
              runContext(() =>
                setEditor({
                  kind: "group",
                  value: {
                    id: crypto.randomUUID(),
                    name: "",
                    parentId: group.id,
                  },
                }),
              )
            }
          >
            <FolderPlus size={15} />
            {t("newSubgroup")}
          </button>
          <button
            disabled={locked}
            onClick={() =>
              runContext(() => setEditor({ kind: "group", value: group }))
            }
          >
            <Pencil size={15} />
            {t("editGroup")}
          </button>
          <div className="context-separator" />
          <button
            className="danger-text"
            disabled={locked}
            onClick={() => runContext(() => deleteGroup(group))}
          >
            <Trash2 size={15} />
            {t("delete")}
          </button>
        </>
      );
    }
    const tag = target.value;
    return (
      <>
        <div className="context-title">{tag.name}</div>
        <button onClick={() => runContext(() => navigate(`/tag/${tag.id}`))}>
          <TagIcon size={15} />
          {t("openTag")}
        </button>
        <button
          disabled={locked}
          onClick={() =>
            runContext(() => setEditor({ kind: "tag", value: tag }))
          }
        >
          <Pencil size={15} />
          {t("editTag")}
        </button>
        <div className="context-separator" />
        <button
          className="danger-text"
          disabled={locked}
          onClick={() => runContext(() => deleteTag(tag))}
        >
          <Trash2 size={15} />
          {t("delete")}
        </button>
      </>
    );
  }
  const quickCommands: QuickCommand[] = [
    {
      id: "new-workspace",
      label: t("addWorkspace"),
      hint: "Ctrl+N",
      icon: <Plus size={17} />,
      run: addWorkspace,
    },
    {
      id: "new-group",
      label: t("addGroup"),
      icon: <FolderPlus size={17} />,
      run: addGroup,
    },
    {
      id: "new-tag",
      label: t("addTag"),
      icon: <TagIcon size={17} />,
      run: addTag,
    },
    {
      id: "assistant",
      label: t("aiAssistant"),
      hint: "Ctrl+I",
      icon: <PokeballIcon size={17} />,
      run: openAssistant,
    },
    {
      id: "search",
      label: t("searchButton"),
      hint: "Ctrl+F",
      icon: <Search size={17} />,
      run: openQuickSearch,
    },
    {
      id: "leaderboard",
      label: t("leaderboard"),
      icon: <Trophy size={17} />,
      run: () => navigate("/leaderboard"),
    },
    {
      id: "settings",
      label: t("settings"),
      icon: <Settings size={17} />,
      run: () => navigate("/settings"),
    },
    {
      id: "export",
      label: t("export"),
      icon: <Download size={17} />,
      run: () => void exportBackup(),
    },
    {
      id: "import",
      label: t("import"),
      icon: <Upload size={17} />,
      run: () => void importBackup(),
    },
    {
      id: "reload",
      label: t("reload"),
      icon: <RefreshCw size={17} />,
      run: () => void reload(),
    },
  ];
  return (
    <div className="app-root">
      <TitleBar
        appName={t("appName")}
        pageTitle={route === "/settings" ? t("settings") : title}
        language={language}
      />
      <div className="app-shell">
        <aside className="sidebar">
          <button
            className="sidebar-search"
            aria-keyshortcuts="Control+f Meta+f"
            title={`${t("searchAll")} (Ctrl+F / ⌘F)`}
            onClick={openQuickSearch}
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
            <button
              className={route === "/leaderboard" ? "active" : ""}
              onClick={() => navigate("/leaderboard")}
            >
              <Trophy size={18} />
              {t("leaderboard")}
            </button>
            <button
              className={`assistant-nav ${aiOpen ? "active" : ""}`}
              aria-keyshortcuts="Control+i Meta+i"
              title={`${t("aiAssistant")} (Ctrl+I / ⌘I)`}
              onClick={openAssistant}
            >
              <PokeballIcon size={18} />
              {t("aiAssistant")}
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
                onClick={addTag}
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
                    onContextMenu={(e) =>
                      openContextMenu(e, { kind: "tag", value: tag })
                    }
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
                title={`${t("search")} (Ctrl+F / ⌘F)`}
                aria-label={t("search")}
                onClick={openQuickSearch}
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
            ) : route === "/leaderboard" ? (
              <Leaderboard
                config={c}
                busy={opening ?? terminalOpening}
                onOpen={(workspace) => void openWorkspace(workspace)}
                onTerminal={(workspace) => void openTerminal(workspace)}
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
                    <option value="manual">{t("sortManual")}</option>
                    <option value="recent">{t("sortRecent")}</option>
                    <option value="name">{t("sortName")}</option>
                  </select>
                  <div
                    className="view-toggle"
                    role="group"
                    aria-label={t("viewMode")}
                  >
                    <button
                      type="button"
                      className={`icon-button ${viewMode === "list" ? "active" : ""}`}
                      aria-label={t("listView")}
                      title={t("listView")}
                      aria-pressed={viewMode === "list"}
                      onClick={() => setViewMode("list")}
                    >
                      <ListIcon size={17} />
                    </button>
                    <button
                      type="button"
                      className={`icon-button ${viewMode === "grid" ? "active" : ""}`}
                      aria-label={t("gridView")}
                      title={t("gridView")}
                      aria-pressed={viewMode === "grid"}
                      onClick={() => setViewMode("grid")}
                    >
                      <LayoutGrid size={17} />
                    </button>
                  </div>
                  {!selectionMode ? (
                    <button
                      className="secondary select-toggle"
                      disabled={locked || !visible.length}
                      onClick={() => setSelectionMode(true)}
                    >
                      <CheckSquare size={16} />
                      {t("select")}
                    </button>
                  ) : (
                    <div className="selection-actions">
                      <span>
                        {t("selectedCount", { count: selected.size })}
                      </span>
                      <button
                        className="secondary"
                        disabled={!visible.length}
                        onClick={() =>
                          setSelected(
                            allSelected
                              ? new Set()
                              : new Set(visible.map((w) => w.id)),
                          )
                        }
                      >
                        {allSelected ? (
                          <Square size={16} />
                        ) : (
                          <CheckSquare size={16} />
                        )}
                        {t(allSelected ? "deselectAll" : "selectAll")}
                      </button>
                      <button
                        className="danger"
                        disabled={!selected.size || busy}
                        onClick={deleteSelected}
                      >
                        <Trash2 size={16} />
                        {t("deleteSelected")}
                      </button>
                      <button
                        className="secondary"
                        onClick={() => {
                          setSelectionMode(false);
                          setSelected(new Set());
                        }}
                      >
                        {t("cancelSelection")}
                      </button>
                    </div>
                  )}
                </div>
                {visible.length ? (
                  <>
                    {viewMode === "list" && (
                      <div className="list-header">
                        <span>{t("name")}</span>
                        <span>{t("lastOpened")}</span>
                      </div>
                    )}
                    <div
                      className={`workspace-list ${viewMode === "grid" ? "grid-view" : ""}`}
                    >
                      {visible.map((w) => (
                        <article
                          key={w.id}
                          className={`workspace-row ${selected.has(w.id) ? "row-selected" : ""} ${selectionMode ? "selection-mode" : ""}`}
                          aria-busy={opening === w.id}
                          aria-selected={
                            selectionMode ? selected.has(w.id) : undefined
                          }
                          onContextMenu={(e) =>
                            openContextMenu(e, {
                              kind: "workspace",
                              value: w,
                            })
                          }
                          onClick={(e) => {
                            if (busy) return;
                            if (selectionMode) {
                              toggleSelected(w.id);
                              return;
                            }
                            if (Date.now() < suppressRowClickUntil.current)
                              return;
                            if (
                              (e.target as Element).closest(
                                "button, details, a, input, select, textarea",
                              )
                            )
                              return;
                            void openWorkspace(w);
                          }}
                          draggable={!locked && !selectionMode}
                          onDragStart={(e) => {
                            if (selectionMode) return;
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
                          onDragOver={(e) => {
                            if (
                              !locked &&
                              !selectionMode &&
                              !query.trim() &&
                              e.dataTransfer.types.includes(
                                "application/x-harbor-workspace",
                              )
                            )
                              markDrop(
                                e,
                                dropPosition(e) === "before"
                                  ? "before"
                                  : "after",
                              );
                          }}
                          onDragLeave={clearDrop}
                          onDrop={(e) => {
                            const position = dropPosition(e);
                            const moved = e.dataTransfer.getData(
                              "application/x-harbor-workspace",
                            );
                            clearDrop(e);
                            if (
                              locked ||
                              selectionMode ||
                              query.trim() ||
                              !moved ||
                              moved === w.id
                            )
                              return;
                            e.preventDefault();
                            setSort("manual");
                            void persist({
                              ...c,
                              workspaces: reorder(
                                c.workspaces,
                                moved,
                                w.id,
                                position !== "before",
                              ),
                            });
                          }}
                        >
                          {selectionMode && (
                            <input
                              type="checkbox"
                              className="row-select"
                              checked={selected.has(w.id)}
                              aria-label={`${t("select")} ${w.name}`}
                              onClick={(e) => e.stopPropagation()}
                              onChange={() => toggleSelected(w.id)}
                            />
                          )}
                          <span
                            className={`workspace-symbol ${workspaceKind(w.target) !== "local" ? "remote-symbol" : ""} ${workspaceKind(w.target) === "web" ? "web-symbol" : ""}`}
                          >
                            {workspaceKind(w.target) === "web" ? (
                              <Globe size={23} />
                            ) : workspaceKind(w.target) === "remote" ? (
                              <Server size={23} />
                            ) : (
                              <Folder size={23} />
                            )}
                          </span>
                          <div className="workspace-copy">
                            <div className="workspace-name">
                              <button
                                onClick={() => void openWorkspace(w)}
                                disabled={busy || selectionMode}
                              >
                                {w.name}
                              </button>
                              <span className="kind-label">
                                {t(workspaceKind(w.target))}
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
                              {(w.openCount ?? 0) > 0 && (
                                <span
                                  className="workspace-open-count"
                                  title={t("leaderboard")}
                                >
                                  <Trophy size={11} />
                                  {w.openCount}
                                </span>
                              )}
                              {w.groupId && (
                                <button
                                  onClick={() =>
                                    navigate(`/group/${w.groupId}`)
                                  }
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
                          {!selectionMode && (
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
                                  onClick={() => advanceStatus(w)}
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
                                onClick={() => toggleFavorite(w)}
                              >
                                <Star
                                  size={17}
                                  fill={w.favorite ? "currentColor" : "none"}
                                />
                              </button>
                              {workspaceKind(w.target) !== "web" && (
                                <button
                                  className="icon-button terminal-button"
                                  disabled={busy}
                                  aria-label={`${t("openTerminal")} ${w.name}`}
                                  title={`${t("openTerminal")} ${w.name}`}
                                  onClick={() => void openTerminal(w)}
                                >
                                  {terminalOpening === w.id ? (
                                    <LoaderCircle className="spin" size={17} />
                                  ) : (
                                    <SquareTerminal size={17} />
                                  )}
                                </button>
                              )}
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
                                      setEditor({
                                        kind: "workspace",
                                        value: w,
                                      });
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
                                      copyTarget(w);
                                    }}
                                  >
                                    <Copy size={15} />
                                    {t("copyPath")}
                                  </button>
                                  {workspaceKind(w.target) !== "web" && (
                                    <button
                                      onClick={(e) => {
                                        e.currentTarget
                                          .closest("details")
                                          ?.removeAttribute("open");
                                        void openTerminal(w);
                                      }}
                                    >
                                      <SquareTerminal size={15} />
                                      {t("openTerminal")}
                                    </button>
                                  )}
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
                          )}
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
                        c.workspaces.length || query
                          ? "noResults"
                          : "emptyTitle",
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
                <BrandMark size="xs" />
              )}
              <span>{t(busy ? "saving" : "saved")}</span>
            </span>
            <SyncStatus
              language={language}
              onOpen={() => navigate("/settings")}
            />
            <button
              onClick={() => navigate("/settings")}
              title={diagnostics?.executable ?? t("notDetected")}
            >
              <span
                className={`status-app-mark ${diagnostics?.executable ? "ok" : ""}`}
              >
                <BrandMark size="xs" />
              </span>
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
      </div>
      {palette && !editor && !confirm && !quick && (
        <CommandPalette
          config={c}
          commands={quickCommands}
          busy={opening}
          onOpen={(workspace) => {
            setPalette(false);
            void openWorkspace(workspace);
          }}
          onClose={() => setPalette(false)}
        />
      )}
      {contextMenu && (
        <ContextMenu
          x={contextMenu.x}
          y={contextMenu.y}
          onClose={() => setContextMenu(null)}
        >
          {contextMenuBody()}
        </ContextMenu>
      )}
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
      {aiOpen && (
        <AiDrawer
          language={language}
          pageTitle={route === "/settings" ? t("settings") : title}
          workspaceCount={c.workspaces.length}
          groupCount={c.groups.length}
          tagCount={c.tags.length}
          onClose={() => setAiOpen(false)}
          onError={report}
          onConfigChange={applyAssistantConfig}
        />
      )}
      {!aiOpen && !palette && (
        <Pokeball label={t("aiAssistant")} onClick={openAssistant} />
      )}
    </div>
  );
}
