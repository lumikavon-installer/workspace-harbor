import { useCallback, useEffect, useRef, useState } from "react";
import {
  Check,
  CircleAlert,
  LoaderCircle,
  RefreshCw,
  Send,
  Trash2,
  X,
} from "lucide-react";
import { api, desktop } from "../api";
import { errorMessage, translator } from "../i18n";
import type { AiAction, AiStatus, ChatMessage, Config } from "../types";
import { PokeballIcon } from "./PokeballIcon";

type Entry = ChatMessage & { operations?: string[] };

export function AiDrawer({
  language,
  pageTitle,
  workspaceCount,
  groupCount,
  tagCount,
  onClose,
  onError,
  onConfigChange,
}: {
  language: "en" | "zh";
  pageTitle: string;
  workspaceCount: number;
  groupCount: number;
  tagCount: number;
  onClose: () => void;
  onError: (e: unknown) => void;
  onConfigChange: (config: Config) => void;
}) {
  const t = translator(language);
  const [status, setStatus] = useState<AiStatus | null>(null);
  const [messages, setMessages] = useState<Entry[]>([]);
  const [draft, setDraft] = useState("");
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState("");
  const input = useRef<HTMLTextAreaElement>(null);
  const end = useRef<HTMLDivElement>(null);

  const loadStatus = useCallback(async () => {
    setStatus(null);
    try {
      setStatus(await api.aiStatus());
    } catch (e) {
      const message = errorMessage(e, language);
      setStatus({
        ready: false,
        model: null,
        baseUrl: null,
        error: { code: "ai_invalid_config", detail: message.detail },
        configPath: "~/.config/ai.yml",
      });
    }
  }, [language]);

  useEffect(() => {
    void loadStatus();
  }, [loadStatus]);
  useEffect(() => {
    input.current?.focus();
  }, [status?.ready]);
  useEffect(() => {
    const handler = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !document.querySelector("dialog[open]"))
        onClose();
    };
    window.addEventListener("keydown", handler);
    return () => window.removeEventListener("keydown", handler);
  }, [onClose]);
  useEffect(() => {
    end.current?.scrollIntoView({ block: "end" });
  }, [messages, busy, failure]);

  async function runActions(actions: AiAction[]) {
    for (const action of actions) {
      try {
        if (action.kind === "open") {
          const result = await api.open(action.workspaceId);
          onConfigChange(result.config);
        } else {
          await api.openTerminal(action.workspaceId);
        }
      } catch (e) {
        onError(e);
      }
    }
  }

  async function send() {
    const content = draft.trim();
    if (!content || busy || !status?.ready) return;
    const next: Entry[] = [...messages, { role: "user", content }];
    setMessages(next);
    setDraft("");
    setBusy(true);
    setFailure("");
    try {
      const reply = await api.aiChat(
        next.slice(-40).map(({ role, content }) => ({ role, content })),
        pageTitle,
        language,
      );
      if (reply.config) onConfigChange(reply.config);
      setMessages((old) => [
        ...old,
        {
          role: "assistant",
          content: reply.content,
          operations: reply.operations.length ? reply.operations : undefined,
        },
      ]);
      if (reply.actions.length) void runActions(reply.actions);
    } catch (e) {
      const message = errorMessage(e, language);
      setFailure(
        message.detail
          ? `${message.message} ${message.detail}`
          : message.message,
      );
      onError(e);
    } finally {
      setBusy(false);
      input.current?.focus();
    }
  }

  const suggestions = [
    t("aiSuggest1"),
    t("aiSuggest2"),
    t("aiSuggest3"),
    t("aiSuggest4"),
  ];
  return (
    <>
      <div className="ai-backdrop" aria-hidden="true" onMouseDown={onClose} />
      <aside
        className="ai-drawer"
        role="dialog"
        aria-modal="false"
        aria-label={t("aiAssistant")}
      >
        <header className="ai-header">
          <span className="ai-mark" aria-hidden="true">
            <PokeballIcon size={32} />
          </span>
          <div className="ai-heading">
            <strong>{t("aiAssistant")}</strong>
            <span>
              {status === null
                ? t("loading")
                : status.ready && status.model
                  ? `${t("aiModel")}: ${status.model}`
                  : t("aiConfigMissing")}
            </span>
          </div>
          <button
            className="icon-button"
            title={t("aiClear")}
            aria-label={t("aiClear")}
            disabled={!messages.length || busy}
            onClick={() => {
              setMessages([]);
              setFailure("");
            }}
          >
            <Trash2 size={17} />
          </button>
          <button
            className="icon-button"
            title={t("closeWindow")}
            aria-label={t("closeWindow")}
            onClick={onClose}
          >
            <X size={19} />
          </button>
        </header>

        {status && !status.ready && (
          <div className="ai-config-warning">
            <CircleAlert size={18} />
            <div>
              <strong>{t("aiConfigMissing")}</strong>
              <p>
                {status.error && errorMessage(status.error, language).message}
              </p>
              <code>{status.configPath || "~/.config/ai.yml"}</code>
              <p>{t("aiConfigHint")}</p>
              <button className="secondary" onClick={() => void loadStatus()}>
                <RefreshCw size={15} />
                {t("aiRefresh")}
              </button>
            </div>
          </div>
        )}

        <div className="ai-messages" aria-live="polite">
          {!messages.length && (
            <div className="ai-empty">
              <PokeballIcon size={62} />
              <strong>{t("aiGreeting")}</strong>
              <p className="ai-capability">{t("aiCapabilities")}</p>
              <p className="ai-library-line">
                {t("aiLibrarySummary", {
                  workspaces: workspaceCount,
                  groups: groupCount,
                  tags: tagCount,
                })}
              </p>
              <div className="ai-suggestions">
                {suggestions.map((s) => (
                  <button
                    key={s}
                    className="secondary"
                    disabled={!status?.ready || busy}
                    onClick={() => {
                      setDraft(s);
                      input.current?.focus();
                    }}
                  >
                    {s}
                  </button>
                ))}
              </div>
            </div>
          )}
          {messages.map((m, i) => (
            <div key={i} className={`ai-message ${m.role}`}>
              <span className="ai-message-text">{m.content}</span>
              {m.operations?.length ? (
                <ul className="ai-operations">
                  {m.operations.map((operation, index) => (
                    <li key={index}>
                      <Check size={13} />
                      <span>{operation}</span>
                    </li>
                  ))}
                </ul>
              ) : null}
            </div>
          ))}
          {busy && (
            <div className="ai-message assistant ai-busy">
              <LoaderCircle className="spin" size={15} />
              {t("aiThinking")}
            </div>
          )}
          {failure && (
            <div className="ai-failure" role="alert">
              <CircleAlert size={16} />
              <span>{failure}</span>
            </div>
          )}
          <div ref={end} />
        </div>

        <div className="ai-composer">
          <textarea
            ref={input}
            rows={3}
            maxLength={20000}
            value={draft}
            onChange={(e) => setDraft(e.target.value)}
            placeholder={t("aiPlaceholder")}
            disabled={!status?.ready || busy || !desktop}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey) {
                e.preventDefault();
                void send();
              }
            }}
          />
          <button
            className="primary"
            disabled={!draft.trim() || !status?.ready || busy}
            onClick={() => void send()}
          >
            {busy ? (
              <LoaderCircle className="spin" size={16} />
            ) : (
              <Send size={16} />
            )}
            {t("aiSend")}
          </button>
        </div>
        <footer className="ai-footer">
          <p className="ai-share-note">{t("aiShareDefault")}</p>
          <p>{t("aiToolNote")}</p>
          <p>{t("aiPrivacy")}</p>
        </footer>
      </aside>
    </>
  );
}
