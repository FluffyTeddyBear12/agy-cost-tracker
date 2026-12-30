import fs from 'node:fs';
import path from 'node:path';
import { execSync } from 'node:child_process';
import {
  CONFIG_PATH,
  TRACKER_DIR,
  formatTokensCompact,
  getLedgerPath,
  getMonthKey,
  loadConfig,
  readLedger,
} from './lib.mjs';

const SHORT_MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

function parseArgs(argv) {
  let month = null;
  let todayOnly = false;
  let asJson = false;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--today') {
      todayOnly = true;
    } else if (arg === '--json') {
      asJson = true;
    } else if (arg === '--month' && argv[i + 1]) {
      month = argv[i + 1];
      i += 1;
    } else if (arg.startsWith('--month=')) {
      month = arg.slice('--month='.length);
    }
  }
  return { month, todayOnly, asJson };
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

function loadMergedConversations(ledgerMonths) {
  const merged = new Map();
  for (const m of ledgerMonths) {
    const fp = path.join(TRACKER_DIR, `ledger-${m}.json`);
    if (!fs.existsSync(fp)) continue;
    const ledger = readLedger(m);
    for (const [cid, entry] of Object.entries(ledger.conversations || {})) {
      const key = entry.conversation_id || cid;
      const prev = merged.get(key);
      if (!prev) {
        merged.set(key, entry);
      } else {
        const prevTok = Number(prev.total_tokens ?? (Number(prev.input_tokens || 0) + Number(prev.output_tokens || 0)));
        const nextTok = Number(entry.total_tokens ?? (Number(entry.input_tokens || 0) + Number(entry.output_tokens || 0)));
        if (nextTok > prevTok || (nextTok === prevTok && String(entry.updated_at || '') > String(prev.updated_at || ''))) {
          merged.set(key, entry);
        }
      }
    }
  }
  return Array.from(merged.values());
}

function getAgyUsageQuota() {
  try {
    const out = execSync('agy usage --json', {
      encoding: 'utf8',
      timeout: 3000,
      stdio: ['ignore', 'pipe', 'ignore'],
    });
    return JSON.parse(out.trim());
  } catch {
    return null;
  }
}

function padRight(str, len) {
  const s = String(str);
  return s.length >= len ? s.slice(0, len) : s + ' '.repeat(len - s.length);
}

function padLeft(str, len) {
  const s = String(str);
  return s.length >= len ? s : ' '.repeat(len - s.length) + s;
}

function main() {
  const { month, todayOnly, asJson } = parseArgs(process.argv.slice(2));
  const config = loadConfig();
  const resetDay = Math.min(28, Math.max(1, Math.floor(Number(config.billingResetDay) || 1)));
  const now = new Date();
  const todayLocal = getLocalDateKey(now);

  let cycle;
  if (month && /^\d{4}-\d{2}$/.test(month)) {
    const [y, m] = month.split('-').map(Number);
    cycle = {
      key: month,
      label: month,
      startKey: getLocalDateKey(new Date(y, m - 1, 1)),
      endKey: getLocalDateKey(new Date(y, m, 0)),
      ledgerMonths: [month],
    };
  } else {
    cycle = activeCycleForDate(now, resetDay);
  }

  const rawConvs = loadMergedConversations(cycle.ledgerMonths);
  let rows = rawConvs
    .map((c) => {
      const updated = String(c.updated_at || c.first_seen_at || '');
      const dateLocal = getLocalDateKey(updated);
      return {
        id: c.conversation_id || '',
        date: dateLocal || '-',
        title: String(c.title || c.conversation_id || 'Untitled').replace(/\s+/g, ' '),
        model: String(c.model || 'unknown'),
        source: c.source === 'cli_exact' || c.source === 'app_exact' ? 'exact' : 'est',
        tokens: Math.max(0, Number(c.total_tokens ?? (Number(c.input_tokens || 0) + Number(c.output_tokens || 0)))),
        subagent_usd: Math.max(0, Number(c.subagent_usd || 0)),
        total_usd: Math.max(0, Number(c.total_usd || 0)),
        updated_at: updated,
      };
    })
    .filter((r) => !r.date || r.date === '-' || (r.date >= cycle.startKey && r.date <= cycle.endKey));

  if (todayOnly) {
    rows = rows.filter((r) => r.date === todayLocal);
  }

  rows.sort((a, b) => b.total_usd - a.total_usd || b.updated_at.localeCompare(a.updated_at));

  const totalUsd = rows.reduce((acc, r) => acc + r.total_usd, 0);
  const totalSubUsd = rows.reduce((acc, r) => acc + r.subagent_usd, 0);
  const totalTokens = rows.reduce((acc, r) => acc + r.tokens, 0);
  const monthlySubUsd = Math.max(0.01, Number(config.monthlySubUsd || 200));
  const valueMultiple = totalUsd / monthlySubUsd;
  const agyQuota = getAgyUsageQuota();

  if (asJson) {
    process.stdout.write(
      `${JSON.stringify(
        {
          month: cycle.key,
          periodLabel: cycle.label,
          billingResetDay: resetDay,
          todayOnly,
          ledgerPath: getLedgerPath(cycle.ledgerMonths[0] || getMonthKey()),
          configPath: CONFIG_PATH,
          monthlySubUsd,
          totalUsd: Number(totalUsd.toFixed(4)),
          totalSubagentUsd: Number(totalSubUsd.toFixed(4)),
          totalTokens,
          valueMultiple: Number(valueMultiple.toFixed(2)),
          conversations: rows,
          agyUsage: agyQuota,
        },
        null,
        2,
      )}\n`,
    );
    return;
  }

  const scopeLabel = todayOnly
    ? `Today (${todayLocal})`
    : resetDay > 1 && !month
      ? `Cycle ${cycle.label}`
      : cycle.label;
  console.log(`\nAGY Token & Cost Report — ${scopeLabel}`);
  console.log(`Ledgers: ${cycle.ledgerMonths.map((m) => getLedgerPath(m)).join(', ')}`);
  console.log(`Config: ${CONFIG_PATH} (edit monthlySubUsd: 20 Pro | 100 Ultra 5x | 200 Ultra 20x; billingResetDay: ${resetDay})\n`);

  if (rows.length === 0) {
    console.log('No conversations recorded yet for this period.\n');
  } else {
    const header = [
      padRight('Date', 10),
      padRight('Title', 28),
      padRight('Model', 20),
      padRight('Src', 5),
      padLeft('Tokens', 8),
      padLeft('Sub USD', 9),
      padLeft('Total USD', 10),
    ].join('  ');
    console.log(header);
    console.log('-'.repeat(header.length));
    for (const r of rows.slice(0, 25)) {
      console.log(
        [
          padRight(r.date, 10),
          padRight(r.title, 28),
          padRight(r.model, 20),
          padRight(r.source, 5),
          padLeft(formatTokensCompact(r.tokens), 8),
          padLeft(`$${r.subagent_usd.toFixed(2)}`, 9),
          padLeft(`$${r.total_usd.toFixed(2)}`, 10),
        ].join('  '),
      );
    }
    if (rows.length > 25) {
      console.log(`... and ${rows.length - 25} more conversations (use --json for all)`);
    }
    console.log('-'.repeat(header.length));
  }

  console.log(
    `Summary: $${totalUsd.toFixed(2)} vs $${monthlySubUsd.toFixed(2)} sub = ${valueMultiple.toFixed(2)}x value (${formatTokensCompact(totalTokens)} tok, subagents $${totalSubUsd.toFixed(2)}, ${rows.length} chats)`,
  );

  if (agyQuota) {
    console.log(`\nLive agy usage:\n${JSON.stringify(agyQuota, null, 2)}`);
  }
  console.log('');
}

main();
