---
name: cost-report
description: Check Antigravity token usage, subagent spend, and monthly subscription value. Use for /cost-report or when asked to open the cost dashboard, print a usage summary, or backfill historical transcripts.
---

# Cost Report

Track local Antigravity token usage, subagent spend, and estimated API value against your monthly subscription budget. All ledger data stays locally in `~/.gemini/agy-cost-tracker/`.

## Open the Interactive Side Pane

Call the MCP tool `open_cost_dashboard` to open the live **AGY Token & Cost Dashboard** in the side pane:
- Default: current billing cycle (`scope: "month"`).
- Today only: pass `{ "scope": "today" }`.
- Specific month or cycle: pass `{ "month": "YYYY-MM" }` (or cycle start date `"YYYY-MM-DD"` when `billingResetDay > 1`).

Inside the dashboard, use **Overview**, **Charts**, and **Chats** to inspect activity, model family share, top conversations, I/O splits, and expandable subagent rows. Click **Edit** on the Sub Multiple card to adjust `monthlySubUsd` and `billingResetDay` (1–28).

## Run the CLI Report

Run `~/.gemini/agy-cost-tracker/report.mjs` with Node 20+:

```bash
# Active billing cycle (uses billingResetDay from config.json)
node ~/.gemini/agy-cost-tracker/report.mjs

# Today only (local timezone)
node ~/.gemini/agy-cost-tracker/report.mjs --today

# Specific calendar month
node ~/.gemini/agy-cost-tracker/report.mjs --month 2026-12

# Machine-readable JSON output (includes all conversations + live agy usage if available)
node ~/.gemini/agy-cost-tracker/report.mjs --json
```

## Backfill Local History

If you installed the tracker mid-cycle or want to re-import older local transcripts from `~/.gemini/antigravity/brain/`, run the standalone zero-dependency backfill script:

```bash
# Preview active billing cycle without writing files
node ~/.gemini/agy-cost-tracker/backfill.mjs --cycle --dry-run

# Import active billing cycle into monthly ledgers
node ~/.gemini/agy-cost-tracker/backfill.mjs --cycle

# Import everything since a specific local date
node ~/.gemini/agy-cost-tracker/backfill.mjs --since 2026-12-01

# Write into a custom directory (useful for testing)
node ~/.gemini/agy-cost-tracker/backfill.mjs --since 2026-12-01 --data-dir /path/to/dir
```

Notes on backfill behavior:
- Computes exact per-step API tokens (`fresh input + cache read + output`) priced using each step's `model`, falling back to `chars / 4` only when a transcript has no exact token counts.
- Preserves existing `cli_exact` root entries and never downgrades `app_exact` entries to estimates.
- Automatically groups subagents under their root conversation when `conversation_summaries.db` is readable via `node:sqlite` (Node 22.5+), and works cleanly without it.
- Writes ledgers atomically via temp file + rename.

## Configuration

Edit `~/.gemini/agy-cost-tracker/config.json` (or update budget & reset day right inside the dashboard):
- `monthlySubUsd`: monthly plan cost used for value multiple (`20`, `100`, `200`, etc.).
- `billingResetDay`: day of month your cycle resets (`1`–`28`).
- `showInlineAppRecap`: toggle inline cost recaps on new turns (`true`/`false`).
- `pricingPer1M`: editable per-1M token rates (`input`, `output`, `cacheRead`) by model key.
