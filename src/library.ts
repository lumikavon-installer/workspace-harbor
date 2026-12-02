import type { Config, Group, Workspace, WorkspaceStatusFilter } from "./types";
export function reorder<T extends { id: string }>(
  items: T[],
  id: string,
  targetId: string,
  after: boolean,
): T[] {
  const item = items.find((entry) => entry.id === id);
  if (!item || id === targetId || !items.some((entry) => entry.id === targetId))
    return items;
  const result = items.filter((entry) => entry.id !== id);
  const index = result.findIndex((entry) => entry.id === targetId);
  result.splice(index + Number(after), 0, item);
  return result;
}
export function descendants(groups: Group[], id: string): Set<string> {
  const found = new Set([id]);
  let changed = true;
  while (changed) {
    changed = false;
    for (const g of groups)
      if (g.parentId && found.has(g.parentId) && !found.has(g.id)) {
        found.add(g.id);
        changed = true;
      }
  }
  return found;
}
export type WorkspaceKind = "local" | "remote" | "web";
export function workspaceKind(target: string): WorkspaceKind {
  return /^https?:\/\//i.test(target)
    ? "web"
    : target.includes("://")
      ? "remote"
      : "local";
}
export function groupPath(groups: Group[], id: string | null): string {
  const parts: string[] = [];
  const seen = new Set<string>();
  while (id && !seen.has(id)) {
    seen.add(id);
    const g = groups.find((g) => g.id === id);
    if (!g) break;
    parts.unshift(g.name);
    id = g.parentId;
  }
  return parts.join(" / ");
}
export function removeGroup(config: Config, id: string): Config {
  const parentId = config.groups.find((g) => g.id === id)?.parentId ?? null;
  return {
    ...config,
    groups: config.groups
      .filter((g) => g.id !== id)
      .map((g) => (g.parentId === id ? { ...g, parentId } : g)),
    workspaces: config.workspaces.map((w) =>
      w.groupId === id ? { ...w, groupId: parentId } : w,
    ),
  };
}
export function fuzzyScore(text: string, query: string): number {
  text = text.toLocaleLowerCase();
  query = query.toLocaleLowerCase();
  if (!query) return 1;
  let total = 0;
  for (const term of query.trim().split(/\s+/)) {
    const exact = text.indexOf(term);
    if (exact >= 0) {
      total += 100 + term.length * 4 - Math.min(exact, 60);
      continue;
    }
    let cursor = -1;
    let score = 0;
    for (const char of term) {
      const next = text.indexOf(char, cursor + 1);
      if (next < 0) return 0;
      score += next === cursor + 1 ? 8 : 1;
      cursor = next;
    }
    total += score;
  }
  return total;
}
export function searchWorkspaces(
  config: Config,
  query: string,
  status: WorkspaceStatusFilter = "all",
): Workspace[] {
  return config.workspaces
    .filter((w) => status === "all" || w.status === status)
    .map((w) => ({
      w,
      score: fuzzyScore(
        [
          w.name,
          w.target,
          groupPath(config.groups, w.groupId),
          ...w.tagIds.map(
            (id) => config.tags.find((t) => t.id === id)?.name ?? "",
          ),
        ].join(" "),
        query,
      ),
    }))
    .filter((x) => x.score > 0)
    .sort(
      (a, b) =>
        b.score - a.score ||
        Number(b.w.favorite) - Number(a.w.favorite) ||
        (b.w.lastOpened ?? "").localeCompare(a.w.lastOpened ?? ""),
    )
    .map((x) => x.w);
}
export function emptyConfig(): Config {
  return {
    schemaVersion: 3,
    revision: 0,
    workspaces: [],
    groups: [],
    tags: [],
    settings: {
      language: navigator.language.startsWith("zh") ? "zh" : "en",
      closeToTray: true,
      autostart: false,
      mainShortcut: "Alt+W",
      codePath: "",
      browserPath: "",
      theme: "system",
    },
  };
}
