import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactNode } from "react";
import {
  ArrowUpRight,
  Folder,
  Globe,
  LoaderCircle,
  Search,
  Server,
} from "lucide-react";
import { Modal } from "./Modal";
import { fuzzyScore, searchWorkspaces, workspaceKind } from "../library";
import { translator } from "../i18n";
import type { Config, Workspace } from "../types";

export interface QuickCommand {
  id: string;
  label: string;
  hint?: string;
  icon: ReactNode;
  run: () => void;
}

type CommandEntry = { kind: "command"; command: QuickCommand };
type WorkspaceEntry = { kind: "workspace"; workspace: Workspace };
type Entry = CommandEntry | WorkspaceEntry;

export function CommandPalette({
  config,
  commands,
  busy,
  onOpen,
  onClose,
}: {
  config: Config;
  commands: QuickCommand[];
  busy: string | null;
  onOpen: (workspace: Workspace) => void;
  onClose: () => void;
}) {
  const t = translator(config.settings.language);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const results = useRef<HTMLDivElement>(null);

  const filteredCommands = useMemo(
    () =>
      commands.filter(
        (command) =>
          !query.trim() ||
          fuzzyScore(`${command.label} ${command.hint ?? ""}`, query) > 0,
      ),
    [commands, query],
  );
  const filteredWorkspaces = useMemo(
    () => searchWorkspaces(config, query, "all").slice(0, query ? 20 : 8),
    [config, query],
  );
  const entries: Entry[] = [
    ...filteredCommands.map((command) => ({
      kind: "command" as const,
      command,
    })),
    ...filteredWorkspaces.map((workspace) => ({
      kind: "workspace" as const,
      workspace,
    })),
  ];
  const active = Math.min(selected, Math.max(0, entries.length - 1));
  useEffect(() => {
    setSelected(0);
  }, [query]);
  useEffect(() => {
    document
      .getElementById(`quick-menu-${active}`)
      ?.scrollIntoView({ block: "nearest" });
  }, [active]);

  function run(entry: Entry) {
    onClose();
    if (entry.kind === "command") entry.command.run();
    else onOpen(entry.workspace);
  }

  function workspaceSymbol(workspace: Workspace) {
    const kind = workspaceKind(workspace.target);
    return (
      <span
        className={`workspace-symbol ${kind !== "local" ? "remote-symbol" : ""}`}
      >
        {kind === "web" ? (
          <Globe size={20} />
        ) : kind === "remote" ? (
          <Server size={20} />
        ) : (
          <Folder size={20} />
        )}
      </span>
    );
  }

  const commandStart = 0;
  const workspaceStart = filteredCommands.length;
  return (
    <Modal
      title={t("quickMenu")}
      closeLabel={t("cancel")}
      onClose={onClose}
      className="quick-search command-palette"
    >
      <div className="command-input">
        <Search size={22} />
        <input
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("quickMenuPlaceholder")}
          role="combobox"
          aria-label={t("quickMenu")}
          aria-autocomplete="list"
          aria-expanded="true"
          aria-controls="quick-menu-results"
          aria-activedescendant={
            entries.length ? `quick-menu-${active}` : undefined
          }
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setSelected(
                (index) =>
                  (index + (e.key === "ArrowDown" ? 1 : -1) + entries.length) %
                  Math.max(1, entries.length),
              );
            }
            if (e.key === "Enter" && entries[active]) {
              e.preventDefault();
              run(entries[active]);
            }
          }}
        />
      </div>
      <div
        id="quick-menu-results"
        ref={results}
        role="listbox"
        aria-label={t("quickMenu")}
        className="command-results"
      >
        {filteredCommands.length > 0 && (
          <div className="command-section-label">{t("commands")}</div>
        )}
        {filteredCommands.map((command, index) => (
          <button
            key={command.id}
            type="button"
            role="option"
            id={`quick-menu-${commandStart + index}`}
            aria-selected={active === commandStart + index}
            className={`command-result ${active === commandStart + index ? "selected" : ""}`}
            onMouseMove={() => setSelected(commandStart + index)}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => run({ kind: "command", command })}
          >
            <span className="command-icon">{command.icon}</span>
            <span className="result-copy">
              <strong>{command.label}</strong>
              {command.hint && <span>{command.hint}</span>}
            </span>
          </button>
        ))}
        {filteredWorkspaces.length > 0 && (
          <div className="command-section-label">{t("workspaces")}</div>
        )}
        {filteredWorkspaces.map((workspace, index) => (
          <button
            key={workspace.id}
            type="button"
            role="option"
            id={`quick-menu-${workspaceStart + index}`}
            aria-selected={active === workspaceStart + index}
            className={`command-result ${active === workspaceStart + index ? "selected" : ""}`}
            onMouseMove={() => setSelected(workspaceStart + index)}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => run({ kind: "workspace", workspace })}
          >
            {workspaceSymbol(workspace)}
            <span className="result-copy">
              <strong>{workspace.name}</strong>
              <span>{workspace.target}</span>
            </span>
            {busy === workspace.id ? (
              <LoaderCircle className="spin" size={18} />
            ) : (
              <ArrowUpRight size={18} />
            )}
          </button>
        ))}
        {entries.length === 0 && (
          <div className="command-empty">
            <Search size={28} />
            <strong>{t("noResults")}</strong>
            <p>{t("noResultsBody")}</p>
          </div>
        )}
      </div>
      <footer className="command-footer">
        {t("keyboardHint")}
        <span>{entries.length}</span>
      </footer>
    </Modal>
  );
}
