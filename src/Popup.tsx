import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import {
  api,
  applyIssue,
  errorText,
  Issue,
  Mode,
  MODES,
  prettyPart,
  Report,
  Selection,
  Style,
} from "./api";

type IssueState = "open" | "accepted" | "skipped";

const STYLES: { id: Style; label: string }[] = [
  { id: "direct", label: "Direct" },
  { id: "warm", label: "Warm" },
  { id: "short", label: "Short" },
];

function scoreColor(n: number) {
  if (n >= 85) return "var(--good)";
  if (n >= 65) return "var(--ok)";
  return "var(--bad)";
}

function ScoreRing({ value }: { value: number }) {
  const r = 26;
  const c = 2 * Math.PI * r;
  return (
    <svg width="68" height="68" viewBox="0 0 68 68" aria-label={`Score ${value}`}>
      <circle cx="34" cy="34" r={r} fill="none" stroke="var(--line)" strokeWidth="7" />
      <circle
        cx="34"
        cy="34"
        r={r}
        fill="none"
        stroke={scoreColor(value)}
        strokeWidth="7"
        strokeLinecap="round"
        strokeDasharray={`${(value / 100) * c} ${c}`}
        transform="rotate(-90 34 34)"
      />
      <text x="34" y="40" textAnchor="middle" className="ring-num">
        {value}
      </text>
    </svg>
  );
}

export default function Popup() {
  const [original, setOriginal] = useState("");
  const [working, setWorking] = useState("");
  const [mode, setMode] = useState<Mode>("general");
  const [report, setReport] = useState<Report | null>(null);
  const [states, setStates] = useState<IssueState[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const [rewrite, setRewrite] = useState<{ style: Style; text: string } | null>(null);
  const [rewriting, setRewriting] = useState<Style | null>(null);
  const [applying, setApplying] = useState(false);
  const requestId = useRef(0);
  const lastSelection = useRef("");

  const runCheck = useCallback(async (text: string, m: Mode) => {
    const id = ++requestId.current;
    setReport(null);
    setStates([]);
    setRewrite(null);
    setError("");
    if (!text.trim()) {
      setLoading(false);
      return;
    }
    setLoading(true);
    try {
      const r = await api.check(text, m);
      if (id !== requestId.current) return; // a newer check started
      setReport(r);
      setStates(r.issues.map(() => "open"));
    } catch (e) {
      if (id === requestId.current) setError(errorText(e));
    } finally {
      if (id === requestId.current) setLoading(false);
    }
  }, []);

  const receive = useCallback(
    (sel: Selection) => {
      lastSelection.current = sel.text;
      setOriginal(sel.text);
      setWorking(sel.text);
      setMode(sel.mode);
      setApplying(false);
      runCheck(sel.text, sel.mode);
    },
    [runCheck]
  );

  // New selections arrive as events; the first one may arrive before we listen,
  // so also ask for the latest on load.
  useEffect(() => {
    const un = listen<Selection>("toniq:selection", (e) => receive(e.payload));
    api.getPending().then((sel) => {
      if (sel && sel.text !== lastSelection.current) receive(sel);
    });
    return () => {
      un.then((f) => f());
    };
  }, [receive]);

  const close = useCallback(() => {
    requestId.current++;
    api.closePopup();
  }, []);

  const changed = working !== original;

  const applyNow = useCallback(async () => {
    if (!changed || applying) return;
    setApplying(true);
    try {
      await api.apply(working);
    } catch (e) {
      setError(errorText(e));
      setApplying(false);
    }
  }, [changed, applying, working]);

  // Hide when the user clicks back into another app.
  useEffect(() => {
    const onBlur = () => {
      setTimeout(() => {
        if (!document.hasFocus() && !applying) api.closePopup();
      }, 150);
    };
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  }, [applying]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        close();
      } else if (e.key === "Enter" && !e.shiftKey && !(e.target instanceof HTMLTextAreaElement)) {
        e.preventDefault();
        applyNow();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [close, applyNow]);

  const switchMode = async (m: Mode) => {
    if (m === mode) return;
    setMode(m);
    try {
      const view = await api.getSettings();
      await api.saveSettings({ ...view.settings, mode: m });
    } catch {
      /* the mode still applies to this check */
    }
    setWorking(original);
    runCheck(original, m);
  };

  const accept = (i: number, issue: Issue) => {
    setWorking((w) => applyIssue(w, issue));
    setStates((s) => s.map((v, j) => (j === i ? "accepted" : v)));
  };

  const skip = (i: number) => setStates((s) => s.map((v, j) => (j === i ? "skipped" : v)));

  const acceptAll = () => {
    if (!report) return;
    let w = working;
    report.issues.forEach((issue, i) => {
      if (states[i] === "open") w = applyIssue(w, issue);
    });
    setWorking(w);
    setStates((s) => s.map((v) => (v === "open" ? "accepted" : v)));
  };

  const doRewrite = async (style: Style) => {
    setRewriting(style);
    setError("");
    try {
      const text = await api.rewrite(original, mode, style);
      setRewrite({ style, text });
    } catch (e) {
      setError(errorText(e));
    } finally {
      setRewriting(null);
    }
  };

  const useRewrite = () => {
    if (!rewrite) return;
    setWorking(rewrite.text);
    setStates((s) => s.map(() => "skipped"));
  };

  const openCount = states.filter((s) => s === "open").length;
  const empty = !original.trim();

  return (
    <div className="popup">
      <header className="bar" data-tauri-drag-region>
        <div className="brand" data-tauri-drag-region>
          <span className="logo-dot" />
          TONIQ
        </div>
        <div className="seg">
          {MODES.map((m) => (
            <button key={m.id} className={m.id === mode ? "on" : ""} onClick={() => switchMode(m.id)}>
              {m.label}
            </button>
          ))}
        </div>
        <button className="icon" title="Settings" onClick={() => api.openSettings()}>
          ⚙
        </button>
        <button className="icon" title="Close (Esc)" onClick={close}>
          ✕
        </button>
      </header>

      <main className="body">
        {empty && (
          <div className="empty">
            <p className="big">Highlight some text first.</p>
            <p>Select text in any app, then click the TONIQ button or press your TONIQ hotkey.</p>
          </div>
        )}

        {!empty && loading && (
          <div className="loading">
            <div className="spinner" />
            Checking your {mode === "general" ? "writing" : mode} text…
          </div>
        )}

        {error && <div className="error">{error}</div>}

        {report && (
          <>
            <section className="score">
              <ScoreRing value={report.overall} />
              <div className="score-side">
                <p className="summary">{report.summary}</p>
                <div className="parts">
                  {report.parts.map((p) => (
                    <div key={p.name} className="part">
                      <span>{prettyPart(p.name)}</span>
                      <div className="track">
                        <div className="fill" style={{ width: `${p.value}%`, background: scoreColor(p.value) }} />
                      </div>
                      <b>{p.value}</b>
                    </div>
                  ))}
                </div>
              </div>
            </section>

            <section className="issues">
              <div className="row-head">
                <h3>{report.issues.length === 0 ? "No issues found" : `${report.issues.length} suggestions`}</h3>
                {openCount > 1 && (
                  <button className="link" onClick={acceptAll}>
                    Accept all
                  </button>
                )}
              </div>
              {report.issues.map((issue, i) => (
                <article key={i} className={`issue ${states[i]}`}>
                  <span className={`chip ${issue.category}`}>{issue.category}</span>
                  <p className="change">
                    <del>{issue.original}</del>
                    <span className="arrow">→</span>
                    <ins>{issue.suggestion}</ins>
                  </p>
                  <p className="why">{issue.explanation}</p>
                  {states[i] === "open" ? (
                    <div className="actions">
                      <button className="small primary" onClick={() => accept(i, issue)}>
                        Accept
                      </button>
                      <button className="small" onClick={() => skip(i)}>
                        Skip
                      </button>
                    </div>
                  ) : (
                    <p className="done">{states[i] === "accepted" ? "✓ Accepted" : "Skipped"}</p>
                  )}
                </article>
              ))}
            </section>
          </>
        )}

        {!empty && !loading && (
          <section className="rewrite">
            <h3>Rewrite the whole thing</h3>
            <div className="styles">
              {STYLES.map((s) => (
                <button key={s.id} className="small" disabled={rewriting !== null} onClick={() => doRewrite(s.id)}>
                  {rewriting === s.id ? "Writing…" : s.label}
                </button>
              ))}
            </div>
            {rewrite && (
              <div className="rewrite-box">
                <p className="rewrite-text">{rewrite.text}</p>
                <button className="small primary" onClick={useRewrite}>
                  Use this version
                </button>
              </div>
            )}
          </section>
        )}

        {changed && (
          <section className="preview">
            <h3>Your text after changes</h3>
            <textarea value={working} onChange={(e) => setWorking(e.target.value)} rows={5} />
          </section>
        )}
      </main>

      {!empty && (
        <footer className="foot">
          <button className="ghost" onClick={() => navigator.clipboard.writeText(working)}>
            Copy
          </button>
          <button className="primary" disabled={!changed || applying} onClick={applyNow}>
            {applying ? "Replacing…" : "Replace text  ⏎"}
          </button>
        </footer>
      )}
    </div>
  );
}
