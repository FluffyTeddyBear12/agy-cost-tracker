import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';

export const TRACKER_DIR = path.join(os.homedir(), '.gemini', 'agy-cost-tracker');
export const CONFIG_PATH = path.join(TRACKER_DIR, 'config.json');

export const DEFAULT_CONFIG = {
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

export function ensureTrackerDir() {
  fs.mkdirSync(TRACKER_DIR, { recursive: true });
}

export function loadConfig() {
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

export function getMonthKey(date = new Date()) {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  return `${y}-${m}`;
}

export function getLedgerPath(monthKey = getMonthKey()) {
  return path.join(TRACKER_DIR, `ledger-${monthKey}.json`);
}

export function readLedger(monthKey = getMonthKey()) {
  const filePath = getLedgerPath(monthKey);
  try {
    const raw = fs.readFileSync(filePath, 'utf8');
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === 'object' && parsed.conversations && typeof parsed.conversations === 'object') {
      return parsed;
    }
  } catch {
    // fresh ledger
  }
  return {
    version: 1,
    month: monthKey,
    updatedAt: new Date().toISOString(),
    conversations: {},
  };
}

export function writeLedgerAtomic(ledger, monthKey = ledger?.month || getMonthKey()) {
  ensureTrackerDir();
  const filePath = getLedgerPath(monthKey);
  const tmpPath = `${filePath}.${process.pid}.${crypto.randomBytes(4).toString('hex')}.tmp`;
  const payload = JSON.stringify(
    {
      ...ledger,
      version: 1,
      month: monthKey,
      updatedAt: new Date().toISOString(),
    },
    null,
    2,
  );
  fs.writeFileSync(tmpPath, payload, 'utf8');
  try {
    fs.renameSync(tmpPath, filePath);
  } catch {
    // Windows fallback if destination is transiently locked by parallel worker
    try {
      fs.copyFileSync(tmpPath, filePath);
    } finally {
      try {
        fs.unlinkSync(tmpPath);
      } catch {
        // ignore cleanup error
      }
    }
  }
}

export function resolveModelPricing(modelName, config = loadConfig()) {
  const pricingMap = config?.pricingPer1M || DEFAULT_CONFIG.pricingPer1M;
  const fallback = pricingMap.default || DEFAULT_CONFIG.pricingPer1M.default;
  if (!modelName || typeof modelName !== 'string') return fallback;

  const norm = modelName.trim().toLowerCase().replace(/^models\//, '');
  if (pricingMap[norm]) return pricingMap[norm];

  for (const [key, rates] of Object.entries(pricingMap)) {
    if (key === 'default') continue;
    const keyNorm = key.toLowerCase();
    if (norm.includes(keyNorm) || keyNorm.includes(norm)) {
      return rates;
    }
  }

  if (norm.includes('carbon')) return pricingMap['gemini-4-carbon'] || fallback;
  if (norm.includes('neon')) return pricingMap['gemini-4-neon'] || fallback;
  if (norm.includes('helium')) return pricingMap['gemini-helium'] || fallback;
  if (norm.includes('hydrogen')) return pricingMap['gemini-4-hydrogen'] || fallback;
  if (norm.includes('flash-lite') || norm.includes('flash')) return pricingMap['gemini-3.5-flash-lite'] || fallback;
  if (norm.includes('opus')) return pricingMap['claude-opus-5.5'] || fallback;
  if (norm.includes('sonnet')) return pricingMap['claude-sonnet-5.5'] || fallback;
  return fallback;
}

export function computeUsdFromTokens(tokens, modelName, config = loadConfig()) {
  const rates = resolveModelPricing(modelName, config);
  const input = Math.max(0, Number(tokens?.inputTokens || 0));
  const output = Math.max(0, Number(tokens?.outputTokens || 0));
  const cacheRead = Math.max(0, Number(tokens?.cacheReadTokens || 0));
  const nonCachedInput = Math.max(0, input - cacheRead);
  const usd =
    (nonCachedInput / 1_000_000) * Number(rates.input || 0) +
    (cacheRead / 1_000_000) * Number(rates.cacheRead || 0) +
    (output / 1_000_000) * Number(rates.output || 0);
  return Math.round(usd * 1_000_000) / 1_000_000;
}

export function sumMonthlyTotalUsd(ledger) {
  let total = 0;
  for (const entry of Object.values(ledger?.conversations || {})) {
    total += Math.max(0, Number(entry?.total_usd || 0));
  }
  return total;
}

export function formatTokensCompact(totalTokens) {
  const n = Math.max(0, Math.round(Number(totalTokens || 0)));
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(1)}M`;
  if (n >= 1_000) return `${Math.round(n / 1_000)}k`;
  return String(n);
}

export function formatStatusSummary({ chatTotalUsd, chatSubUsd, totalTokens, ctxPct, monthTotalUsd, monthlySubUsd }) {
  const subUsd = Math.max(0.01, Number(monthlySubUsd || 200));
  const ratio = monthTotalUsd / subUsd;
  const ctxPart = Number.isFinite(ctxPct) ? ` (ctx ${Math.round(ctxPct)}%)` : '';
  const subPart = ` (sub $${Number(chatSubUsd || 0).toFixed(2)})`;
  return `Chat: $${Number(chatTotalUsd || 0).toFixed(2)}${subPart} \u00b7 ${formatTokensCompact(totalTokens)} tok${ctxPart} | Month: $${Number(monthTotalUsd || 0).toFixed(2)} vs $${Math.round(subUsd)} sub (${ratio.toFixed(2)}x)`;
}

export function readStdinSync() {
  try {
    return fs.readFileSync(0, 'utf8');
  } catch {
    return '';
  }
}
