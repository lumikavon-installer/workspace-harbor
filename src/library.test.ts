import { describe, expect, it } from "vitest";
import {
  descendants,
  fuzzyScore,
  groupPath,
  reorder,
  removeGroup,
  searchWorkspaces,
  workspaceKind,
} from "./library";
import type { Config, Workspace } from "./types";
const workspace = (
  id: string,
  name: string,
  groupId: string | null,
  tagIds: string[] = [],
): Workspace => ({
  id,
  name,
  groupId,
  tagIds,
  target: `vscode-remote://ssh-remote+dev/home/${id}`,
  favorite: false,
  status: "development",
  notes: "",
  lastOpened: null,
  openCount: 0,
});
const config: Config = {
  schemaVersion: 3,
  revision: 0,
  settings: {
    language: "en",
    theme: "system",
    autostart: false,
    closeToTray: true,
    codePath: "",
    browserPath: "",
    mainShortcut: "",
  },
  groups: [
    { id: "a", name: "Product", parentId: null },
    { id: "b", name: "Client", parentId: "a" },
    { id: "c", name: "Mobile", parentId: "b" },
  ],
  tags: [{ id: "t", name: "TypeScript", color: "#245b85" }],
  workspaces: [
    workspace("w1", "Harbor client", "b", ["t"]),
    workspace("w2", "API", "a"),
    workspace("w3", "Phone", "c"),
  ],
};
describe("library operations", () => {
  it("moves entries before or after a target while preserving other entries", () => {
    expect(
      reorder(config.workspaces, "w3", "w1", false).map((w) => w.id),
    ).toEqual(["w3", "w1", "w2"]);
    expect(
      reorder(config.workspaces, "w1", "w3", true).map((w) => w.id),
    ).toEqual(["w2", "w3", "w1"]);
    expect(reorder(config.groups, "a", "missing", true)).toBe(config.groups);
  });
  it("keeps all entries and lifts direct children when deleting a group", () => {
    const next = removeGroup(config, "b");
    expect(next.workspaces).toHaveLength(3);
    expect(next.workspaces.find((w) => w.id === "w1")?.groupId).toBe("a");
    expect(next.groups.find((g) => g.id === "c")?.parentId).toBe("a");
    expect(config.groups).toHaveLength(3);
  });
  it("finds all descendants and full paths", () => {
    expect([...descendants(config.groups, "a")]).toEqual(["a", "b", "c"]);
    expect(groupPath(config.groups, "c")).toBe("Product / Client / Mobile");
  });
  it("matches group names, tags, URI, fuzzy words and mixed case", () => {
    expect(searchWorkspaces(config, "typescript").map((w) => w.id)).toEqual([
      "w1",
    ]);
    expect(searchWorkspaces(config, "prd clnt").map((w) => w.id)).toEqual([
      "w1",
      "w3",
    ]);
    expect(searchWorkspaces(config, "ssh-remote dev")).toHaveLength(3);
    expect(fuzzyScore("Harbor Client", "hbr clnt")).toBeGreaterThan(0);
    expect(fuzzyScore("Harbor Client", "zzq")).toBe(0);
  });
  it("handles corrupt cyclic input without looping", () => {
    expect(
      groupPath(
        [
          { id: "a", name: "A", parentId: "b" },
          { id: "b", name: "B", parentId: "a" },
        ],
        "a",
      ),
    ).toBe("B / A");
  });
  it("classifies local, remote and web targets", () => {
    expect(workspaceKind("C:\\projects\\app")).toBe("local");
    expect(workspaceKind("vscode://vscode-remote/ssh-remote+host/app")).toBe(
      "remote",
    );
    expect(workspaceKind("https://example.com/app")).toBe("web");
    expect(workspaceKind("HTTP://example.com")).toBe("web");
  });
  it("filters each status without restricting global quick search", () => {
    const c: Config = {
      ...config,
      workspaces: [
        config.workspaces[0],
        { ...config.workspaces[1], status: "maintenance" },
        { ...config.workspaces[2], status: "archived" },
      ],
    };
    expect(searchWorkspaces(c, "", "development").map((w) => w.id)).toEqual([
      "w1",
    ]);
    expect(searchWorkspaces(c, "", "maintenance").map((w) => w.id)).toEqual([
      "w2",
    ]);
    expect(searchWorkspaces(c, "", "archived").map((w) => w.id)).toEqual([
      "w3",
    ]);
    expect(searchWorkspaces(c, "", "all")).toHaveLength(3);
    expect(searchWorkspaces(c, "Phone").map((w) => w.id)).toEqual(["w3"]);
    expect(searchWorkspaces(c, "Phone", "development")).toEqual([]);
    expect(
      searchWorkspaces(c, "typescript", "development").map((w) => w.id),
    ).toEqual(["w1"]);
  });
});
