import { useEffect, useMemo, useRef, useState } from "react";
import {
  ArrowUpRight,
  Search,
  Folder,
  Globe,
  Server,
  LoaderCircle,
} from "lucide-react";
import { Modal } from "./Modal";
import { groupPath, searchWorkspaces, workspaceKind } from "../library";
import { translator } from "../i18n";
import type { Config, Workspace } from "../types";
export function QuickSearch({
  config,
  busy,
  onOpen,
  onClose,
}: {
  config: Config;
  busy: string | null;
  onOpen: (w: Workspace) => void;
  onClose: () => void;
}) {
  const t = translator(config.settings.language);
  const [query, setQuery] = useState("");
  const [selected, setSelected] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  const results = useMemo(
    () => searchWorkspaces(config, query).slice(0, 100),
    [config, query],
  );
  const active = Math.min(selected, Math.max(0, results.length - 1));
  useEffect(() => {
    document
      .getElementById(`result-${active}`)
      ?.scrollIntoView({ block: "nearest" });
  }, [active]);
  return (
    <Modal
      title={t("search")}
      closeLabel={t("cancel")}
      onClose={onClose}
      className="quick-search"
    >
      <div className="command-input">
        <Search size={22} />
        <input
          ref={input}
          autoFocus
          value={query}
          onChange={(e) => {
            setQuery(e.target.value);
            setSelected(0);
          }}
          placeholder={t("quickPlaceholder")}
          role="combobox"
          aria-label={t("search")}
          aria-autocomplete="list"
          aria-expanded="true"
          aria-controls="search-results"
          aria-activedescendant={
            results.length ? `result-${active}` : undefined
          }
          onKeyDown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setSelected(
                (i) =>
                  (i + (e.key === "ArrowDown" ? 1 : -1) + results.length) %
                  Math.max(1, results.length),
              );
            }
            if (e.key === "Enter" && results[active] && !busy) {
              e.preventDefault();
              onOpen(results[active]);
            }
          }}
        />
      </div>
      <div
        id="search-results"
        role="listbox"
        aria-label={t("search")}
        className="command-results"
      >
        {results.length ? (
          results.map((w, i) => (
            <div
              role="option"
              aria-selected={active === i}
              id={`result-${i}`}
              key={w.id}
              className={`command-result ${active === i ? "selected" : ""}`}
              onMouseMove={() => setSelected(i)}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => !busy && onOpen(w)}
            >
              <span className="workspace-symbol">
                {workspaceKind(w.target) === "web" ? (
                  <Globe size={20} />
                ) : workspaceKind(w.target) === "remote" ? (
                  <Server size={20} />
                ) : (
                  <Folder size={20} />
                )}
              </span>
              <span className="result-copy">
                <strong>{w.name}</strong>
                <span>{groupPath(config.groups, w.groupId) || w.target}</span>
              </span>
              {busy === w.id ? (
                <LoaderCircle className="spin" size={18} />
              ) : (
                <ArrowUpRight size={18} />
              )}
            </div>
          ))
        ) : (
          <div className="command-empty">
            <Search size={28} />
            <strong>{t("noResults")}</strong>
            <p>
              {t(config.workspaces.length ? "noResultsBody" : "quickEmpty")}
            </p>
          </div>
        )}
      </div>
      <footer className="command-footer">
        {t("keyboardHint")}
        <span>{results.length}</span>
      </footer>
    </Modal>
  );
}
