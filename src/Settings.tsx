import { useEffect, useState } from "react";
import { api, errorText, Mode, MODES, SettingsView } from "./api";

export default function SettingsPage() {
  const [view, setView] = useState<SettingsView | null>(null);
  const [key, setKey] = useState("");
  const [showKey, setShowKey] = useState(false);
  const [status, setStatus] = useState<{ kind: "ok" | "err" | "info"; text: string } | null>(null);
  const [busy, setBusy] = useState(false);
  const [recording, setRecording] = useState(false);
  const [hotkeyStatus, setHotkeyStatus] = useState<{ kind: "ok" | "err" | "info"; text: string } | null>(null);

  const load = () => api.getSettings().then(setView).catch((e) => setStatus({ kind: "err", text: errorText(e) }));
  useEffect(() => {
    load();
  }, []);

  // While recording, the next key combo pressed becomes the new hotkey.
  useEffect(() => {
    if (!recording) return;
    const onKey = async (e: KeyboardEvent) => {
      e.preventDefault();
      if (e.key === "Escape") {
        setRecording(false);
        setHotkeyStatus(null);
        return;
      }
      const key = keyName(e.code);
      if (!key) return; // only a modifier so far; wait for the main key
      if (!e.ctrlKey && !e.altKey && !e.metaKey) {
        setHotkeyStatus({ kind: "err", text: "Include Ctrl, Alt or Win, like Ctrl+Shift+Space." });
        return;
      }
      const parts = [e.ctrlKey && "ctrl", e.altKey && "alt", e.shiftKey && "shift", e.metaKey && "super", key];
      const combo = parts.filter(Boolean).join("+");
      setRecording(false);
      try {
        const label = await api.setHotkey(combo);
        setView((v) => (v ? { ...v, hotkey: label, settings: { ...v.settings, hotkey: combo } } : v));
        setHotkeyStatus({ kind: "ok", text: `Hotkey changed to ${label}.` });
      } catch (err) {
        setHotkeyStatus({ kind: "err", text: errorText(err) });
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [recording]);

  if (!view) return <div className="settings">Loading…</div>;
  const s = view.settings;

  const update = async (patch: Partial<typeof s>) => {
    const next = { ...s, ...patch };
    setView({ ...view, settings: next });
    try {
      await api.saveSettings(next);
    } catch (e) {
      setStatus({ kind: "err", text: errorText(e) });
    }
  };

  const saveKey = async () => {
    setBusy(true);
    setStatus({ kind: "info", text: "Testing your key…" });
    try {
      if (key.trim()) await api.testApiKey(key.trim());
      const has = await api.saveApiKey(key);
      setKey("");
      setView({ ...view, has_key: has });
      setStatus(
        has
          ? { kind: "ok", text: `Key saved. Highlight text anywhere and press ${view.hotkey}.` }
          : { kind: "info", text: "Key removed." }
      );
    } catch (e) {
      setStatus({ kind: "err", text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  const testSaved = async () => {
    setBusy(true);
    setStatus({ kind: "info", text: "Testing…" });
    try {
      await api.testApiKey();
      setStatus({ kind: "ok", text: "Your key works." });
    } catch (e) {
      setStatus({ kind: "err", text: errorText(e) });
    } finally {
      setBusy(false);
    }
  };

  const toggleAutostart = async () => {
    try {
      const on = await api.setAutostart(!view.autostart);
      setView({ ...view, autostart: on });
    } catch (e) {
      setStatus({ kind: "err", text: errorText(e) });
    }
  };

  return (
    <div className="settings">
      <header className="settings-head">
        <span className="logo-dot big" />
        <div>
          <h1>TONIQ</h1>
          <p className="muted">by CDB Logic</p>
        </div>
      </header>

      <section className="card how">
        <b>How to use it</b>
        <p>
          Highlight text in any app, then click the round TONIQ button that pops up next to it, or press{" "}
          <kbd>{view.hotkey}</kbd>. Review the fixes, then press <kbd>Enter</kbd> to put the new text back.
        </p>
      </section>

      <section className="card">
        <label className="label">Hotkey</label>
        <div className="hotkey-row">
          <kbd className={recording ? "current recording" : "current"}>
            {recording ? "Press your new keys…" : view.hotkey}
          </kbd>
          <button
            className="small"
            onClick={() => {
              setHotkeyStatus(recording ? null : { kind: "info", text: "Press the keys you want. Esc cancels." });
              setRecording(!recording);
            }}
          >
            {recording ? "Cancel" : "Change"}
          </button>
        </div>
        <p className="muted small">
          Ctrl+Shift+G also flags emails in Outlook. If you use that, try something like Ctrl+Shift+Space or Ctrl+Alt+T.
        </p>
        {hotkeyStatus && <p className={`status ${hotkeyStatus.kind}`}>{hotkeyStatus.text}</p>}
        <label className="toggle">
          <input
            type="checkbox"
            checked={s.selection_button}
            onChange={() => update({ selection_button: !s.selection_button })}
          />
          Show the TONIQ button when I highlight text
        </label>
      </section>

      <section className="card">
        <label className="label">Claude API key</label>
        <p className="muted small">
          {view.has_key ? "A key is saved in Windows Credential Manager." : "No key saved yet."} Get one at
          console.anthropic.com.
        </p>
        <div className="key-row">
          <input
            type={showKey ? "text" : "password"}
            placeholder={view.has_key ? "Paste a new key to replace it" : "sk-ant-..."}
            value={key}
            onChange={(e) => setKey(e.target.value)}
            spellCheck={false}
          />
          <button className="small" onClick={() => setShowKey(!showKey)}>
            {showKey ? "Hide" : "Show"}
          </button>
        </div>
        <div className="actions">
          <button className="primary small" disabled={busy || !key.trim()} onClick={saveKey}>
            Test and save
          </button>
          {view.has_key && (
            <button className="small" disabled={busy} onClick={testSaved}>
              Test saved key
            </button>
          )}
        </div>
        {status && <p className={`status ${status.kind}`}>{status.text}</p>}
      </section>

      <section className="card">
        <label className="label">Default mode</label>
        <div className="seg wide">
          {MODES.map((m) => (
            <button key={m.id} className={m.id === s.mode ? "on" : ""} onClick={() => update({ mode: m.id as Mode })}>
              {m.label}
            </button>
          ))}
        </div>
        <p className="muted small">
          General for everyday writing. Sales coaches prospect emails with Sandler principles. Service coaches customer
          replies on empathy, ownership and a clear fix.
        </p>
      </section>

      <section className="card">
        <label className="label">Models</label>
        <div className="field">
          <span>Checks</span>
          <input value={s.check_model} onChange={(e) => update({ check_model: e.target.value })} spellCheck={false} />
        </div>
        <div className="field">
          <span>Rewrites</span>
          <input value={s.rewrite_model} onChange={(e) => update({ rewrite_model: e.target.value })} spellCheck={false} />
        </div>
        <p className="muted small">A fast model keeps checks quick and cheap. A stronger model writes better rewrites.</p>
      </section>

      <section className="card">
        <label className="toggle">
          <input type="checkbox" checked={view.autostart} onChange={toggleAutostart} />
          Start TONIQ when Windows starts
        </label>
      </section>

      <p className="muted small foot-note">
        Your text goes straight from this computer to Claude. TONIQ stores no text. Checks are limited to{" "}
        {view.max_chars.toLocaleString()} characters.
      </p>
    </div>
  );
}

/** Turn a browser key code into a hotkey key name, or null for a modifier on its own. */
function keyName(code: string): string | null {
  if (/^(Control|Shift|Alt|Meta|OS)(Left|Right)?$/.test(code)) return null;
  if (code.startsWith("Key")) return code.slice(3).toLowerCase();
  if (code.startsWith("Digit")) return code.slice(5);
  return code.toLowerCase();
}
