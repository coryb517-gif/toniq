# TONIQ scope

TONIQ is a personal, open-source Grammarly replacement for Windows, built by CDB Logic. It ships in three phases. Each phase ends on a gate that has to pass before the next starts.

## Phase 1: hotkey coach (v0.1, this release)

Highlight text in any app, press Ctrl+Shift+G, review fixes in a popup, press Enter to replace the text.

- Tray app that starts with Windows
- General, Sales and Service modes with mode-specific rules and scores
- Accept, skip or accept all, plus direct, warm and short rewrites
- API key in Windows Credential Manager, no text stored
- Installer built by GitHub Actions on every version tag

**Gate:** it's used daily for two weeks in Outlook, Word, Teams and the browser, and at least 4 of every 10 suggestions get accepted.

## Phase 2: live underlines (v0.2)

Underlines appear while typing, the way Grammarly does it.

- Read the focused text field through Windows UI Automation (TextPattern)
- Check a paragraph a second after typing stops, and only the paragraph that changed
- Draw underlines on a transparent, click-through overlay window at the word positions UI Automation reports
- Click an underline to open the fix card
- Harper runs locally for free, instant spelling and grammar, and Claude handles tone and mode coaching
- Apps without UI Automation text support fall back to the hotkey
- Custom hotkey and a per-app pause list

**Gate:** underlines stay lined up through typing, scrolling and resizing in Word, Outlook, Edge and Chrome.

## Phase 3: make it yours (v0.3)

- Custom playbooks: your own rules, banned phrases and tone notes
- Personal dictionary for names and industry terms
- Usage view with checks and estimated cost by month
- Code signing so Windows stops showing the SmartScreen warning

## Out of scope

- Phone keyboards
- macOS and Linux (welcome as community contributions)
- Storing or syncing any text
