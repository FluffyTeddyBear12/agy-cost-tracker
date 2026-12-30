import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';
import { McpServer } from '@modelcontextprotocol/sdk/server/mcp.js';
import { StdioServerTransport } from '@modelcontextprotocol/sdk/server/stdio.js';
import { z } from 'zod';

const PLUGIN_DIR = path.dirname(fileURLToPath(import.meta.url));
const DIST_HTML_PATH = path.join(PLUGIN_DIR, 'dist', 'app.html');
const TRACKER_DIR = path.join(os.homedir(), '.gemini', 'agy-cost-tracker');
const CONFIG_PATH = path.join(TRACKER_DIR, 'config.json');
const APP_URI = 'ui://cost-dashboard/app.html';

const DEFAULT_CONFIG = {
  monthlySubUsd: 200,
  billingResetDay: 1,
  showInlineAppRecap: true,
  pricingPer1M: {
    'gemini-4-carbon': { input: 4.0, output: 20.0, cacheRead: 0.2 },
    'gemini-4-neon': { input: 3.0, output: 15.0, cacheRead: 0.15 },
    'gemini-helium': { input: 1.5, output: 7.5, cacheRead: 0.075 },
    'gemini-4-hydrogen': { input: 1.5, output: 7.5, cacheRead: 0.075 },
    'gemini-3.5-flash-lite': { input: 0.3, output: 2.5, cacheRead: 0.03 },
    'claude-opus-5.5': { input: 15.0, output: 75.0, cacheRead: 1.5 },
    'claude-sonnet-5.5': { input: 3.0, output: 15.0, cacheRead: 0.3 },
    default: { input: 3.0, output: 15.0, cacheRead: 0.15 },
  },
};

function loadConfig() {
  try {
    const raw = fs.readFileSync(CONFIG_PATH, 'utf8');
    const parsed = JSON.parse(raw);
    return {
      ...DEFAULT_CONFIG,
      ...parsed,
      pricingPer1M: {
        ...DEFAULT_CONFIG.pricingPer1M,
        ...(parsed?.pricingPer1M || {}),
      },
    };
  } catch {
    return { ...DEFAULT_CONFIG };
  }
}

function saveConfigAtomic(nextConfig) {
  fs.mkdirSync(TRACKER_DIR, { recursive: true });
  const tmpPath = `${CONFIG_PATH}.${process.pid}.${crypto.randomBytes(4).toString('hex')}.tmp`;
  fs.writeFileSync(tmpPath, JSON.stringify(nextConfig, null, 2), 'utf8');
  try {
    fs.renameSync(tmpPath, CONFIG_PATH);
  } catch {
    try {
      fs.copyFileSync(tmpPath, CONFIG_PATH);
    } finally {
      try {
        fs.unlinkSync(tmpPath);
      } catch {
        // ignore cleanup error
      }
    }
  }
}

function getCurrentMonthKey(date = new Date()) {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  return `${y}-${m}`;
}

function getLocalDateKey(value) {
  if (!value) return '';
  const d = value instanceof Date ? value : new Date(value);
  if (Number.isNaN(d.getTime())) return '';
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

function listAvailableMonths() {
  const fallback = [getCurrentMonthKey()];
  try {
    const entries = fs.readdirSync(TRACKER_DIR);
    const months = entries
      .map((name) => {
        const match = /^ledger-(\d{4}-\d{2})\.json$/.exec(name);
        return match ? match[1] : null;
      })
      .filter(Boolean)
      .sort((a, b) => b.localeCompare(a));
    if (months.length === 0) return fallback;
    return months;
  } catch {
    return fallback;
  }
}

function readLedger(monthKey) {
  const filePath = path.join(TRACKER_DIR, `ledger-${monthKey}.json`);
  try {
    const raw = fs.readFileSync(filePath, 'utf8');
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === 'object' && parsed.conversations && typeof parsed.conversations === 'object') {
      return parsed;
    }
  } catch {
    // missing or unreadable ledger
  }
  return {
    version: 1,
    month: monthKey,
    updatedAt: null,
    conversations: {},
  };
}

const SHORT_MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

function shiftYearMonth(year, monthIndex, delta) {
  const total = year * 12 + monthIndex + delta;
  const y = Math.floor(total / 12);
  const m = ((total % 12) + 12) % 12;
  return [y, m];
}

function formatShortDate(d) {
  return `${SHORT_MONTHS[d.getMonth()]} ${d.getDate()}`;
}

function activeCycleForDate(today, resetDay) {
  const rd = Math.min(28, Math.max(1, Math.floor(Number(resetDay) || 1)));
  if (rd === 1) {
    const y = today.getFullYear();
    const m = today.getMonth();
    const start = new Date(y, m, 1);
    const end = new Date(y, m + 1, 0);
    const key = `${y}-${String(m + 1).padStart(2, '0')}`;
    return {
      key,
      label: key,
      startKey: getLocalDateKey(start),
      endKey: getLocalDateKey(end),
      ledgerMonths: [key],
    };
  }
  const [sy, sm] = today.getDate() >= rd ? [today.getFullYear(), today.getMonth()] : shiftYearMonth(today.getFullYear(), today.getMonth(), -1);
  const [ey, em] = shiftYearMonth(sy, sm, 1);
  const start = new Date(sy, sm, rd);
  const end = new Date(ey, em, rd - 1);
  return {
    key: getLocalDateKey(start),
    label: `${formatShortDate(start)} – ${formatShortDate(end)}`,
    startKey: getLocalDateKey(start),
    endKey: getLocalDateKey(end),
    ledgerMonths: [
      `${sy}-${String(sm + 1).padStart(2, '0')}`,
      `${ey}-${String(em + 1).padStart(2, '0')}`,
    ],
  };
}

function listAvailableCycles(resetDay, today) {
  const rd = Math.min(28, Math.max(1, Math.floor(Number(resetDay) || 1)));
  const byKey = new Map();
  const active = activeCycleForDate(today, rd);
  byKey.set(active.key, active);

  for (const mKey of listAvailableMonths()) {
    const [y, m] = mKey.split('-').map(Number);
    if (!Number.isFinite(y) || !Number.isFinite(m)) continue;
    const c1 = activeCycleForDate(new Date(y, m - 1, 1), rd);
    if (!byKey.has(c1.key)) byKey.set(c1.key, c1);
    if (rd > 1) {
      const c2 = activeCycleForDate(new Date(y, m - 1, rd), rd);
      if (!byKey.has(c2.key)) byKey.set(c2.key, c2);
    }
  }
  return Array.from(byKey.values()).sort((a, b) => b.startKey.localeCompare(a.startKey));
}

function loadDashboardPayload({ month, scope } = {}) {
  const config = loadConfig();
  const billingResetDay = Math.min(28, Math.max(1, Math.floor(Number(config.billingResetDay) || 1)));
  const availableMonths = listAvailableMonths();
  const now = new Date();
  const cycles = listAvailableCycles(billingResetDay, now);
  const activeCycle = activeCycleForDate(now, billingResetDay);

  let selectedCycle = activeCycle;
  if (typeof month === 'string' && month.trim()) {
    const req = month.trim();
    const byKey = cycles.find((c) => c.key === req);
    if (byKey) {
      selectedCycle = byKey;
    } else if (/^\d{4}-\d{2}$/.test(req)) {
      const [y, m] = req.split('-').map(Number);
      selectedCycle = activeCycleForDate(new Date(y, m - 1, billingResetDay), billingResetDay);
    } else if (/^\d{4}-\d{2}-\d{2}$/.test(req)) {
      const [y, m, d] = req.split('-').map(Number);
      selectedCycle = activeCycleForDate(new Date(y, m - 1, d), billingResetDay);
    }
  }
  if (!cycles.some((c) => c.key === selectedCycle.key)) {
    cycles.push(selectedCycle);
    cycles.sort((a, b) => b.startKey.localeCompare(a.startKey));
  }

  const selectedScope = scope === 'today' ? 'today' : 'month';
  const localToday = getLocalDateKey(now);

  const merged = new Map();
  let latestUpdatedAt = null;
  for (const mKey of selectedCycle.ledgerMonths) {
    const ledger = readLedger(mKey);
    if (ledger.updatedAt && (!latestUpdatedAt || ledger.updatedAt > latestUpdatedAt)) {
      latestUpdatedAt = ledger.updatedAt;
    }
    for (const [cid, c] of Object.entries(ledger.conversations || {})) {
      const key = String(c.conversation_id || cid);
      const prev = merged.get(key);
      if (!prev) {
        merged.set(key, c);
      } else {
        const prevTok = Number(prev.total_tokens ?? (Number(prev.input_tokens || 0) + Number(prev.output_tokens || 0)));
        const nextTok = Number(c.total_tokens ?? (Number(c.input_tokens || 0) + Number(c.output_tokens || 0)));
        if (nextTok > prevTok || (nextTok === prevTok && String(c.updated_at || '') > String(prev.updated_at || ''))) {
          merged.set(key, c);
        }
      }
    }
  }

  const allRows = Array.from(merged.values())
    .map((c) => {
      const subList = Object.entries(c.subagents || {})
        .map(([subId, s]) => {
          const inTok = Math.max(0, Number(s?.input_tokens || 0));
          const outTok = Math.max(0, Number(s?.output_tokens || 0));
          return {
            id: subId,
            model: String(s?.model || 'unknown'),
            inputTokens: inTok,
            outputTokens: outTok,
            totalTokens: inTok + outTok,
            totalUsd: Math.max(0, Number(s?.total_usd || 0)),
            updatedAt: String(s?.updated_at || ''),
          };
        })
        .sort((a, b) => b.totalUsd - a.totalUsd || b.totalTokens - a.totalTokens);

      const inputTokens = Math.max(0, Number(c.input_tokens || 0));
      const outputTokens = Math.max(0, Number(c.output_tokens || 0));
      const totalTokens = Math.max(0, Number(c.total_tokens ?? inputTokens + outputTokens));
      const totalUsd = Math.max(0, Number(c.total_usd || 0));
      const subagentUsd = Math.max(0, Number(c.subagent_usd || 0));
      const ownUsd = Number.isFinite(Number(c.own_usd)) ? Math.max(0, Number(c.own_usd)) : Math.max(0, totalUsd - subagentUsd);
      const updatedAt = String(c.updated_at || c.first_seen_at || '');
      const firstSeenAt = String(c.first_seen_at || updatedAt);

      return {
        id: String(c.conversation_id || ''),
        title: String(c.title || c.conversation_id || 'Untitled').replace(/\s+/g, ' ').trim(),
        model: String(c.model || 'unknown'),
        source: c.source === 'cli_exact' || c.source === 'app_exact' ? 'exact' : 'estimated',
        firstSeenAt,
        updatedAt,
        dateLocal: getLocalDateKey(updatedAt || firstSeenAt),
        inputTokens,
        outputTokens,
        totalTokens,
        ownUsd,
        subagentUsd,
        totalUsd,
        subagentCount: subList.length,
        subagents: subList,
      };
    })
    .filter((r) => !r.dateLocal || (r.dateLocal >= selectedCycle.startKey && r.dateLocal <= selectedCycle.endKey));

  const todayRows = allRows.filter((r) => r.dateLocal === localToday);
  const rows = (selectedScope === 'today' ? todayRows : allRows).sort(
    (a, b) => b.totalUsd - a.totalUsd || b.updatedAt.localeCompare(a.updatedAt),
  );

  const monthlySubUsd = Math.max(0.01, Number(config.monthlySubUsd || 200));
  const totalTokens = rows.reduce((sum, r) => sum + r.totalTokens, 0);
  const inputTokens = rows.reduce((sum, r) => sum + r.inputTokens, 0);
  const outputTokens = rows.reduce((sum, r) => sum + r.outputTokens, 0);
  const totalUsd = rows.reduce((sum, r) => sum + r.totalUsd, 0);
  const subagentUsd = rows.reduce((sum, r) => sum + r.subagentUsd, 0);
  const subagentThreads = rows.reduce((sum, r) => sum + r.subagentCount, 0);

  const monthTotalTokens = allRows.reduce((sum, r) => sum + r.totalTokens, 0);
  const monthTotalUsd = allRows.reduce((sum, r) => sum + r.totalUsd, 0);

  return {
    month: selectedCycle.key,
    periodLabel: selectedCycle.label,
    billingResetDay,
    scope: selectedScope,
    localToday,
    availableMonths,
    availablePeriods: cycles.map((c) => ({ key: c.key, label: c.label })),
    todayCount: todayRows.length,
    monthCount: allRows.length,
    updatedAt: latestUpdatedAt,
    summary: {
      totalTokens,
      inputTokens,
      outputTokens,
      totalUsd: Number(totalUsd.toFixed(6)),
      subagentUsd: Number(subagentUsd.toFixed(6)),
      monthlySubUsd: Number(monthlySubUsd.toFixed(2)),
      valueMultiple: Number((totalUsd / monthlySubUsd).toFixed(2)),
      monthTotalTokens,
      monthTotalUsd: Number(monthTotalUsd.toFixed(6)),
      monthValueMultiple: Number((monthTotalUsd / monthlySubUsd).toFixed(2)),
      rootChats: rows.length,
      subagentThreads,
    },
    conversations: rows,
  };
}

function formatCompact(n) {
  const v = Math.max(0, Math.round(Number(n || 0)));
  if (v >= 1_000_000_000) return `${(v / 1_000_000_000).toFixed(2)}B`;
  if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
  if (v >= 1_000) return `${Math.round(v / 1_000)}k`;
  return String(v);
}

function buildTextSummary(payload) {
  const s = payload.summary;
  const label =
    payload.scope === 'today'
      ? `Today (${payload.localToday})`
      : payload.billingResetDay > 1
        ? `Cycle ${payload.periodLabel}`
        : `Month ${payload.month}`;
  return (
    `Token & Cost Dashboard — ${label}: ${formatCompact(s.totalTokens)} tok, ` +
    `$${s.totalUsd.toFixed(2)} API value (subagents $${s.subagentUsd.toFixed(2)}), ` +
    `${s.valueMultiple.toFixed(2)}x of $${s.monthlySubUsd.toFixed(0)} sub, ` +
    `${s.rootChats} root chats (${s.subagentThreads} subagents).`
  );
}

const server = new McpServer({
  name: 'agy-cost-dashboard',
  version: '1.1.0',
});

server.registerResource(
  'cost-dashboard-ui',
  APP_URI,
  {
    title: 'Token & Cost Dashboard',
    description: 'Interactive side-pane and sidebar dashboard for Antigravity token usage and spend.',
    mimeType: 'text/html;profile=mcp-app',
    _meta: {
      ui: {
        prefersBorder: false,
      },
    },
  },
  async () => {
    const html = fs.readFileSync(DIST_HTML_PATH, 'utf8');
    return {
      contents: [
        {
          uri: APP_URI,
          mimeType: 'text/html;profile=mcp-app',
          text: html,
        },
      ],
    };
  },
);

server.registerTool(
  'open_cost_dashboard',
  {
    title: 'Token & Cost Dashboard',
    description: 'Open the live Antigravity Token & Cost Dashboard showing token usage, subagent spend, and monthly subscription value.',
    inputSchema: {
      month: z.string().optional().describe('Month key in YYYY-MM format (defaults to current month).'),
      scope: z.enum(['today', 'month']).optional().describe('Filter to today (local date) or full month.'),
    },
    _meta: {
      ui: {
        resourceUri: APP_URI,
      },
      'com.google.antigravity/ui': {
        entrypoints: [
          { type: 'aux_pane', title: 'Token & Cost Dashboard' },
          { type: 'global', title: 'Token & Cost Dashboard' },
        ],
      },
    },
  },
  async (args) => {
    const payload = loadDashboardPayload(args || {});
    return {
      content: [{ type: 'text', text: buildTextSummary(payload) }],
      structuredContent: payload,
    };
  },
);

server.registerTool(
  'get_cost_data',
  {
    title: 'Get Cost Data',
    description: 'Fetch refreshed dashboard data for the selected month and scope.',
    inputSchema: {
      month: z.string().optional(),
      scope: z.enum(['today', 'month']).optional(),
    },
    _meta: {
      ui: {
        visibility: ['app'],
      },
    },
  },
  async (args) => {
    const payload = loadDashboardPayload(args || {});
    return {
      content: [{ type: 'text', text: buildTextSummary(payload) }],
      structuredContent: payload,
    };
  },
);

server.registerTool(
  'update_sub_budget',
  {
    title: 'Update Subscription Budget',
    description: 'Save monthly subscription budget and optional billing reset day to config.json and return refreshed dashboard data.',
    inputSchema: {
      monthlySubUsd: z.number().positive().max(100000),
      billingResetDay: z.number().int().min(1).max(28).optional(),
      month: z.string().optional(),
      scope: z.enum(['today', 'month']).optional(),
    },
    _meta: {
      ui: {
        visibility: ['app'],
      },
    },
  },
  async (args) => {
    const current = loadConfig();
    const nextBudget = Math.round(Number(args.monthlySubUsd) * 100) / 100;
    const hasResetDay = args.billingResetDay !== undefined;
    const nextResetDay = hasResetDay
      ? Math.min(28, Math.max(1, Math.floor(Number(args.billingResetDay))))
      : Math.min(28, Math.max(1, Math.floor(Number(current.billingResetDay) || 1)));
    const nextConfig = {
      ...current,
      monthlySubUsd: nextBudget,
      billingResetDay: nextResetDay,
    };
    saveConfigAtomic(nextConfig);
    const payload = loadDashboardPayload({ month: args.month, scope: args.scope });
    const summaryText = hasResetDay
      ? `Updated monthly subscription budget to $${nextBudget.toFixed(2)} (billing reset day ${nextResetDay}).`
      : `Updated monthly subscription budget to $${nextBudget.toFixed(2)}.`;
    return {
      content: [{ type: 'text', text: summaryText }],
      structuredContent: payload,
    };
  },
);

const transport = new StdioServerTransport();
await server.connect(transport);
