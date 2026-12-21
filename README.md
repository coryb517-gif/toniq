# TONIQ

**Tone + IQ for everything you write.** A free, open-source writing coach for Windows by [CDB Logic](https://cdblogic.com).

Highlight text in any app, press **Ctrl+Shift+G**, and TONIQ shows grammar, clarity and tone fixes from Claude. Accept the ones you like, press **Enter**, and the new text replaces your selection. It works in Outlook, Word, Teams, Gmail, LinkedIn, Slack and almost anywhere else you can select text.

![TONIQ popup](docs/screenshot-popup.png)

## Features

- **Works everywhere on Windows.** One hotkey, any app.
- **Three coaching modes.**
  - **General:** grammar, clarity, tone and concision for everyday writing.
  - **Sales:** Sandler-style coaching for prospect emails. It flags weak openers, seller-focused language, feature dumps, needy asks and missing next steps.
  - **Service:** coaching for customer replies on empathy, ownership, a specific fix and a clear next contact.
- **Scores.** An overall score plus four mode-specific scores.
- **One-click fixes.** Accept or skip each suggestion, or accept them all.
- **Rewrites.** Direct, warm or short versions of the whole selection.
- **Private by design.** Your text goes straight from your computer to Claude. TONIQ stores no text. Your API key is kept in Windows Credential Manager.
- **Tiny.** It lives in the system tray and uses almost no memory until you press the hotkey.

## Install

1. Download the latest `TONIQ_x.y.z_x64-setup.exe` from [Releases](../../releases).
2. Run it. TONIQ opens Settings the first time.
3. Paste a Claude API key from [console.anthropic.com](https://console.anthropic.com) and click **Test and save**.
4. Highlight any text, press **Ctrl+Shift+G**, and go.

Windows may show a SmartScreen warning because the installer isn't code-signed yet. Click **More info**, then **Run anyway**.

## What it costs

TONIQ is free. You pay Anthropic only for what you use through your own API key. A typical check of an email costs a fraction of a cent on the default fast model, so most people spend a few dollars a month or less.

## How it works

1. When you press the hotkey, TONIQ remembers which window you were in and copies your selection. Your clipboard is put back right after.
2. The text goes to Claude with the rules for your mode. Claude returns structured JSON with issues and scores.
3. TONIQ keeps only suggestions whose original text really appears in your selection, so every fix lands in the right spot.
4. When you press Enter, TONIQ switches back to your window and pastes the new text over the selection.

## Build from source

**Easiest way on Windows:** double-click `Setup TONIQ.cmd`. It installs anything missing (Node.js, Rust, Microsoft C++ Build Tools, Git and the GitHub CLI), builds TONIQ and starts it. Click Yes when Windows asks for permission. The first run takes 20 to 30 minutes, mostly for the C++ Build Tools.

To do it by hand, you need:

- [Node.js](https://nodejs.org) 20 or newer
- [Rust](https://rustup.rs) (stable)
- [Microsoft C++ Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/) with the **Desktop development with C++** workload
- WebView2, which is already on Windows 10 and 11

Then:

```bash
git clone https://github.com/<your-account>/toniq.git
cd toniq
npm install
npm run tauri dev      # run it in development
npm run tauri build    # build the installer into src-tauri/target/release/bundle
```

For development you can also set the `ANTHROPIC_API_KEY` environment variable instead of saving a key in Settings.

## Make it yours

- **Coaching rules:** edit `src-tauri/src/prompts.rs`. Each mode is a plain-English prompt.
- **Models:** change them in Settings. Defaults are `claude-haiku-5-5` for checks and `claude-sonnet-5-5` for rewrites.
- **Look and feel:** the UI is React in `src/`, styled in `src/styles.css`.

## Known limits

- **Admin windows:** Windows blocks apps from typing into windows running as administrator, so TONIQ can't paste there unless it also runs as administrator.
- **Clipboard images:** TONIQ restores text on your clipboard. If an image was on the clipboard, it gets cleared.
- **Hotkey:** Ctrl+Shift+G is reserved while TONIQ runs, so it replaces Outlook's "Flag for follow up" shortcut. A custom hotkey is on the roadmap.
- **Selection limit:** 6,000 characters per check.

## Roadmap

- [ ] Custom hotkey
- [ ] Live underlines while typing, using Windows UI Automation
- [ ] Free, instant offline spelling and grammar with [Harper](https://writewithharper.com)
- [ ] Custom playbooks: your own rules, banned phrases and tone
- [ ] Personal dictionary
- [ ] macOS version

## Contributing

Issues and pull requests are welcome. Keep changes small and focused, and describe how you tested them.

## License

MIT. See [LICENSE](LICENSE).

TONIQ is an independent project by CDB Logic and is not affiliated with Anthropic or Grammarly.
