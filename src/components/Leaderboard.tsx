import {
  ArrowUpRight,
  Folder,
  Globe,
  LoaderCircle,
  Server,
  SquareTerminal,
  Trophy,
} from "lucide-react";
import { groupPath, workspaceKind } from "../library";
import { translator } from "../i18n";
import type { Config, Workspace } from "../types";

export function Leaderboard({
  config,
  busy,
  onOpen,
  onTerminal,
}: {
  config: Config;
  busy: string | null;
  onOpen: (workspace: Workspace) => void;
  onTerminal: (workspace: Workspace) => void;
}) {
  const t = translator(config.settings.language);
  const ranked = [...config.workspaces]
    .filter((workspace) => (workspace.openCount ?? 0) > 0)
    .sort(
      (a, b) =>
        (b.openCount ?? 0) - (a.openCount ?? 0) ||
        (b.lastOpened ?? "").localeCompare(a.lastOpened ?? "") ||
        a.name.localeCompare(b.name, config.settings.language),
    )
    .slice(0, 50);
  return (
    <div className="workspace-page leaderboard-page">
      <header className="page-heading">
        <div>
          <h1>{t("leaderboard")}</h1>
          <p>{t("leaderboardHint")}</p>
        </div>
        <span className="leaderboard-emblem" aria-hidden="true">
          <Trophy size={30} />
        </span>
      </header>
      {ranked.length ? (
        <div className="leaderboard-list">
          {ranked.map((workspace, index) => {
            const kind = workspaceKind(workspace.target);
            return (
              <article
                key={workspace.id}
                className="leaderboard-row"
                aria-busy={busy === workspace.id}
                onClick={(event) => {
                  if (
                    (event.target as Element).closest(
                      "button, a, input, select, textarea",
                    )
                  )
                    return;
                  void onOpen(workspace);
                }}
              >
                <span
                  className={`leaderboard-rank ${index < 3 ? `rank-${index + 1}` : ""}`}
                >
                  {index + 1}
                </span>
                <span
                  className={`workspace-symbol ${kind !== "local" ? "remote-symbol" : ""} ${kind === "web" ? "web-symbol" : ""}`}
                >
                  {kind === "web" ? (
                    <Globe size={22} />
                  ) : kind === "remote" ? (
                    <Server size={22} />
                  ) : (
                    <Folder size={22} />
                  )}
                </span>
                <div className="leaderboard-copy">
                  <strong>{workspace.name}</strong>
                  <span>{workspace.target}</span>
                  <small>
                    {groupPath(config.groups, workspace.groupId) ||
                      t("noGroup")}
                    {workspace.status !== "development"
                      ? ` · ${t(workspace.status)}`
                      : ""}
                  </small>
                </div>
                <span className="leaderboard-count">
                  <strong>{workspace.openCount}</strong>
                  <small>{t("opens")}</small>
                </span>
                <div className="row-actions">
                  {kind !== "web" && (
                    <button
                      className="icon-button terminal-button"
                      disabled={busy === workspace.id}
                      aria-label={`${t("openTerminal")} ${workspace.name}`}
                      title={t("openTerminal")}
                      onClick={() => void onTerminal(workspace)}
                    >
                      {busy === workspace.id ? (
                        <LoaderCircle className="spin" size={17} />
                      ) : (
                        <SquareTerminal size={17} />
                      )}
                    </button>
                  )}
                  <button
                    className="open-button"
                    disabled={busy === workspace.id}
                    onClick={() => void onOpen(workspace)}
                  >
                    {busy === workspace.id ? (
                      <LoaderCircle className="spin" size={16} />
                    ) : (
                      <ArrowUpRight size={16} />
                    )}
                    <span>{t("open")}</span>
                  </button>
                </div>
              </article>
            );
          })}
        </div>
      ) : (
        <div className="empty-state">
          <div className="empty-illustration">
            <Trophy size={42} />
          </div>
          <h2>{t("leaderboardEmpty")}</h2>
          <p>{t("leaderboardEmptyBody")}</p>
        </div>
      )}
    </div>
  );
}
