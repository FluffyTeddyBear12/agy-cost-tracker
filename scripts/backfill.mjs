#!/usr/bin/env node
import crypto from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import readline from 'node:readline';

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

function printHelp() {
  console.log(`Usage: node backfill.mjs [options]

Options:
  --since YYYY-MM-DD   Scan transcripts updated on or after this local date
  --cycle              Use active billing cycle start date from config.json (default)
  --dry-run            Preview changes without modifying ledger files
  --data-dir <path>    Tracker directory (default: ~/.gemini/agy-cost-tracker)
  --brain-dir <path>   Antigravity brain dir (default: auto-scan ~/.gemini/antigravity{,-ide,-cli}/brain)
  -h, --help           Show this help message
`);
}

function parseArgs(argv) {
  let since = null;
  let useCycle = false;
  let dryRun = false;
  let dataDir = path.join(os.homedir(), '.gemini', 'agy-cost-tracker');
  let brainDir = path.join(os.homedir(), '.gemini', 'antigravity', 'brain');
  let brainDirExplicit = false;
  let help = false;

  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === '--dry-run') {
      dryRun = true;
    } else if (arg === '--cycle') {
      useCycle = true;
    } else if (arg === '--help' || arg === '-h') {
      help = true;
    } else if (arg === '--since' && argv[i + 1]) {
      since = argv[i + 1];
      i += 1;
    } else if (arg.startsWith('--since=')) {
      since = arg.slice('--since='.length);
    } else if (arg === '--data-dir' && argv[i + 1]) {
      dataDir = path.resolve(argv[i + 1]);
      i += 1;
    } else if (arg.startsWith('--data-dir=')) {
      dataDir = path.resolve(arg.slice('--data-dir='.length));
    } else if (arg === '--brain-dir' && argv[i + 1]) {
      brainDir = path.resolve(argv[i + 1]);
      brainDirExplicit = true;
      i += 1;
    } else if (arg.startsWith('--brain-dir=')) {
      brainDir = path.resolve(arg.slice('--brain-dir='.length));
      brainDirExplicit = true;
    } else {
      throw new Error(`Unknown option: ${arg}`);
    }
  }

  if (since && !/^\d{4}-\d{2}-\d{2}$/.test(since)) {
    throw new Error(`Invalid --since date "${since}". Expected YYYY-MM-DD.`);
  }
  if (!since && !useCycle) {
    useCycle = true;
  }

  return { since, useCycle, dryRun, dataDir, brainDir, brainDirExplicit, help };
}

function discoverBrainDirs(args) {
  if (args.brainDirExplicit) {
    return [args.brainDir];
  }
  const candidates = [
    path.join(os.homedir(), '.gemini', 'antigravity', 'brain'),
    path.join(os.homedir(), '.gemini', 'antigravity-ide', 'brain'),
    path.join(os.homedir(), '.gemini', 'antigravity-cli', 'brain'),
  ];
  const existing = candidates.filter((d) => fs.existsSync(d));
  return existing.length > 0 ? existing : [args.brainDir];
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

function getMonthKey(value) {
  const d = value instanceof Date ? value : new Date(value);
  if (Number.isNaN(d.getTime())) {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}`;
  }
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}`;
}

function shiftYearMonth(year, monthIndex, delta) {
  const total = year * 12 + monthIndex + delta;
  return [Math.floor(total / 12), ((total % 12) + 12) % 12];
}

function cycleStartDateKey(today, resetDay) {
  const rd = Math.min(28, Math.max(1, Math.floor(Number(resetDay) || 1)));
  if (rd === 1) {
    return getLocalDateKey(new Date(today.getFullYear(), today.getMonth(), 1));
  }
  const [sy, sm] = today.getDate() >= rd
    ? [today.getFullYear(), today.getMonth()]
    : shiftYearMonth(today.getFullYear(), today.getMonth(), -1);
  return getLocalDateKey(new Date(sy, sm, rd));
}

function loadConfig(dataDir) {
  const configPath = path.join(dataDir, 'config.json');
  try {
    const raw = fs.readFileSync(configPath, 'utf8');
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

function resolveModelPricing(modelName, config) {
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

function computeUsdFromTokens({ inputTokens, outputTokens, cacheReadTokens }, modelName, config) {
  const rates = resolveModelPricing(modelName, config);
  const input = Math.max(0, Number(inputTokens || 0));
  const output = Math.max(0, Number(outputTokens || 0));
  const cacheRead = Math.max(0, Number(cacheReadTokens || 0));
  const nonCachedInput = Math.max(0, input - cacheRead);
  const usd =
    (nonCachedInput / 1_000_000) * Number(rates.input || 0) +
    (cacheRead / 1_000_000) * Number(rates.cacheRead || 0) +
    (output / 1_000_000) * Number(rates.output || 0);
  return roundUsd(usd);
}

function roundUsd(value) {
  return Math.round(Math.max(0, Number(value || 0)) * 1_000_000) / 1_000_000;
}

function readLedger(dataDir, monthKey) {
  const filePath = path.join(dataDir, `ledger-${monthKey}.json`);
  try {
    const raw = fs.readFileSync(filePath, 'utf8');
    const parsed = JSON.parse(raw);
    if (parsed && typeof parsed === 'object' && parsed.conversations && typeof parsed.conversations === 'object') {
      return { ledger: parsed, existed: true };
    }
  } catch {
    // missing or unreadable ledger
  }
  return {
    ledger: {
      version: 1,
      month: monthKey,
      updatedAt: new Date().toISOString(),
      conversations: {},
    },
    existed: false,
  };
}

function writeLedgerAtomic(dataDir, monthKey, ledger) {
  fs.mkdirSync(dataDir, { recursive: true });
  const filePath = path.join(dataDir, `ledger-${monthKey}.json`);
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

function extractTextLength(val) {
  if (!val) return 0;
  if (typeof val === 'string') return val.length;
  if (Array.isArray(val)) {
    let total = 0;
    for (const item of val) total += extractTextLength(item);
    return total;
  }
  if (typeof val === 'object') {
    if (typeof val.text === 'string') return val.text.length;
    if (typeof val.content === 'string') return val.content.length;
    if (val.parts) return extractTextLength(val.parts);
    if (val.content) return extractTextLength(val.content);
    try {
      return JSON.stringify(val).length;
    } catch {
      return 0;
    }
  }
  return 0;
}

function extractStepTimestamp(obj) {
  const raw = obj?.created_at || obj?.timestamp || obj?.time;
  if (typeof raw !== 'string' || !raw.trim()) return '';
  const ms = Date.parse(raw);
  return Number.isFinite(ms) ? new Date(ms).toISOString() : '';
}

function cleanTitle(raw) {
  if (typeof raw !== 'string') return '';
  const cleaned = raw.replace(/<\/?USER_REQUEST>/gi, '').replace(/\s+/g, ' ').trim();
  return cleaned ? cleaned.slice(0, 60) : '';
}

function looksSyntheticTitle(title, id) {
  const t = String(title || '').trim();
  if (!t) return true;
  if (id && (t === id || t === id.slice(0, 12))) return true;
  return false;
}

async function loadSummaryDbMetadata(brainDir) {
  const parentById = new Map();
  const titleById = new Map();
  const dbPath = path.join(path.dirname(brainDir), 'conversation_summaries.db');
  if (!fs.existsSync(dbPath)) {
    return { parentById, titleById, usedDb: false };
  }

  let db = null;
  try {
    const sqlite = await import('node:sqlite');
    if (typeof sqlite.DatabaseSync !== 'function') {
      return { parentById, titleById, usedDb: false };
    }
    db = new sqlite.DatabaseSync(dbPath, { readOnly: true });

    try {
      const rows = db
        .prepare('SELECT conversation_id, title, parent_conversation_id FROM conversation_summaries')
        .all();
      for (const row of rows) {
        const cid = String(row?.conversation_id || '').trim();
        if (!cid) continue;
        const pid = String(row?.parent_conversation_id || '').trim();
        if (pid && pid !== cid) parentById.set(cid, pid);
        const title = cleanTitle(row?.title);
        if (title) titleById.set(cid, title);
      }
    } catch {
      // schema may differ on older versions
    }

    try {
      const parentRows = db
        .prepare('SELECT conversation_id, parent_id FROM conversation_parents')
        .all();
      for (const row of parentRows) {
        const cid = String(row?.conversation_id || '').trim();
        const pid = String(row?.parent_id || '').trim();
        if (cid && pid && pid !== cid && !parentById.has(cid)) {
          parentById.set(cid, pid);
        }
      }
    } catch {
      // optional table
    }

    return { parentById, titleById, usedDb: true };
  } catch {
    return { parentById, titleById, usedDb: false };
  } finally {
    try {
      db?.close();
    } catch {
      // ignore close error
    }
  }
}

function resolveRootId(convId, parentById) {
  let cur = convId;
  const visited = new Set([cur]);
  for (let depth = 0; depth < 24; depth += 1) {
    const parent = parentById.get(cur);
    if (!parent || visited.has(parent)) break;
    visited.add(parent);
    cur = parent;
  }
  return cur;
}

async function parseTranscript(filePath, fallbackIso, config) {
  let exactInput = 0;
  let exactOutput = 0;
  let exactCacheRead = 0;
  let exactUsd = 0;
  let hasExactTokens = false;

  let estInputChars = 0;
  let estOutputChars = 0;
  let detectedTitle = '';
  let detectedModel = '';
  let firstSeenAt = '';
  let updatedAt = '';

  const stream = fs.createReadStream(filePath, { encoding: 'utf8' });
  const rl = readline.createInterface({ input: stream, crlfDelay: Infinity });

  for await (const line of rl) {
    const trimmed = line.trim();
    if (!trimmed) continue;

    let obj;
    try {
      obj = JSON.parse(trimmed);
    } catch {
      estInputChars += trimmed.length;
      continue;
    }

    const ts = extractStepTimestamp(obj);
    if (ts) {
      if (!firstSeenAt || ts < firstSeenAt) firstSeenAt = ts;
      if (!updatedAt || ts > updatedAt) updatedAt = ts;
    }

    if (typeof obj.modelName === 'string' && obj.modelName.trim()) {
      detectedModel = obj.modelName.trim();
    } else if (typeof obj.model === 'string' && obj.model.trim()) {
      detectedModel = obj.model.trim();
    }

    const hasTopLevel =
      obj.input_tokens !== undefined ||
      obj.output_tokens !== undefined ||
      obj.cache_read_tokens !== undefined;

    if (hasTopLevel) {
      const freshIn = Math.max(0, Number(obj.input_tokens ?? 0));
      const cacheTok = Math.max(0, Number(obj.cache_read_tokens ?? 0));
      const outTok = Math.max(0, Number(obj.output_tokens ?? 0));
      if (freshIn > 0 || cacheTok > 0 || outTok > 0) {
        const stepModel =
          (typeof obj.modelName === 'string' && obj.modelName.trim()) ||
          (typeof obj.model === 'string' && obj.model.trim()) ||
          detectedModel ||
          'unknown';
        const totalIn = freshIn + cacheTok;
        hasExactTokens = true;
        exactInput += totalIn;
        exactCacheRead += cacheTok;
        exactOutput += outTok;
        exactUsd += computeUsdFromTokens(
          { inputTokens: totalIn, outputTokens: outTok, cacheReadTokens: cacheTok },
          stepModel,
          config,
        );
        continue;
      }
    }

    const usage =
      obj.usageMetadata ||
      obj.usage_metadata ||
      obj.tokenUsage ||
      obj.token_usage ||
      obj.usage ||
      obj.metadata?.usageMetadata ||
      obj.metadata?.tokenUsage ||
      null;

    if (usage && typeof usage === 'object') {
      const inTok = Math.max(
        0,
        Number(
          usage.promptTokenCount ??
            usage.prompt_token_count ??
            usage.inputTokens ??
            usage.input_tokens ??
            0,
        ),
      );
      const outTok = Math.max(
        0,
        Number(
          usage.candidatesTokenCount ??
            usage.candidates_token_count ??
            usage.outputTokens ??
            usage.output_tokens ??
            0,
        ),
      );
      const cacheTok = Math.max(
        0,
        Number(
          usage.cachedContentTokenCount ??
            usage.cached_content_token_count ??
            usage.cacheReadTokens ??
            usage.cache_read_tokens ??
            0,
        ),
      );
      if (inTok > 0 || outTok > 0 || cacheTok > 0) {
        const stepModel =
          (typeof obj.modelName === 'string' && obj.modelName.trim()) ||
          (typeof obj.model === 'string' && obj.model.trim()) ||
          detectedModel ||
          'unknown';
        hasExactTokens = true;
        exactInput += inTok;
        exactCacheRead += cacheTok;
        exactOutput += outTok;
        exactUsd += computeUsdFromTokens(
          { inputTokens: inTok, outputTokens: outTok, cacheReadTokens: cacheTok },
          stepModel,
          config,
        );
        continue;
      }
    }

    const role = String(obj.role || obj.author || '').toLowerCase();
    const type = String(obj.type || '').toLowerCase();
    const len =
      extractTextLength(obj.content ?? obj.message ?? obj.parts ?? obj.text ?? obj) +
      extractTextLength(obj.thought ?? obj.thinking);

    if (!detectedTitle && (role === 'user' || role === 'human' || type === 'user_input')) {
      const rawText = typeof obj.text === 'string' ? obj.text : typeof obj.content === 'string' ? obj.content : '';
      const candidate = cleanTitle(rawText);
      if (candidate) detectedTitle = candidate;
    }

    const isModelOutput =
      ['planner_response', 'model_response', 'assistant', 'thought', 'notify_user'].includes(type) ||
      ['model', 'assistant', 'planner', 'thought'].includes(role);
    if (isModelOutput) {
      estOutputChars += len;
    } else {
      estInputChars += len;
    }
  }

  const effectiveUpdated = updatedAt || fallbackIso;
  const effectiveFirstSeen = firstSeenAt || effectiveUpdated;

  if (hasExactTokens) {
    return {
      inputTokens: exactInput,
      cacheReadTokens: exactCacheRead,
      outputTokens: exactOutput,
      totalUsd: roundUsd(exactUsd),
      source: 'app_exact',
      isExact: true,
      model: detectedModel || 'unknown',
      title: detectedTitle,
      firstSeenAt: effectiveFirstSeen,
      updatedAt: effectiveUpdated,
    };
  }

  const estIn = Math.ceil(estInputChars / 4);
  const estOut = Math.ceil(estOutputChars / 4);
  const model = detectedModel || 'unknown';
  return {
    inputTokens: estIn,
    cacheReadTokens: 0,
    outputTokens: estOut,
    totalUsd: computeUsdFromTokens({ inputTokens: estIn, outputTokens: estOut, cacheReadTokens: 0 }, model, config),
    source: 'app_estimated',
    isExact: false,
    model,
    title: detectedTitle,
    firstSeenAt: effectiveFirstSeen,
    updatedAt: effectiveUpdated,
  };
}

function mergeConversation(prev, rootId, rootItem, subItems, dbTitle) {
  const prevExists = Boolean(prev && typeof prev === 'object' && Object.keys(prev).length > 0);
  const prevSource = String(prev?.source || '');
  const prevSubagents = { ...(prev?.subagents || {}) };
  let subChanged = false;

  for (const sub of subItems) {
    if (sub.inputTokens <= 0 && sub.outputTokens <= 0 && sub.totalUsd <= 0) continue;
    const prevSub = prevSubagents[sub.id] || {};
    const prevSubExact = prevSub.source === 'app_exact' || prevSub.source === 'cli_exact';
    if (!sub.isExact && prevSubExact) continue;

    const upgradingSub = sub.isExact && !prevSubExact;
    const nextSub = {
      model: sub.model !== 'unknown' ? sub.model : (prevSub.model || 'unknown'),
      source: sub.isExact ? 'app_exact' : (prevSub.source || 'app_estimated'),
      input_tokens: upgradingSub ? sub.inputTokens : Math.max(Number(prevSub.input_tokens || 0), sub.inputTokens),
      cache_read_tokens: upgradingSub
        ? sub.cacheReadTokens
        : Math.max(Number(prevSub.cache_read_tokens || 0), sub.cacheReadTokens),
      output_tokens: upgradingSub ? sub.outputTokens : Math.max(Number(prevSub.output_tokens || 0), sub.outputTokens),
      total_usd: upgradingSub ? sub.totalUsd : Math.max(Number(prevSub.total_usd || 0), sub.totalUsd),
      updated_at:
        sub.updatedAt && (!prevSub.updated_at || sub.updatedAt > prevSub.updated_at)
          ? sub.updatedAt
          : (prevSub.updated_at || sub.updatedAt),
    };

    if (
      prevSub.source !== nextSub.source ||
      prevSub.model !== nextSub.model ||
      Number(prevSub.input_tokens || 0) !== nextSub.input_tokens ||
      Number(prevSub.cache_read_tokens || 0) !== nextSub.cache_read_tokens ||
      Number(prevSub.output_tokens || 0) !== nextSub.output_tokens ||
      Math.abs(Number(prevSub.total_usd || 0) - nextSub.total_usd) > 1e-6 ||
      prevSub.updated_at !== nextSub.updated_at
    ) {
      prevSubagents[sub.id] = nextSub;
      subChanged = true;
    }
  }

  let subUsd = 0;
  let subIn = 0;
  let subCache = 0;
  let subOut = 0;
  let latestSubUpdated = '';
  for (const s of Object.values(prevSubagents)) {
    subUsd += Math.max(0, Number(s.total_usd || 0));
    subIn += Math.max(0, Number(s.input_tokens || 0));
    subCache += Math.max(0, Number(s.cache_read_tokens || 0));
    subOut += Math.max(0, Number(s.output_tokens || 0));
    if (s.updated_at && s.updated_at > latestSubUpdated) latestSubUpdated = s.updated_at;
  }
  subUsd = roundUsd(subUsd);

  if (prevSource === 'cli_exact') {
    if (!subChanged) return { changed: false, status: 'unchanged', entry: prev };
    const prevOwnUsd = Number.isFinite(Number(prev.own_usd))
      ? Math.max(0, Number(prev.own_usd))
      : Math.max(0, Number(prev.total_usd || 0) - Number(prev.subagent_usd || 0));
    const nextEntry = {
      ...prev,
      subagents: prevSubagents,
      subagent_usd: subUsd,
      total_usd: roundUsd(prevOwnUsd + subUsd),
      updated_at:
        latestSubUpdated && (!prev.updated_at || latestSubUpdated > prev.updated_at)
          ? latestSubUpdated
          : prev.updated_at,
    };
    return { changed: true, status: 'updated', entry: nextEntry };
  }

  const prevWasExact = prevSource === 'app_exact';
  let ownUsd = Number.isFinite(Number(prev?.own_usd))
    ? Math.max(0, Number(prev.own_usd))
    : Math.max(0, Number(prev?.total_usd || 0) - Number(prev?.subagent_usd || 0));
  let ownIn = Math.max(0, Number(prev?.own_input_tokens ?? prev?.input_tokens ?? 0));
  let ownCache = Math.max(0, Number(prev?.own_cache_read_tokens ?? 0));
  let ownOut = Math.max(0, Number(prev?.own_output_tokens ?? prev?.output_tokens ?? 0));
  let nextSource = prevSource || 'app_estimated';
  let nextModel = prev?.model || 'unknown';
  let firstSeenAt = prev?.first_seen_at || '';
  let updatedAt = prev?.updated_at || '';

  if (rootItem) {
    const keepPrevOwn = !rootItem.isExact && prevWasExact;
    const upgradingRoot = rootItem.isExact && !prevWasExact;
    if (!keepPrevOwn) {
      ownUsd = upgradingRoot ? rootItem.totalUsd : Math.max(ownUsd, rootItem.totalUsd);
      ownIn = upgradingRoot ? rootItem.inputTokens : Math.max(ownIn, rootItem.inputTokens);
      ownCache = upgradingRoot ? rootItem.cacheReadTokens : Math.max(ownCache, rootItem.cacheReadTokens);
      ownOut = upgradingRoot ? rootItem.outputTokens : Math.max(ownOut, rootItem.outputTokens);
    }
    if (rootItem.isExact || prevWasExact) nextSource = 'app_exact';
    if (rootItem.model && rootItem.model !== 'unknown') nextModel = rootItem.model;
    if (rootItem.firstSeenAt && (!firstSeenAt || rootItem.firstSeenAt < firstSeenAt)) firstSeenAt = rootItem.firstSeenAt;
    if (rootItem.updatedAt && (!updatedAt || rootItem.updatedAt > updatedAt)) updatedAt = rootItem.updatedAt;
  }

  if (latestSubUpdated && (!updatedAt || latestSubUpdated > updatedAt)) {
    updatedAt = latestSubUpdated;
  }
  if (!firstSeenAt) firstSeenAt = updatedAt || new Date().toISOString();
  if (!updatedAt) updatedAt = firstSeenAt;

  const preferredTitle = !looksSyntheticTitle(prev?.title, rootId)
    ? prev.title
    : (dbTitle || rootItem?.title || rootId.slice(0, 12));

  const totalInput = ownIn + subIn;
  const totalCache = ownCache + subCache;
  const totalOutput = ownOut + subOut;
  const totalUsd = roundUsd(ownUsd + subUsd);

  const nextEntry = {
    ...(prev || {}),
    conversation_id: rootId,
    title: preferredTitle,
    model: nextModel,
    source: nextSource,
    own_usd: roundUsd(ownUsd),
    own_input_tokens: ownIn,
    own_cache_read_tokens: ownCache,
    own_output_tokens: ownOut,
    input_tokens: totalInput,
    cache_read_tokens: totalCache,
    output_tokens: totalOutput,
    total_tokens: totalInput + totalOutput,
    subagent_usd: subUsd,
    total_usd: totalUsd,
    subagents: prevSubagents,
    first_seen_at: firstSeenAt,
    updated_at: updatedAt,
  };

  const changed =
    !prevExists ||
    subChanged ||
    prev.title !== nextEntry.title ||
    prev.model !== nextEntry.model ||
    prev.source !== nextEntry.source ||
    Math.abs(Number(prev.own_usd || 0) - nextEntry.own_usd) > 1e-6 ||
    Number(prev.own_input_tokens || 0) !== nextEntry.own_input_tokens ||
    Number(prev.own_cache_read_tokens || 0) !== nextEntry.own_cache_read_tokens ||
    Number(prev.own_output_tokens || 0) !== nextEntry.own_output_tokens ||
    Number(prev.total_tokens || 0) !== nextEntry.total_tokens ||
    Math.abs(Number(prev.total_usd || 0) - nextEntry.total_usd) > 1e-6 ||
    Math.abs(Number(prev.subagent_usd || 0) - nextEntry.subagent_usd) > 1e-6 ||
    prev.updated_at !== nextEntry.updated_at;

  if (!changed) return { changed: false, status: 'unchanged', entry: prev };
  const status = !prevExists
    ? 'added'
    : (nextEntry.source === 'app_exact' && prevSource !== 'app_exact' ? 'upgraded' : 'updated');
  return { changed: true, status, entry: nextEntry };
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.help) {
    printHelp();
    return;
  }

  const config = loadConfig(args.dataDir);
  const resetDay = Math.min(28, Math.max(1, Math.floor(Number(config.billingResetDay) || 1)));
  const sinceKey = args.since || cycleStartDateKey(new Date(), resetDay);
  const [sy, sm, sd] = sinceKey.split('-').map(Number);
  const sinceStartMs = new Date(sy, sm - 1, sd, 0, 0, 0, 0).getTime();
  // Allow a 24h mtime cushion so UTC/local edge cases are not skipped before checking step timestamps.
  const mtimeCutoffMs = sinceStartMs - 86_400_000;

  const brainDirs = discoverBrainDirs(args);
  const existingBrainDirs = brainDirs.filter((d) => fs.existsSync(d));
  if (existingBrainDirs.length === 0) {
    console.log(`No Antigravity brain directory found at ${brainDirs.join(', ')}. Nothing to backfill.`);
    return;
  }

  const parentById = new Map();
  const titleById = new Map();
  let usedDb = false;
  const candidateById = new Map();

  for (const bDir of existingBrainDirs) {
    const meta = await loadSummaryDbMetadata(bDir);
    usedDb = usedDb || meta.usedDb;
    for (const [k, v] of meta.parentById.entries()) {
      if (!parentById.has(k)) parentById.set(k, v);
    }
    for (const [k, v] of meta.titleById.entries()) {
      if (!titleById.has(k)) titleById.set(k, v);
    }

    const dirEntries = fs.readdirSync(bDir, { withFileTypes: true });
    for (const ent of dirEntries) {
      if (!ent.isDirectory()) continue;
      const convId = ent.name;
      const transcriptPath = path.join(bDir, convId, '.system_generated', 'logs', 'transcript.jsonl');
      let stat;
      try {
        stat = fs.statSync(transcriptPath);
      } catch {
        continue;
      }
      if (!stat.isFile() || stat.mtimeMs < mtimeCutoffMs) continue;
      const existing = candidateById.get(convId);
      if (!existing || stat.mtimeMs > existing.mtimeMs) {
        candidateById.set(convId, {
          convId,
          transcriptPath,
          mtimeMs: stat.mtimeMs,
          mtimeIso: stat.mtime.toISOString(),
        });
      }
    }
  }

  const candidates = Array.from(candidateById.values());

  const grouped = new Map();
  let scanned = 0;
  let skippedBeforeSince = 0;
  let exactTranscripts = 0;
  let estTranscripts = 0;

  for (const item of candidates) {
    const parsed = await parseTranscript(item.transcriptPath, item.mtimeIso, config);
    scanned += 1;
    if (getLocalDateKey(parsed.updatedAt) < sinceKey) {
      skippedBeforeSince += 1;
      continue;
    }
    if (parsed.isExact) exactTranscripts += 1;
    else estTranscripts += 1;

    const rootId = resolveRootId(item.convId, parentById);
    const isSubagent = rootId !== item.convId;
    if (!grouped.has(rootId)) {
      grouped.set(rootId, { rootItem: null, subItems: [] });
    }
    const bucket = grouped.get(rootId);
    if (isSubagent) {
      bucket.subItems.push({ id: item.convId, ...parsed });
    } else {
      bucket.rootItem = { id: item.convId, ...parsed };
    }
  }

  const byMonth = new Map();
  for (const [rootId, bucket] of grouped.entries()) {
    let latestIso = bucket.rootItem?.updatedAt || '';
    for (const sub of bucket.subItems) {
      if (sub.updatedAt && sub.updatedAt > latestIso) latestIso = sub.updatedAt;
    }
    const monthKey = getMonthKey(latestIso || new Date());
    if (!byMonth.has(monthKey)) byMonth.set(monthKey, []);
    byMonth.get(monthKey).push({ rootId, bucket });
  }

  const monthsSorted = Array.from(byMonth.keys()).sort();
  let totalAdded = 0;
  let totalUpgraded = 0;
  let totalUpdated = 0;
  let totalUnchanged = 0;
  let totalUsdWindow = 0;
  let totalTokensWindow = 0;

  const monthSummaries = [];
  for (const monthKey of monthsSorted) {
    const { ledger } = readLedger(args.dataDir, monthKey);
    let added = 0;
    let upgraded = 0;
    let updated = 0;
    let unchanged = 0;
    let dirty = false;

    for (const { rootId, bucket } of byMonth.get(monthKey)) {
      const prev = ledger.conversations[rootId];
      const dbTitle = titleById.get(rootId) || '';
      const result = mergeConversation(prev, rootId, bucket.rootItem, bucket.subItems, dbTitle);
      if (result.entry) {
        totalUsdWindow += Number(result.entry.total_usd || 0);
        totalTokensWindow += Number(result.entry.total_tokens || 0);
      }
      if (result.changed) {
        ledger.conversations[rootId] = result.entry;
        dirty = true;
      }
      if (result.status === 'added') added += 1;
      else if (result.status === 'upgraded') upgraded += 1;
      else if (result.status === 'updated') updated += 1;
      else unchanged += 1;
    }

    if (dirty && !args.dryRun) {
      writeLedgerAtomic(args.dataDir, monthKey, ledger);
    }

    totalAdded += added;
    totalUpgraded += upgraded;
    totalUpdated += updated;
    totalUnchanged += unchanged;
    monthSummaries.push({ monthKey, added, upgraded, updated, unchanged, wrote: dirty && !args.dryRun });
  }

  const mode = args.dryRun ? 'DRY RUN' : 'APPLIED';
  console.log(`\nAGY History Backfill (${mode})`);
  console.log(`Since: ${sinceKey}${args.useCycle && !args.since ? ` (billingResetDay=${resetDay})` : ''}`);
  console.log(`Data dir: ${args.dataDir}`);
  console.log(`Brain dirs: ${existingBrainDirs.join(', ')}`);
  console.log(`Parent metadata DB: ${usedDb ? 'loaded (conversation_summaries.db)' : 'unavailable (standalone mode)'}`);
  console.log(
    `Scanned: ${scanned} transcripts (${exactTranscripts} exact, ${estTranscripts} estimated, ${skippedBeforeSince} older than ${sinceKey})`,
  );
  console.log(`Root conversations in window: ${grouped.size}`);
  console.log(
    `Changes: +${totalAdded} added, ${totalUpgraded} upgraded to exact, ${totalUpdated} updated, ${totalUnchanged} unchanged`,
  );
  console.log(
    `Window totals (post-merge): $${totalUsdWindow.toFixed(2)} est API value, ${totalTokensWindow.toLocaleString('en-US')} tokens`,
  );

  for (const ms of monthSummaries) {
    const action = args.dryRun ? 'would write' : (ms.wrote ? 'wrote' : 'no changes');
    console.log(
      `  ledger-${ms.monthKey}.json: +${ms.added} added, ${ms.upgraded} upgraded, ${ms.updated} updated, ${ms.unchanged} unchanged (${action})`,
    );
  }
  console.log('');
}

main().catch((err) => {
  console.error(`backfill failed: ${err?.message || err}`);
  process.exitCode = 1;
});
