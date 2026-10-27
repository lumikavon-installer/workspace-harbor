import { useState } from "react";
import type { FormEvent } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import { FolderOpen, File, LoaderCircle } from "lucide-react";
import { Modal } from "./Modal";
import { translator } from "../i18n";
import { descendants, groupPath } from "../library";
import { desktop } from "../api";
import type { Config, Group, Tag, Workspace } from "../types";
import { workspaceStatuses } from "../types";

export type Editor =
  | { kind: "workspace"; value: Workspace }
  | { kind: "group"; value: Group }
  | { kind: "tag"; value: Tag };
export function Editors({
  editor,
  config,
  busy,
  onSave,
  onClose,
  onError,
}: {
  editor: Editor;
  config: Config;
  busy: boolean;
  onSave: (config: Config) => Promise<boolean>;
  onClose: () => void;
  onError: (e: unknown) => void;
}) {
  const [value, setValue] = useState(editor.value);
  const [error, setError] = useState("");
  const t = translator(config.settings.language);
  const exists = (
    editor.kind === "workspace"
      ? config.workspaces
      : editor.kind === "group"
        ? config.groups
        : config.tags
  ).some((x) => x.id === editor.value.id);
  const dirty = JSON.stringify(value) !== JSON.stringify(editor.value);
  const close = () => {
    if (!busy && (!dirty || window.confirm(t("unsaved")))) onClose();
  };
  const change = (patch: object) => setValue((v) => ({ ...v, ...patch }));
  async function browse(directory: boolean) {
    if (!desktop) return onError({ code: "preview" });
    try {
      const result = await open({
        directory,
        multiple: false,
        filters: directory
          ? undefined
          : [{ name: "VS Code workspace", extensions: ["code-workspace"] }],
      });
      if (typeof result === "string") {
        const name =
          result
            .replace(/\\/g, "/")
            .split("/")
            .filter(Boolean)
            .pop()
            ?.replace(/\.code-workspace$/, "") ?? "";
        change({ target: result, ...(!value.name ? { name } : {}) });
      }
    } catch (e) {
      onError(e);
    }
  }
  async function submit(e: FormEvent) {
    e.preventDefault();
    setError("");
    const name = value.name.trim();
    if (!name) return setError(t("required"));
    let next = { ...config };
    if (editor.kind === "workspace") {
      const w = {
        ...(value as Workspace),
        name,
        target: (value as Workspace).target.trim(),
      };
      if (!w.target) return setError(t("required"));
      const key = (s: string) => {
        const normalized = s.replace(/\\/g, "/").replace(/\/$/, "");
        return navigator.userAgent.includes("Windows") && !s.includes("://")
          ? normalized.toLowerCase()
          : normalized;
      };
      if (
        config.workspaces.some(
          (other) => other.id !== w.id && key(other.target) === key(w.target),
        )
      )
        return setError(t("duplicate"));
      next.workspaces = exists
        ? config.workspaces.map((other) => (other.id === w.id ? w : other))
        : [...config.workspaces, w];
    } else if (editor.kind === "group") {
      const g = { ...(value as Group), name };
      if (
        config.groups.some(
          (other) =>
            other.id !== g.id &&
            other.parentId === g.parentId &&
            other.name.toLowerCase() === name.toLowerCase(),
        )
      )
        return setError(t("duplicateName"));
      next.groups = exists
        ? config.groups.map((other) => (other.id === g.id ? g : other))
        : [...config.groups, g];
    } else {
      const tag = { ...(value as Tag), name };
      if (
        config.tags.some(
          (other) =>
            other.id !== tag.id &&
            other.name.toLowerCase() === name.toLowerCase(),
        )
      )
        return setError(t("duplicateName"));
      next.tags = exists
        ? config.tags.map((other) => (other.id === tag.id ? tag : other))
        : [...config.tags, tag];
    }
    if (await onSave(next)) onClose();
  }
  const title =
    editor.kind === "workspace"
      ? t(exists ? "editWorkspace" : "addWorkspace")
      : editor.kind === "group"
        ? t(exists ? "editGroup" : "addGroup")
        : t(exists ? "editTag" : "addTag");
  const forbidden =
    editor.kind === "group"
      ? descendants(config.groups, value.id)
      : new Set<string>();
  return (
    <Modal title={title} onClose={close} closeLabel={t("cancel")}>
      <form onSubmit={submit}>
        <div className="form-body">
          <label>
            {t("name")}
            <input
              autoFocus
              required
              maxLength={editor.kind === "workspace" ? 120 : 60}
              value={value.name}
              onChange={(e) => change({ name: e.target.value })}
            />
          </label>
          {editor.kind === "workspace" && (
            <>
              <label>
                {t("target")}
                <input
                  required
                  maxLength={8192}
                  spellCheck={false}
                  className="path-input"
                  value={(value as Workspace).target}
                  onChange={(e) => change({ target: e.target.value })}
                  aria-describedby="target-help"
                />
              </label>
              <div className="button-row">
                <button
                  type="button"
                  className="secondary"
                  onClick={() => void browse(true)}
                >
                  <FolderOpen size={16} />
                  {t("browseFolder")}
                </button>
                <button
                  type="button"
                  className="secondary"
                  onClick={() => void browse(false)}
                >
                  <File size={16} />
                  {t("browseFile")}
                </button>
              </div>
              <p className="help" id="target-help">
                {t("targetHint")}
              </p>
              <label>
                {t("workspaceStatus")}
                <select
                  value={(value as Workspace).status}
                  onChange={(e) => change({ status: e.target.value })}
                >
                  {workspaceStatuses.map((status) => (
                    <option key={status} value={status}>
                      {t(status)}
                    </option>
                  ))}
                </select>
              </label>
              <label>
                {t("group")}
                <select
                  value={(value as Workspace).groupId ?? ""}
                  onChange={(e) => change({ groupId: e.target.value || null })}
                >
                  <option value="">{t("noGroup")}</option>
                  {config.groups.map((g) => (
                    <option key={g.id} value={g.id}>
                      {groupPath(config.groups, g.id)}
                    </option>
                  ))}
                </select>
              </label>
              <fieldset className="tag-picker">
                <legend>{t("selectedTags")}</legend>
                {config.tags.length ? (
                  config.tags.map((tag) => (
                    <label key={tag.id} className="tag-option">
                      <input
                        type="checkbox"
                        checked={(value as Workspace).tagIds.includes(tag.id)}
                        onChange={(e) =>
                          change({
                            tagIds: e.target.checked
                              ? [...(value as Workspace).tagIds, tag.id]
                              : (value as Workspace).tagIds.filter(
                                  (id) => id !== tag.id,
                                ),
                          })
                        }
                      />
                      <i style={{ background: tag.color }} />
                      {tag.name}
                    </label>
                  ))
                ) : (
                  <span className="help">{t("noTags")}</span>
                )}
              </fieldset>
              <label>
                {t("notes")}
                <textarea
                  rows={3}
                  maxLength={10000}
                  value={(value as Workspace).notes}
                  onChange={(e) => change({ notes: e.target.value })}
                />
              </label>
              <label className="check-label">
                <input
                  type="checkbox"
                  checked={(value as Workspace).favorite}
                  onChange={(e) => change({ favorite: e.target.checked })}
                />
                {t("favorite")}
              </label>
            </>
          )}
          {editor.kind === "group" && (
            <>
              <label>
                {t("parent")}
                <select
                  value={(value as Group).parentId ?? ""}
                  onChange={(e) => change({ parentId: e.target.value || null })}
                >
                  <option value="">{t("root")}</option>
                  {config.groups
                    .filter((g) => !forbidden.has(g.id))
                    .map((g) => (
                      <option key={g.id} value={g.id}>
                        {groupPath(config.groups, g.id)}
                      </option>
                    ))}
                </select>
              </label>
              <p className="help">{t("newGroupHint")}</p>
            </>
          )}
          {editor.kind === "tag" && (
            <label>
              {t("color")}
              <input
                type="color"
                value={(value as Tag).color}
                onChange={(e) => change({ color: e.target.value })}
              />
            </label>
          )}
          {error && (
            <p role="alert" className="inline-error">
              {error}
            </p>
          )}
        </div>
        <footer className="modal-footer">
          <button
            type="button"
            className="secondary"
            onClick={close}
            disabled={busy}
          >
            {t("cancel")}
          </button>
          <button className="primary" disabled={busy}>
            {busy && <LoaderCircle size={16} className="spin" />}
            {t(busy ? "saving" : "save")}
          </button>
        </footer>
      </form>
    </Modal>
  );
}
