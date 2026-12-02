export const workspaceStatuses = [
  "development",
  "maintenance",
  "archived",
] as const;
export type WorkspaceStatus = (typeof workspaceStatuses)[number];
export type WorkspaceStatusFilter = WorkspaceStatus | "all";

export interface Workspace {
  id: string;
  name: string;
  target: string;
  groupId: string | null;
  tagIds: string[];
  notes: string;
  lastOpened: string | null;
  favorite: boolean;
  status: WorkspaceStatus;
  openCount: number;
}
export interface Group {
  id: string;
  name: string;
  parentId: string | null;
}
export interface Tag {
  id: string;
  name: string;
  color: string;
}
export interface Settings {
  language: "en" | "zh";
  closeToTray: boolean;
  autostart: boolean;
  mainShortcut: string;
  codePath: string;
  browserPath: string;
  theme: "system" | "light" | "dark";
}
export interface Config {
  schemaVersion: number;
  revision: number;
  updatedAt?: string;
  workspaces: Workspace[];
  groups: Group[];
  tags: Tag[];
  settings: Settings;
}
export interface AppError {
  code: string;
  detail: string;
}
export interface Snapshot {
  config: Config;
  warnings: AppError[];
  configPath: string;
  readOnly: boolean;
}
export interface Instance {
  pid: number;
  title: string;
  targets: string[];
  windowId: string | null;
}
export interface Diagnostics {
  executable: string | null;
  instances: Instance[];
  platform: string;
  activation: string;
}
export interface ChatMessage {
  role: "user" | "assistant";
  content: string;
}
export interface AiStatus {
  ready: boolean;
  model: string | null;
  baseUrl: string | null;
  error: AppError | null;
  configPath: string;
}
export interface AiAction {
  kind: "open" | "terminal";
  workspaceId: string;
  name: string;
}
export interface AiReply {
  content: string;
  model: string;
  config: Config | null;
  operations: string[];
  actions: AiAction[];
}
