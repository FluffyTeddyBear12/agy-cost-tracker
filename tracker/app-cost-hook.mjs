import fs from 'node:fs';
import {
  computeUsdFromTokens,
  formatStatusSummary,
  getMonthKey,
  loadConfig,
  readLedger,
  readStdinSync,
  sumMonthlyTotalUsd,
  writeLedgerAtomic,
} from './lib.mjs';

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

function parseTranscriptUsage(transcriptPath, config) {
  if (!transcriptPath || typeof transcriptPath !== 'string' || !fs.existsSync(transcriptPath)) {
    return null;
  }

  const raw = fs.readFileSync(transcriptPath, 'utf8');
  const lines = raw.split(/\r?\n/);

  let exactInput = 0;
  let exactOutput = 0;
  let exactCacheRead = 0;
  let exactUsd = 0;
  let hasExactTokens = false;

  let estInputChars = 0;
  let estOutputChars = 0;
  let detectedTitle = '';
  let detectedModel = '';

  for (const line of lines) {
    const trimmed = line.trim();
    if (!trimmed) continue;
    let obj;
    try {
      obj = JSON.parse(trimmed);
    } catch {
      estInputChars += trimmed.length;
      continue;
    }

    if (typeof obj.modelName === 'string' && obj.modelName.trim()) {
      detectedModel = obj.modelName.trim();
    } else if (typeof obj.model === 'string' && obj.model.trim()) {
      detectedModel = obj.model.trim();
    }

    // 1. Check top-level exact token counts emitted by Antigravity PLANNER_RESPONSE steps.
    // Note: top-level `input_tokens` is fresh non-cached input (does NOT include `cache_read_tokens`).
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
      const inTok = Number(
        usage.promptTokenCount ??
          usage.prompt_token_count ??
          usage.inputTokens ??
          usage.input_tokens ??
          0,
      );
      const outTok = Number(
        usage.candidatesTokenCount ??
          usage.candidates_token_count ??
          usage.outputTokens ??
          usage.output_tokens ??
          0,
      );
      const cacheTok = Number(
        usage.cachedContentTokenCount ??
          usage.cached_content_token_count ??
          usage.cacheReadTokens ??
          usage.cache_read_tokens ??
          0,
      );
      if (inTok > 0 || outTok > 0 || cacheTok > 0) {
        const stepModel =
          (typeof obj.modelName === 'string' && obj.modelName.trim()) ||
          (typeof obj.model === 'string' && obj.model.trim()) ||
          detectedModel ||
          'unknown';
        hasExactTokens = true;
        exactInput += Math.max(0, inTok);
        exactOutput += Math.max(0, outTok);
        exactCacheRead += Math.max(0, cacheTok);
        exactUsd += computeUsdFromTokens(
          { inputTokens: Math.max(0, inTok), outputTokens: Math.max(0, outTok), cacheReadTokens: Math.max(0, cacheTok) },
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
      extractTextLength(obj.thought);
    if (!detectedTitle && (role === 'user' || role === 'human' || type === 'user_input')) {
      const text = typeof obj.text === 'string' ? obj.text : typeof obj.content === 'string' ? obj.content : '';
      const cleaned = text.replace(/<\/?USER_REQUEST>/gi, '').replace(/\s+/g, ' ').trim();
      if (cleaned) {
        detectedTitle = cleaned.slice(0, 60);
      }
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

  if (hasExactTokens) {
    return {
      inputTokens: exactInput,
      outputTokens: exactOutput,
      cacheReadTokens: exactCacheRead,
      exactUsd: Math.round(exactUsd * 1_000_000) / 1_000_000,
      source: 'app_exact',
      hasRealTokenMeta: true,
      detectedTitle,
      detectedModel,
    };
  }

  return {
    inputTokens: Math.ceil(estInputChars / 4),
    outputTokens: Math.ceil(estOutputChars / 4),
    cacheReadTokens: 0,
    exactUsd: 0,
    source: 'app_estimated',
    hasRealTokenMeta: false,
    detectedTitle,
    detectedModel,
  };
}

function handleStop(payload, config) {
  const monthKey = getMonthKey();
  const ledger = readLedger(monthKey);

  const convId = String(payload?.conversationId || payload?.conversation_id || '').trim();
  const rootId = String(payload?.rootConversationId || payload?.root_conversation_id || convId || '').trim();
  if (!rootId) return {};

  const isSubagent = Boolean(convId && rootId && convId !== rootId);
  const parsed = parseTranscriptUsage(payload?.transcriptPath || payload?.transcript_path, config);
  const modelName = String(payload?.modelName || payload?.model || parsed?.detectedModel || 'unknown').trim();

  const inputTokens = Math.max(0, Number(parsed?.inputTokens || 0));
  const outputTokens = Math.max(0, Number(parsed?.outputTokens || 0));
  const cacheReadTokens = Math.max(0, Number(parsed?.cacheReadTokens || 0));
  const isExact = Boolean(parsed?.hasRealTokenMeta);
  const computedUsd = isExact
    ? Math.max(0, Number(parsed?.exactUsd || 0))
    : computeUsdFromTokens({ inputTokens, outputTokens, cacheReadTokens }, modelName, config);

  const nowIso = new Date().toISOString();
  const prev = ledger.conversations[rootId] || {};

  // Never downgrade an existing cli_exact entry
  if (prev.source === 'cli_exact') {
    if (isSubagent && (computedUsd > 0 || inputTokens > 0 || outputTokens > 0)) {
      const subagents = { ...(prev.subagents || {}) };
      const prevSub = subagents[convId] || {};
      const upgradingSub = isExact && prevSub.source !== 'app_exact' && prevSub.source !== 'cli_exact';
      const keepPrevSub = !isExact && (prevSub.source === 'app_exact' || prevSub.source === 'cli_exact');
      if (!keepPrevSub) {
        subagents[convId] = {
          model: modelName,
          source: isExact ? 'app_exact' : (prevSub.source || 'app_estimated'),
          input_tokens: upgradingSub ? inputTokens : Math.max(Number(prevSub.input_tokens || 0), inputTokens),
          cache_read_tokens: upgradingSub ? cacheReadTokens : Math.max(Number(prevSub.cache_read_tokens || 0), cacheReadTokens),
          output_tokens: upgradingSub ? outputTokens : Math.max(Number(prevSub.output_tokens || 0), outputTokens),
          total_usd: upgradingSub ? computedUsd : Math.max(Number(prevSub.total_usd || 0), computedUsd),
          updated_at: nowIso,
        };
        const rolledSubUsd = Object.values(subagents).reduce((acc, s) => acc + Number(s.total_usd || 0), 0);
        const prevOwnUsd = Number.isFinite(Number(prev.own_usd))
          ? Math.max(0, Number(prev.own_usd))
          : Math.max(0, Number(prev.total_usd || 0) - Number(prev.subagent_usd || 0));
        const nextSubUsd = Math.round(rolledSubUsd * 1_000_000) / 1_000_000;
        ledger.conversations[rootId] = {
          ...prev,
          subagents,
          subagent_usd: nextSubUsd,
          total_usd: Math.round((prevOwnUsd + nextSubUsd) * 1_000_000) / 1_000_000,
          updated_at: nowIso,
        };
        writeLedgerAtomic(ledger, monthKey);
      }
    }
    return {};
  }

  const prevWasExact = prev.source === 'app_exact';
  const upgradingRoot = isExact && !prevWasExact;
  const keepPrevOwn = !isExact && prevWasExact;

  const subagents = { ...(prev.subagents || {}) };
  let ownUsd = Number(prev.own_usd ?? (Number(prev.total_usd || 0) - Number(prev.subagent_usd || 0)));
  if (!Number.isFinite(ownUsd) || ownUsd < 0) ownUsd = 0;

  let ownInputTokens = Number(prev.own_input_tokens ?? prev.input_tokens ?? 0);
  let ownCacheReadTokens = Number(prev.own_cache_read_tokens ?? 0);
  let ownOutputTokens = Number(prev.own_output_tokens ?? prev.output_tokens ?? 0);

  if (isSubagent) {
    const prevSub = subagents[convId] || {};
    const prevSubExact = prevSub.source === 'app_exact' || prevSub.source === 'cli_exact';
    const upgradingSub = isExact && !prevSubExact;
    const keepPrevSub = !isExact && prevSubExact;
    if (!keepPrevSub) {
      subagents[convId] = {
        model: modelName,
        source: isExact ? 'app_exact' : (prevSub.source || 'app_estimated'),
        input_tokens: upgradingSub ? inputTokens : Math.max(Number(prevSub.input_tokens || 0), inputTokens),
        cache_read_tokens: upgradingSub ? cacheReadTokens : Math.max(Number(prevSub.cache_read_tokens || 0), cacheReadTokens),
        output_tokens: upgradingSub ? outputTokens : Math.max(Number(prevSub.output_tokens || 0), outputTokens),
        total_usd: upgradingSub ? computedUsd : Math.max(Number(prevSub.total_usd || 0), computedUsd),
        updated_at: nowIso,
      };
    }
  } else if (!keepPrevOwn) {
    ownUsd = upgradingRoot ? computedUsd : Math.max(ownUsd, computedUsd);
    ownInputTokens = upgradingRoot ? inputTokens : Math.max(ownInputTokens, inputTokens);
    ownCacheReadTokens = upgradingRoot ? cacheReadTokens : Math.max(ownCacheReadTokens, cacheReadTokens);
    ownOutputTokens = upgradingRoot ? outputTokens : Math.max(ownOutputTokens, outputTokens);
  }

  let subUsd = 0;
  let subInputTokens = 0;
  let subCacheReadTokens = 0;
  let subOutputTokens = 0;
  for (const s of Object.values(subagents)) {
    subUsd += Math.max(0, Number(s.total_usd || 0));
    subInputTokens += Math.max(0, Number(s.input_tokens || 0));
    subCacheReadTokens += Math.max(0, Number(s.cache_read_tokens || 0));
    subOutputTokens += Math.max(0, Number(s.output_tokens || 0));
  }
  subUsd = Math.round(subUsd * 1_000_000) / 1_000_000;

  const totalInput = ownInputTokens + subInputTokens;
  const totalCacheRead = ownCacheReadTokens + subCacheReadTokens;
  const totalOutput = ownOutputTokens + subOutputTokens;
  const totalUsd = Math.round((ownUsd + subUsd) * 1_000_000) / 1_000_000;

  const nextSource = isExact || prevWasExact ? 'app_exact' : 'app_estimated';

  ledger.conversations[rootId] = {
    ...prev,
    conversation_id: rootId,
    title: prev.title || parsed?.detectedTitle || rootId.slice(0, 12),
    model: (!isSubagent && modelName !== 'unknown') ? modelName : (prev.model || modelName || 'unknown'),
    source: nextSource,
    own_usd: ownUsd,
    own_input_tokens: ownInputTokens,
    own_cache_read_tokens: ownCacheReadTokens,
    own_output_tokens: ownOutputTokens,
    input_tokens: totalInput,
    cache_read_tokens: totalCacheRead,
    output_tokens: totalOutput,
    total_tokens: totalInput + totalOutput,
    subagent_usd: subUsd,
    total_usd: totalUsd,
    subagents,
    first_seen_at: prev.first_seen_at || nowIso,
    updated_at: nowIso,
  };

  writeLedgerAtomic(ledger, monthKey);
  return {};
}

function handlePreInvocation(payload, config) {
  if (config.showInlineAppRecap === false) return {};
  const invocationNum = Number(payload?.invocationNum ?? payload?.invocation_num ?? -1);
  const convId = String(payload?.conversationId || payload?.conversation_id || '').trim();
  const rootId = String(payload?.rootConversationId || payload?.root_conversation_id || convId || '').trim();

  if (invocationNum !== 0 || !convId || convId !== rootId) {
    return {};
  }

  const ledger = readLedger(getMonthKey());
  const entry = ledger.conversations[rootId];
  if (!entry || (Number(entry.total_tokens || 0) <= 0 && Number(entry.total_usd || 0) <= 0)) {
    return {};
  }

  const monthTotalUsd = sumMonthlyTotalUsd(ledger);
  const summary = formatStatusSummary({
    chatTotalUsd: entry.total_usd,
    chatSubUsd: entry.subagent_usd,
    totalTokens: entry.total_tokens,
    ctxPct: entry.used_percentage,
    monthTotalUsd,
    monthlySubUsd: config.monthlySubUsd,
  });

  return {
    injectSteps: [
      {
        systemMessage: {
          systemMessage: '',
          metadata: {
            user_markdown: summary,
          },
        },
      },
    ],
  };
}

function main() {
  const raw = readStdinSync().trim();
  if (!raw) {
    process.stdout.write('{}\n');
    return;
  }

  const payload = JSON.parse(raw);
  const config = loadConfig();
  const eventName = String(payload?.hookEventName || payload?.hook_event_name || '');

  let result = {};
  if (eventName === 'Stop') {
    result = handleStop(payload, config);
  } else if (eventName === 'PreInvocation') {
    result = handlePreInvocation(payload, config);
  }

  process.stdout.write(`${JSON.stringify(result)}\n`);
}

try {
  main();
} catch {
  process.stdout.write('{}\n');
  process.exitCode = 0;
}
