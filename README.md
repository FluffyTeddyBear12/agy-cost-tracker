# AGY Token & Cost Tracker

Track local Antigravity token usage, estimated API dollar value, model mix, and subagent spend — completely offline, directly on your machine.

Includes:
- **Antigravity Hooks (`tracker/`)** — zero-dependency Node scripts recording exact per-step input, cache-read, and output tokens (plus subagent rollups) after each turn.
- **Side-Pane MCP App Plugin (`plugin/`)** — interactive `Overview | Charts | Chats` dashboard right inside Antigravity with activity charts, model donut, top-chat stacked bars, breakdown meters, and a calm Midnight Slate / Light theme.
- **Native Desktop Dashboard (`desktop/`)** — fast Rust `eframe`/`egui` window with the same Midnight Slate & Light themes, responsive bento layout, live auto-reload, always-on-top pinning, and toggleable ambient background motion.
- **History Backfill & CLI Report (`scripts/backfill.mjs`, `tracker/report.mjs`)** — zero-dependency Node 20+ scripts to scan existing local transcripts and print terminal summaries or JSON.

## Screenshots

| Dark Mode (620×860) | Light Mode (620×860) |
|---|---|
| ![Midnight Slate dark dashboard](docs/screenshots/public_desktop_dark.png) | ![Light theme dashboard](docs/screenshots/public_desktop_light.png) |

### Wide Bento Layout (1020×820)
![Wide bento dark dashboard](docs/screenshots/public_desktop_wide_dark.png)

*Screenshots use synthetic demo data.*

## Features

- **Exact token accounting where available**: Reads per-step `input_tokens`, `cache_read_tokens`, and `output_tokens` priced by the active step model (`app_exact`). Falls back to `chars / 4` estimation only when a transcript has no token metadata, and never overwrites `cli_exact` records.
- **Subagent rollups**: Groups subagent conversations under their parent thread so you can inspect parent vs. subagent cost, model mix, and token split in one expandable drawer.
- **Custom billing cycles**: Set `monthlySubUsd` and `billingResetDay` (`1–28`) directly inside the **Sub Multiple → Edit** drawer (or in `config.json`) to track API-equivalent value against your subscription plan.
- **Cross-platform & offline**: Works on Windows, macOS, and Linux with Node.js 20+ and optional Rust toolchain for the native desktop app.
- **Calm living background**: Subtle neural mesh & aurora backdrop rendered locally (zero external assets or CDNs). Toggle **Live / Still** in the header anytime, or rely on automatic pause when hidden / `prefers-reduced-motion` is enabled.
- **Clean proportional typography**: Uses system humanist sans-serif fonts (`Segoe UI` on Windows, `SFNS`/`Helvetica Neue` on macOS, `Ubuntu`/`DejaVu`/`Liberation Sans` on Linux) with tabular numerals for aligned pricing and counts.

## Requirements

- **Node.js 20+** (required for hooks, CLI report, backfill, and the MCP plugin).
- **npm** (used during install to pull the MCP plugin's runtime dependencies: `@modelcontextprotocol/sdk`, `@modelcontextprotocol/ext-apps`, `zod`).
- **Rust stable** (optional — only needed to build the native desktop app from source).

## Quick Install

Clone the repo and run the zero-dependency installer:

```bash
git clone https://github.com/FluffyTeddyBear12/agy-cost-tracker.git
cd agy-cost-tracker
node scripts/install.mjs
```

What `scripts/install.mjs` does:
1. Copies `tracker/` scripts to `~/.gemini/agy-cost-tracker/`.
2. Creates `~/.gemini/agy-cost-tracker/config.json` from `config.example.json` only if you do not already have one.
3. Copies `plugin/` to `~/.gemini/config/plugins/agy-cost-dashboard/` and runs `npm ci --omit=dev`.
4. Safely merges `Stop` and `PreInvocation` hook entries under `"agy-cost-tracker"` in `~/.gemini/config/hooks.json` without removing your existing hooks, using the absolute path to your Node binary (`process.execPath`).
5. Automatically runs `backfill.mjs --cycle` to populate your current billing cycle immediately.

Optional flags: `--skip-npm`, `--skip-hooks`, `--skip-backfill`.

Restart Antigravity after installing to load the **Cost Dashboard** plugin and hooks. You can also run the `/cost-report` skill inside Antigravity.

## Backfill Local History

`backfill.mjs` automatically scans Antigravity App (`~/.gemini/antigravity/brain/`) and Antigravity IDE (`~/.gemini/antigravity-ide/brain/`), plus `~/.gemini/antigravity-cli/brain/` if present, without needing Python or native SQLite addons:

```bash
# Preview active billing cycle without writing anything
node scripts/backfill.mjs --cycle --dry-run

# Write/merge active billing cycle into monthly ledger files
node scripts/backfill.mjs --cycle

# Backfill from a specific date into a custom directory
node scripts/backfill.mjs --since 2026-12-01 --data-dir ~/.gemini/agy-cost-tracker
```

`backfill.mjs` streams JSONL transcripts line by line, preserves existing `cli_exact` roots, never downgrades `app_exact` entries, and writes monthly `ledger-YYYY-MM.json` files atomically. When Node's built-in `node:sqlite` is available and `conversation_summaries.db` exists, it also resolves parent thread links and titles automatically (and skips cleanly if unavailable).

## CLI Report

```bash
node ~/.gemini/agy-cost-tracker/report.mjs
node ~/.gemini/agy-cost-tracker/report.mjs --today
node ~/.gemini/agy-cost-tracker/report.mjs --month 2026-12
node ~/.gemini/agy-cost-tracker/report.mjs --json
```

## Native Desktop App (Rust)

Prebuilt binaries for Windows x64, macOS, and Linux x64 are attached on tagged GitHub Releases (`v*`). To build from source:

```bash
cd desktop
cargo build --release
```

On Linux you may need standard GUI/OpenGL dev headers:

```bash
sudo apt-get install -y libgl1-mesa-dev libxcb-render0-dev libxcb-shape0-dev \
  libxcb-xfixes0-dev libxkbcommon-dev libwayland-dev libxrandr-dev libxi-dev
```

Useful CLI flags:
- `--check`: Prints a one-line summary of the active cycle/today totals and exits `0`.
- `--data-dir <path>`: Reads `config.json` and `ledger-*.json` from a custom directory (handy for testing or demo datasets).

## Configuration & Editable API Pricing

Edit `~/.gemini/agy-cost-tracker/config.json` (template at `tracker/config.example.json`):

```json
{
  "monthlySubUsd": 200,
  "billingResetDay": 1,
  "showInlineAppRecap": true,
  "pricingPer1M": {
    "gemini-4-carbon": { "input": 4.0, "output": 20.0, "cacheRead": 0.2 },
    "gemini-4-neon": { "input": 3.0, "output": 15.0, "cacheRead": 0.15 },
    "gemini-helium": { "input": 1.5, "output": 7.5, "cacheRead": 0.075 },
    "gemini-4-hydrogen": { "input": 1.5, "output": 7.5, "cacheRead": 0.075 },
    "gemini-3.5-flash-lite": { "input": 0.3, "output": 2.5, "cacheRead": 0.03 },
    "claude-opus-5.5": { "input": 15.0, "output": 75.0, "cacheRead": 1.5 },
    "claude-sonnet-5.5": { "input": 3.0, "output": 15.0, "cacheRead": 0.3 },
    "default": { "input": 3.0, "output": 15.0, "cacheRead": 0.15 }
  }
}
```

- `monthlySubUsd`: Your monthly subscription price (e.g., `20`, `100`, `200`).
- `billingResetDay`: Day of the month (`1–28`) when your billing cycle resets.
- `showInlineAppRecap`: Set to `false` to disable the inline recap message injected on `PreInvocation`.
- `pricingPer1M`: Editable USD rates per 1M tokens (`input`, `output`, `cacheRead`). Because API list pricing changes over time and varies by provider/tier, treat default figures as editable reference estimates and update them to match your current billing rates.

## Developing the MCP Plugin

```bash
cd plugin
npm ci
npm run build   # regenerates dist/app.html (inline CSS + JS, zero external CDNs)
```

## Privacy Guarantee

- **Zero telemetry**: Nothing leaves your machine. Neither the hooks, the MCP plugin, nor the Rust desktop app makes network requests.
- **Zero API keys or credentials**: Reads only local transcript files and local `config.json` / `ledger-*.json`.
- **No personal data in this repository**: Local ledgers (`ledger-*.json`) and `config.json` are gitignored, and all screenshots use synthetic demo conversations.

## License

[MIT](LICENSE) © 2026 Jimmie Davis
