import {
  App,
  applyDocumentTheme,
} from '@modelcontextprotocol/ext-apps';

const rootEl = document.getElementById('app');

const SERIES_COLORS = [
  'var(--accent-sky)',
  'var(--accent-emerald)',
  'var(--accent-indigo)',
  'var(--accent-amber)',
  'var(--accent-coral)',
  'var(--accent-blue)',
];

const MODEL_FAMILY_ORDER = [
  'Gemini Neon',
  'Gemini Hydrogen',
  'Gemini Helium',
  'Gemini Carbon',
  'Flash Lite',
  'Claude',
  'Other',
];

const state = {
  payload: null,
  loading: true,
  refreshing: false,
  error: '',
  activeTab: 'overview',
  activityMetric: 'usd',
  donutMetric: 'usd',
  search: '',
  familyFilter: 'All',
  sortBy: 'cost',
  expanded: new Set(),
  focusedChatId: null,
  editingBudget: false,
  budgetDraft: '',
  billingResetDraft: '',
  savingBudget: false,
  receivedInitial: false,
  manualTheme: false,
  theme: 'dark',
  motionEnabled: true,
  manualMotion: false,
};

// Living AI ecosystem canvas background (zero deps, zero per-frame allocations, 30fps cap)
const BG_NODE_COUNT = 28;
const BG_PULSE_COUNT = 5;
const BG_LINK_DIST = 140;
const BG_LINK_DIST_SQ = BG_LINK_DIST * BG_LINK_DIST;
const BG_FRAME_INTERVAL_MS = 33.3;

const BG_DARK_COLORS = ['56,189,248', '129,140,248', '52,211,153'];
const BG_LIGHT_COLORS = ['2,132,199', '79,70,229', '4,120,87'];

function seededUnit(seed) {
  const x = Math.sin(seed * 127.1 + 311.7) * 43758.5453123;
  return x - Math.floor(x);
}

const bgNodes = Array.from({ length: BG_NODE_COUNT }, (_, i) => ({
  bx: 0.04 + seededUnit(i * 7 + 1) * 0.92,
  by: 0.04 + seededUnit(i * 7 + 2) * 0.92,
  ax: 0.025 + seededUnit(i * 7 + 3) * 0.045,
  ay: 0.025 + seededUnit(i * 7 + 4) * 0.045,
  fx: 0.14 + seededUnit(i * 7 + 5) * 0.22,
  fy: 0.12 + seededUnit(i * 7 + 6) * 0.2,
  px: seededUnit(i * 11 + 3) * Math.PI * 2,
  py: seededUnit(i * 11 + 9) * Math.PI * 2,
  r: 1.5 + seededUnit(i * 13 + 5) * 1.4,
  ci: i % 3,
}));

const bgPosX = new Float32Array(BG_NODE_COUNT);
const bgPosY = new Float32Array(BG_NODE_COUNT);
const bgLinkA = new Uint8Array(BG_PULSE_COUNT);
const bgLinkB = new Uint8Array(BG_PULSE_COUNT);
const bgPulseSpeed = new Float32Array([0.34, 0.28, 0.41, 0.25, 0.37]);
const bgPulsePhase = new Float32Array([0.05, 0.29, 0.54, 0.72, 0.88]);

let bgCanvasEl = null;
let bgCtx = null;
let bgWidth = 0;
let bgHeight = 0;
let bgRafId = 0;
let bgLastFrameMs = 0;
let bgStaticTimeSec = 14.5;
let bgReducedMotionMql = null;

function shouldAnimateBg() {
  return state.motionEnabled && !document.hidden;
}

function resizeBgCanvas() {
  if (!bgCanvasEl || !bgCtx) return;
  const w = Math.max(0, window.innerWidth || 0);
  const h = Math.max(0, window.innerHeight || 0);
  if (w === 0 || h === 0) {
    bgWidth = 0;
    bgHeight = 0;
    return;
  }
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const pw = Math.round(w * dpr);
  const ph = Math.round(h * dpr);
  if (bgCanvasEl.width !== pw || bgCanvasEl.height !== ph) {
    bgCanvasEl.width = pw;
    bgCanvasEl.height = ph;
  }
  bgWidth = w;
  bgHeight = h;
  bgCtx.setTransform(dpr, 0, 0, dpr, 0, 0);
}

function drawLivingFrame(timeSec) {
  if (!bgCtx || bgWidth <= 0 || bgHeight <= 0) return;
  const dark = state.theme === 'dark';
  const palette = dark ? BG_DARK_COLORS : BG_LIGHT_COLORS;
  const nodeAlpha = dark ? 0.55 : 0.34;
  const haloAlpha = dark ? 0.16 : 0.08;
  const lineMaxAlpha = dark ? 0.18 : 0.095;
  const pulseAlpha = dark ? 0.82 : 0.5;
  const w = bgWidth;
  const h = bgHeight;

  bgCtx.clearRect(0, 0, w, h);

  // Update node positions in-place (zero allocations)
  for (let i = 0; i < BG_NODE_COUNT; i += 1) {
    const n = bgNodes[i];
    const nx = n.bx + Math.sin(timeSec * n.fx + n.px) * n.ax;
    const ny = n.by + Math.cos(timeSec * n.fy + n.py) * n.ay;
    bgPosX[i] = nx * w;
    bgPosY[i] = ny * h;
  }

  // Synapse connections + capture first BG_PULSE_COUNT active links for traveling token sparks
  let foundLinks = 0;
  bgCtx.lineWidth = 1;
  for (let i = 0; i < BG_NODE_COUNT; i += 1) {
    const x1 = bgPosX[i];
    const y1 = bgPosY[i];
    for (let j = i + 1; j < BG_NODE_COUNT; j += 1) {
      const dx = bgPosX[j] - x1;
      const dy = bgPosY[j] - y1;
      const dSq = dx * dx + dy * dy;
      if (dSq > BG_LINK_DIST_SQ) continue;
      const ratio = 1 - Math.sqrt(dSq) / BG_LINK_DIST;
      const a = ratio * ratio * lineMaxAlpha;
      if (a < 0.008) continue;
      bgCtx.strokeStyle = `rgba(${palette[bgNodes[i].ci]},${a.toFixed(3)})`;
      bgCtx.beginPath();
      bgCtx.moveTo(x1, y1);
      bgCtx.lineTo(bgPosX[j], bgPosY[j]);
      bgCtx.stroke();
      if (foundLinks < BG_PULSE_COUNT && ratio > 0.25) {
        bgLinkA[foundLinks] = i;
        bgLinkB[foundLinks] = j;
        foundLinks += 1;
      }
    }
  }

  // Traveling data-pulse sparks along active links
  for (let k = 0; k < foundLinks; k += 1) {
    const aIdx = bgLinkA[k];
    const bIdx = bgLinkB[k];
    const u = (timeSec * bgPulseSpeed[k] + bgPulsePhase[k]) % 1;
    const px = bgPosX[aIdx] + (bgPosX[bIdx] - bgPosX[aIdx]) * u;
    const py = bgPosY[aIdx] + (bgPosY[bIdx] - bgPosY[aIdx]) * u;
    const col = palette[k % 3];
    bgCtx.fillStyle = `rgba(${col},${(pulseAlpha * 0.22).toFixed(3)})`;
    bgCtx.beginPath();
    bgCtx.arc(px, py, 5.2, 0, Math.PI * 2);
    bgCtx.fill();
    bgCtx.fillStyle = `rgba(${col},${pulseAlpha.toFixed(3)})`;
    bgCtx.beginPath();
    bgCtx.arc(px, py, 1.9, 0, Math.PI * 2);
    bgCtx.fill();
  }

  // Neural nodes + soft halos
  for (let i = 0; i < BG_NODE_COUNT; i += 1) {
    const n = bgNodes[i];
    const x = bgPosX[i];
    const y = bgPosY[i];
    const col = palette[n.ci];
    const breathe = 0.85 + 0.15 * Math.sin(timeSec * 0.9 + n.px);
    bgCtx.fillStyle = `rgba(${col},${(haloAlpha * breathe).toFixed(3)})`;
    bgCtx.beginPath();
    bgCtx.arc(x, y, n.r * 3.1, 0, Math.PI * 2);
    bgCtx.fill();
    bgCtx.fillStyle = `rgba(${col},${nodeAlpha.toFixed(3)})`;
    bgCtx.beginPath();
    bgCtx.arc(x, y, n.r, 0, Math.PI * 2);
    bgCtx.fill();
  }
}

function stopBgLoop() {
  if (bgRafId) {
    cancelAnimationFrame(bgRafId);
    bgRafId = 0;
  }
}

function tickBg(nowMs) {
  bgRafId = 0;
  if (!shouldAnimateBg()) return;
  if (nowMs - bgLastFrameMs >= BG_FRAME_INTERVAL_MS) {
    bgLastFrameMs = nowMs;
    bgStaticTimeSec = nowMs * 0.001;
    drawLivingFrame(bgStaticTimeSec);
  }
  bgRafId = requestAnimationFrame(tickBg);
}

function syncBackgroundMotion() {
  if (document.body) {
    document.body.classList.toggle('motion-still', !state.motionEnabled);
  }
  if (!bgCtx) return;
  resizeBgCanvas();
  if (shouldAnimateBg()) {
    if (!bgRafId) {
      bgLastFrameMs = 0;
      bgRafId = requestAnimationFrame(tickBg);
    }
  } else {
    stopBgLoop();
    drawLivingFrame(bgStaticTimeSec);
  }
}

function initLivingBackground() {
  if (bgCanvasEl || !document.body) return;
  if (window.matchMedia) {
    bgReducedMotionMql = window.matchMedia('(prefers-reduced-motion: reduce)');
    if (bgReducedMotionMql.matches && !state.manualMotion) {
      state.motionEnabled = false;
    }
    const onReduceChange = (e) => {
      if (!state.manualMotion) {
        state.motionEnabled = !e.matches;
        syncBackgroundMotion();
        render();
      }
    };
    if (typeof bgReducedMotionMql.addEventListener === 'function') {
      bgReducedMotionMql.addEventListener('change', onReduceChange);
    }
  }

  const aurora = document.createElement('div');
  aurora.className = 'bg-aurora';
  aurora.setAttribute('aria-hidden', 'true');

  bgCanvasEl = document.createElement('canvas');
  bgCanvasEl.id = 'bg-canvas';
  bgCanvasEl.setAttribute('aria-hidden', 'true');

  document.body.insertBefore(bgCanvasEl, document.body.firstChild);
  document.body.insertBefore(aurora, bgCanvasEl);

  bgCtx = bgCanvasEl.getContext('2d', { alpha: true });

  window.addEventListener('resize', () => {
    resizeBgCanvas();
    if (!bgRafId) drawLivingFrame(bgStaticTimeSec);
  });

  document.addEventListener('visibilitychange', () => {
    syncBackgroundMotion();
  });

  syncBackgroundMotion();
}

const app = new App({ name: 'Token & Cost Dashboard', version: '2.0.0' }, {});

let tooltipEl = null;

function ensureTooltip() {
  if (!tooltipEl) {
    tooltipEl = document.createElement('div');
    tooltipEl.id = 'chart-tooltip';
    tooltipEl.className = 'chart-tooltip';
    tooltipEl.hidden = true;
    document.body.appendChild(tooltipEl);
  }
  return tooltipEl;
}

function showTooltip(clientX, clientY, title, lines) {
  const el = ensureTooltip();
  el.textContent = '';

  const t = document.createElement('div');
  t.className = 'tt-title';
  t.textContent = title || '';
  el.appendChild(t);

  for (const line of lines || []) {
    const d = document.createElement('div');
    d.className = 'tt-line';
    d.textContent = line;
    el.appendChild(d);
  }

  el.hidden = false;
  positionTooltip(clientX, clientY);
}

function positionTooltip(clientX, clientY) {
  if (!tooltipEl || tooltipEl.hidden) return;
  const pad = 12;
  const rect = tooltipEl.getBoundingClientRect();
  let left = clientX + pad;
  let top = clientY + pad;
  if (left + rect.width + 8 > window.innerWidth) {
    left = Math.max(8, clientX - rect.width - pad);
  }
  if (top + rect.height + 8 > window.innerHeight) {
    top = Math.max(8, clientY - rect.height - pad);
  }
  tooltipEl.style.left = `${left}px`;
  tooltipEl.style.top = `${top}px`;
}

function hideTooltip() {
  if (tooltipEl) tooltipEl.hidden = true;
}

function esc(value) {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;');
}

function fmtTokens(value) {
  const n = Math.max(0, Math.round(Number(value || 0)));
  if (n >= 1_000_000_000) return `${(n / 1_000_000_000).toFixed(2)}B`;
  if (n >= 1_000_000) return `${(n / 1_000_000).toFixed(2)}M`;
  if (n >= 1_000) return `${(n / 1_000).toFixed(n >= 100_000 ? 0 : 1)}k`;
  return n.toLocaleString('en-US');
}

function fmtAxisTokens(value) {
  const n = Math.max(0, Number(value || 0));
  if (n >= 1_000_000_000) {
    const b = n / 1_000_000_000;
    return `${b >= 10 ? b.toFixed(0) : b.toFixed(1)}B`;
  }
  if (n >= 1_000_000) {
    const m = n / 1_000_000;
    return `${m >= 10 ? m.toFixed(0) : m.toFixed(1)}M`;
  }
  if (n >= 1_000) {
    const k = n / 1_000;
    return `${k >= 100 ? k.toFixed(0) : k.toFixed(0)}k`;
  }
  return String(Math.round(n));
}

function fmtUsd(value) {
  const n = Math.max(0, Number(value || 0));
  return `$${n.toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 })}`;
}

function fmtAxisUsd(value) {
  const n = Math.max(0, Number(value || 0));
  if (n === 0) return '$0';
  if (n < 1) return `$${n.toFixed(2)}`;
  if (n < 10) return `$${n.toFixed(1)}`;
  return `$${Math.round(n)}`;
}

function fmtTime(iso, showDate) {
  if (!iso) return '—';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '—';
  if (showDate) {
    return d.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
  }
  return d.toLocaleTimeString('en-US', { hour: 'numeric', minute: '2-digit' });
}

function fmtHourLabel(hour) {
  const h = ((Number(hour) % 24) + 24) % 24;
  if (h === 0) return '12a';
  if (h < 12) return `${h}a`;
  if (h === 12) return '12p';
  return `${h - 12}p`;
}

function fmtHourTooltip(hour) {
  const h = ((Number(hour) % 24) + 24) % 24;
  const next = (h + 1) % 24;
  return `${fmtHourLabel(h)} – ${fmtHourLabel(next)}`;
}

function displayModelName(model) {
  const raw = String(model || '').replace(/^models\//, '').trim();
  const key = raw.toLowerCase();
  if (!raw || key === 'unknown') return 'Unknown';

  let tier = '';
  if (key.includes('xhigh')) tier = 'XHigh';
  else if (key.includes('high')) tier = 'High';
  else if (key.includes('medium')) tier = 'Medium';
  else if (key.includes('low')) tier = 'Low';

  const withTier = (base) => (tier ? `${base} (${tier})` : base);

  if (key.includes('neon')) return withTier('Gemini Neon');
  if (key.includes('hydrogen')) return withTier('Gemini Hydrogen');
  if (key.includes('helium')) return withTier('Gemini Helium');
  if (key.includes('carbon')) return withTier('Gemini Carbon');
  if (key.includes('flash-lite') || key.includes('flash-lit')) return withTier('Flash Lite');
  if (key.includes('flash')) return withTier('Gemini Flash');
  if (key.includes('opus')) return withTier('Claude Opus');
  if (key.includes('sonnet')) return withTier('Claude Sonnet');
  if (key.includes('haiku')) return withTier('Claude Haiku');
  if (key.includes('claude')) return withTier('Claude');

  return raw
    .split(/[-_]+/)
    .filter(Boolean)
    .map((part) => (part.length <= 2 ? part.toUpperCase() : part[0].toUpperCase() + part.slice(1)))
    .join(' ');
}

function modelFamily(model) {
  const key = String(model || '').replace(/^models\//, '').toLowerCase();
  if (key.includes('neon')) return 'Gemini Neon';
  if (key.includes('hydrogen')) return 'Gemini Hydrogen';
  if (key.includes('helium')) return 'Gemini Helium';
  if (key.includes('carbon')) return 'Gemini Carbon';
  if (key.includes('flash-lite') || key.includes('flash-lit') || key.includes('flash')) return 'Flash Lite';
  if (key.includes('claude') || key.includes('opus') || key.includes('sonnet') || key.includes('haiku')) return 'Claude';
  return 'Other';
}

function familyColor(family) {
  const idx = MODEL_FAMILY_ORDER.indexOf(family);
  return SERIES_COLORS[(idx >= 0 ? idx : SERIES_COLORS.length - 1) % SERIES_COLORS.length];
}

function getOwnTokens(row) {
  const subTok = (row.subagents || []).reduce((acc, s) => acc + Math.max(0, Number(s.totalTokens || 0)), 0);
  return Math.max(0, Number(row.totalTokens || 0) - subTok);
}

function buildAnalytics(data) {
  const rows = data?.conversations || [];
  const scope = data?.scope || 'today';
  const summary = data?.summary || {
    totalTokens: 0,
    inputTokens: 0,
    outputTokens: 0,
    totalUsd: 0,
    subagentUsd: 0,
    monthlySubUsd: 200,
    valueMultiple: 0,
    monthTotalUsd: 0,
    monthValueMultiple: 0,
    rootChats: 0,
    subagentThreads: 0,
  };

  // 1. Timeline buckets
  const timeline = [];
  if (rows.length > 0) {
    if (scope === 'today') {
      const hourMap = new Map();
      let minH = 23;
      let maxH = 0;
      for (const r of rows) {
        const d = new Date(r.updatedAt || r.firstSeenAt);
        if (Number.isNaN(d.getTime())) continue;
        const h = d.getHours();
        minH = Math.min(minH, h);
        maxH = Math.max(maxH, h);
        const cur = hourMap.get(h) || { usd: 0, tokens: 0, chatCount: 0 };
        cur.usd += Number(r.totalUsd || 0);
        cur.tokens += Number(r.totalTokens || 0);
        cur.chatCount += 1;
        hourMap.set(h, cur);
      }
      if (hourMap.size > 0) {
        let startH = Math.max(0, minH - 1);
        let endH = Math.min(23, maxH + 1);
        while (endH - startH + 1 < 6 && (startH > 0 || endH < 23)) {
          if (startH > 0) startH -= 1;
          if (endH - startH + 1 < 6 && endH < 23) endH += 1;
        }
        for (let h = startH; h <= endH; h += 1) {
          const b = hourMap.get(h) || { usd: 0, tokens: 0, chatCount: 0 };
          timeline.push({
            label: fmtHourLabel(h),
            tooltipTitle: `${data.localToday || 'Today'} · ${fmtHourTooltip(h)}`,
            usd: b.usd,
            tokens: b.tokens,
            chatCount: b.chatCount,
          });
        }
      }
    } else {
      const dayMap = new Map();
      for (const r of rows) {
        const key = r.dateLocal || '';
        if (!key) continue;
        const cur = dayMap.get(key) || { usd: 0, tokens: 0, chatCount: 0 };
        cur.usd += Number(r.totalUsd || 0);
        cur.tokens += Number(r.totalTokens || 0);
        cur.chatCount += 1;
        dayMap.set(key, cur);
      }
      const sortedKeys = [...dayMap.keys()].sort();
      if (sortedKeys.length > 0) {
        const startDate = new Date(`${sortedKeys[0]}T12:00:00`);
        const endDate = new Date(`${sortedKeys[sortedKeys.length - 1]}T12:00:00`);
        const spanDays = Math.round((endDate - startDate) / 86_400_000) + 1;
        const keysToUse = [];
        if (spanDays >= 2 && spanDays <= 18) {
          for (let i = 0; i < spanDays; i += 1) {
            const dt = new Date(startDate.getTime() + i * 86_400_000);
            const y = dt.getFullYear();
            const m = String(dt.getMonth() + 1).padStart(2, '0');
            const day = String(dt.getDate()).padStart(2, '0');
            keysToUse.push(`${y}-${m}-${day}`);
          }
        } else {
          keysToUse.push(...sortedKeys);
        }
        for (const key of keysToUse) {
          const dt = new Date(`${key}T12:00:00`);
          const label = Number.isNaN(dt.getTime())
            ? key
            : dt.toLocaleDateString('en-US', { month: 'short', day: 'numeric' });
          const b = dayMap.get(key) || { usd: 0, tokens: 0, chatCount: 0 };
          timeline.push({
            label,
            tooltipTitle: label,
            usd: b.usd,
            tokens: b.tokens,
            chatCount: b.chatCount,
          });
        }
      }
    }
  }

  // 2. Model Family slices (parent own spend under parent model + subagent spend under each subagent model)
  const famMap = new Map();
  const addSlice = (family, usd, tokens, chatId) => {
    const cur = famMap.get(family) || {
      name: family,
      usd: 0,
      tokens: 0,
      chats: new Set(),
      color: familyColor(family),
    };
    cur.usd += Math.max(0, Number(usd || 0));
    cur.tokens += Math.max(0, Number(tokens || 0));
    if (chatId) cur.chats.add(chatId);
    famMap.set(family, cur);
  };

  for (const r of rows) {
    const ownTok = getOwnTokens(r);
    addSlice(modelFamily(r.model), r.ownUsd, ownTok, r.id);
    for (const sub of r.subagents || []) {
      addSlice(modelFamily(sub.model), sub.totalUsd, sub.totalTokens, r.id);
    }
  }

  const totalSliceUsd = [...famMap.values()].reduce((acc, x) => acc + x.usd, 0);
  const totalSliceTok = [...famMap.values()].reduce((acc, x) => acc + x.tokens, 0);
  const models = [...famMap.values()]
    .map((m) => ({
      name: m.name,
      usd: m.usd,
      tokens: m.tokens,
      chatCount: m.chats.size,
      color: m.color,
      sharePct: totalSliceUsd > 0 ? (m.usd / totalSliceUsd) * 100 : 0,
      tokenSharePct: totalSliceTok > 0 ? (m.tokens / totalSliceTok) * 100 : 0,
    }))
    .sort((a, b) => b.usd - a.usd || b.tokens - a.tokens);

  // Available family chips (include parent families so filtering Chats never yields empty surprise)
  const parentFamilies = new Set(rows.map((r) => modelFamily(r.model)));
  const chipFamilies = models
    .map((m) => m.name)
    .filter((f) => parentFamilies.has(f) || rows.some((r) => (r.subagents || []).some((s) => modelFamily(s.model) === f)));

  // 3. Top Chats
  const topChats = [...rows]
    .sort((a, b) => b.totalUsd - a.totalUsd || b.totalTokens - a.totalTokens)
    .slice(0, 10)
    .map((r) => ({
      id: r.id,
      title: r.title,
      modelLabel: displayModelName(r.model),
      ownUsd: Math.max(0, Number(r.ownUsd || 0)),
      subagentUsd: Math.max(0, Number(r.subagentUsd || 0)),
      totalUsd: Math.max(0, Number(r.totalUsd || 0)),
      totalTokens: Math.max(0, Number(r.totalTokens || 0)),
      subagentCount: r.subagentCount || 0,
    }));

  // 4. Splits & Stats
  const inTok = Math.max(0, Number(summary.inputTokens || 0));
  const outTok = Math.max(0, Number(summary.outputTokens || 0));
  const ioSum = inTok + outTok;

  const subUsd = Math.max(0, Number(summary.subagentUsd || 0));
  const ownUsd = Math.max(0, Number(summary.totalUsd || 0) - subUsd);
  const agentSum = ownUsd + subUsd;

  const monthlySubUsd = Math.max(0.01, Number(summary.monthlySubUsd || 200));
  const monthUsd = Math.max(0, Number(summary.monthTotalUsd ?? summary.totalUsd ?? 0));
  const remainingUsd = Math.max(0, monthlySubUsd - monthUsd);
  const surplusUsd = Math.max(0, monthUsd - monthlySubUsd);

  const costsSorted = rows.map((r) => Number(r.totalUsd || 0)).sort((a, b) => a - b);
  let medianChatUsd = 0;
  if (costsSorted.length > 0) {
    const mid = Math.floor(costsSorted.length / 2);
    medianChatUsd =
      costsSorted.length % 2 === 0
        ? (costsSorted[mid - 1] + costsSorted[mid]) / 2
        : costsSorted[mid];
  }
  const avgChatUsd = rows.length > 0 ? Number(summary.totalUsd || 0) / rows.length : 0;

  return {
    timeline,
    models,
    chipFamilies,
    totalSliceUsd,
    totalSliceTok,
    topChats,
    ioSplit: {
      inputTokens: inTok,
      outputTokens: outTok,
      inputPct: ioSum > 0 ? (inTok / ioSum) * 100 : 0,
      outputPct: ioSum > 0 ? (outTok / ioSum) * 100 : 0,
    },
    agentSplit: {
      ownUsd,
      subagentUsd: subUsd,
      ownPct: agentSum > 0 ? (ownUsd / agentSum) * 100 : 0,
      subagentPct: agentSum > 0 ? (subUsd / agentSum) * 100 : 0,
    },
    pace: {
      monthlySubUsd,
      monthUsd,
      monthMultiple: Number(summary.monthValueMultiple ?? monthUsd / monthlySubUsd),
      breakEvenPct: Math.min(100, (monthUsd / monthlySubUsd) * 100),
      remainingUsd,
      surplusUsd,
    },
    medianChatUsd,
    avgChatUsd,
  };
}

function getPreferredInitialTheme() {
  const docTheme = document.documentElement.getAttribute('data-theme');
  if (docTheme === 'dark' || docTheme === 'light') return docTheme;
  if (window.matchMedia && window.matchMedia('(prefers-color-scheme: light)').matches) {
    return 'light';
  }
  return 'dark';
}

function setTheme(nextTheme, isManual = false) {
  const normalized = nextTheme === 'light' ? 'light' : 'dark';
  state.theme = normalized;
  if (isManual) state.manualTheme = true;
  applyDocumentTheme(normalized);
}

function applyHostContext(ctx) {
  if (!ctx) return;
  if (!state.manualTheme && ctx.theme) {
    setTheme(ctx.theme, false);
  }
}

function getVisibleRows() {
  const rows = [...(state.payload?.conversations || [])];
  const fam = state.familyFilter;
  const q = state.search.trim().toLowerCase();

  const filtered = rows.filter((r) => {
    if (fam !== 'All') {
      const parentMatch = modelFamily(r.model) === fam;
      const subMatch = (r.subagents || []).some((s) => modelFamily(s.model) === fam);
      if (!parentMatch && !subMatch) return false;
    }
    if (q) {
      const hay = `${r.title} ${r.model} ${displayModelName(r.model)} ${modelFamily(r.model)} ${r.id}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  if (state.sortBy === 'tokens') {
    filtered.sort((a, b) => b.totalTokens - a.totalTokens || b.totalUsd - a.totalUsd);
  } else if (state.sortBy === 'recent') {
    filtered.sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
  } else {
    filtered.sort((a, b) => b.totalUsd - a.totalUsd || b.totalTokens - a.totalTokens);
  }
  return filtered;
}

async function fetchData({ month, scope } = {}) {
  state.refreshing = true;
  state.error = '';
  hideTooltip();
  render();
  try {
    const res = await app.callServerTool({
      name: 'get_cost_data',
      arguments: {
        month: month ?? state.payload?.month,
        scope: scope ?? state.payload?.scope ?? 'today',
      },
    });
    if (res?.structuredContent) {
      state.payload = res.structuredContent;
      state.receivedInitial = true;
    } else if (res?.isError) {
      state.error = 'Failed to load dashboard data.';
    }
  } catch (err) {
    state.error = err?.message || 'Unable to refresh dashboard data.';
  } finally {
    state.loading = false;
    state.refreshing = false;
    render();
  }
}

async function saveBudget({ monthlySubUsd, billingResetDay } = {}) {
  const num = Number(monthlySubUsd);
  if (!Number.isFinite(num) || num <= 0 || num > 100000) {
    state.error = 'Enter a budget between $1 and $100,000.';
    render();
    return;
  }
  const args = {
    monthlySubUsd: num,
    month: state.payload?.month,
    scope: state.payload?.scope,
  };
  if (billingResetDay !== undefined) {
    const rd = Number(billingResetDay);
    if (!Number.isInteger(rd) || rd < 1 || rd > 28) {
      state.error = 'Enter a billing reset day between 1 and 28.';
      render();
      return;
    }
    args.billingResetDay = rd;
  }
  state.savingBudget = true;
  state.error = '';
  render();
  try {
    const res = await app.callServerTool({
      name: 'update_sub_budget',
      arguments: args,
    });
    if (res?.structuredContent) {
      state.payload = res.structuredContent;
      if (billingResetDay !== undefined) {
        state.billingResetDraft = String(Math.round(res.structuredContent.billingResetDay || billingResetDay));
      } else {
        state.editingBudget = false;
        state.budgetDraft = '';
      }
    } else if (res?.isError) {
      state.error = 'Failed to update subscription settings.';
    }
  } catch (err) {
    state.error = err?.message || 'Unable to update subscription settings.';
  } finally {
    state.savingBudget = false;
    render();
  }
}

function jumpToChat(chatId) {
  if (!chatId) return;
  hideTooltip();
  state.activeTab = 'chats';
  state.search = '';
  state.familyFilter = 'All';
  state.expanded.add(chatId);
  state.focusedChatId = chatId;
  render();

  requestAnimationFrame(() => {
    const target = rootEl.querySelector(`[data-chat-row-id="${CSS.escape(chatId)}"]`);
    if (target && typeof target.scrollIntoView === 'function') {
      target.scrollIntoView({ behavior: 'smooth', block: 'center' });
    }
  });
}

function niceAxisMax(maxVal) {
  if (maxVal <= 0) return 1;
  const pow = Math.pow(10, Math.floor(Math.log10(maxVal)));
  const scaled = maxVal / pow;
  let nice = 10;
  if (scaled <= 1) nice = 1;
  else if (scaled <= 2) nice = 2;
  else if (scaled <= 2.5) nice = 2.5;
  else if (scaled <= 5) nice = 5;
  return nice * pow;
}

function roundedTopRectPath(x, y, w, h, r) {
  if (h <= 0 || w <= 0) return '';
  const rad = Math.min(r, w / 2, h);
  return (
    `M${x.toFixed(1)},${(y + h).toFixed(1)} ` +
    `L${x.toFixed(1)},${(y + rad).toFixed(1)} ` +
    `Q${x.toFixed(1)},${y.toFixed(1)} ${(x + rad).toFixed(1)},${y.toFixed(1)} ` +
    `L${(x + w - rad).toFixed(1)},${y.toFixed(1)} ` +
    `Q${(x + w).toFixed(1)},${y.toFixed(1)} ${(x + w).toFixed(1)},${(y + rad).toFixed(1)} ` +
    `L${(x + w).toFixed(1)},${(y + h).toFixed(1)} Z`
  );
}

function renderActivityChartCard(analytics, scope, taller) {
  const buckets = analytics.timeline;
  const metric = state.activityMetric;
  const values = buckets.map((b) => (metric === 'usd' ? b.usd : b.tokens));
  const rawMax = values.length > 0 ? Math.max(...values) : 0;
  const hasActivity = rawMax > 0;

  const title = scope === 'today' ? 'Hourly Activity' : 'Daily Activity';
  const subtitle =
    scope === 'today'
      ? 'Spend and token pace by local hour'
      : 'Spend and token pace across active days';

  let bodyHtml = '';
  if (!hasActivity || buckets.length === 0) {
    bodyHtml = `
      <div class="empty-state compact">
        <p class="empty-title">No activity to chart yet</p>
        <p class="empty-desc">${scope === 'today' ? 'Switch to Month view to inspect earlier activity.' : 'Recorded chats will populate this timeline automatically.'}</p>
      </div>
    `;
  } else {
    const W = 540;
    const H = taller ? 220 : 176;
    const padL = 46;
    const padR = 14;
    const padT = 14;
    const padB = 26;
    const plotW = W - padL - padR;
    const plotH = H - padT - padB;
    const yMax = niceAxisMax(rawMax);
    const ticks = [0, 0.333, 0.667, 1].map((t) => t * yMax);

    const colW = plotW / buckets.length;
    const barW = Math.min(34, Math.max(8, colW * 0.62));
    const maxIdx = values.indexOf(rawMax);
    const labelStep = Math.max(1, Math.ceil(buckets.length / 8));

    const gridSvg = ticks
      .map((val) => {
        const y = padT + plotH - (val / yMax) * plotH;
        const lbl = metric === 'usd' ? fmtAxisUsd(val) : fmtAxisTokens(val);
        return `
          <line class="grid-line" x1="${padL}" y1="${y.toFixed(1)}" x2="${W - padR}" y2="${y.toFixed(1)}" />
          <text class="axis-label" x="${padL - 8}" y="${(y + 3.5).toFixed(1)}" text-anchor="end">${esc(lbl)}</text>
        `;
      })
      .join('');

    const trendPoints = [];
    const barsSvg = buckets
      .map((b, i) => {
        const v = values[i];
        const colX = padL + i * colW;
        const cx = colX + colW / 2;
        const h = v > 0 ? Math.max(3, (v / yMax) * plotH) : 0;
        const y = padT + plotH - h;
        if (v > 0) trendPoints.push({ x: cx, y });

        const showTick = i === 0 || i === buckets.length - 1 || i % labelStep === 0;
        const avoidOverlap =
          i !== buckets.length - 1 &&
          i !== 0 &&
          (buckets.length - 1 - i) < labelStep &&
          buckets.length > 6;

        const ttLines = [
          metric === 'usd' ? `Est. Value: ${fmtUsd(b.usd)}` : `Tokens: ${fmtTokens(b.tokens)}`,
          metric === 'usd' ? `Tokens: ${fmtTokens(b.tokens)}` : `Est. Value: ${fmtUsd(b.usd)}`,
          `${b.chatCount} ${b.chatCount === 1 ? 'chat' : 'chats'}`,
        ];

        return `
          <g
            class="bar-col"
            data-tt-title="${esc(b.tooltipTitle)}"
            data-tt-lines="${esc(JSON.stringify(ttLines))}"
          >
            <rect class="bar-hover-band" x="${colX.toFixed(1)}" y="${padT}" width="${colW.toFixed(1)}" height="${plotH}" rx="4" />
            ${
              h > 0
                ? `<path class="bar-shape ${i === maxIdx ? 'peak' : ''}" d="${roundedTopRectPath(cx - barW / 2, y, barW, h, 4)}" />`
                : ''
            }
            ${
              showTick && !avoidOverlap
                ? `<text class="axis-label" x="${cx.toFixed(1)}" y="${H - 7}" text-anchor="middle">${esc(b.label)}</text>`
                : ''
            }
            <rect class="bar-hit" x="${colX.toFixed(1)}" y="${padT}" width="${colW.toFixed(1)}" height="${plotH + padB}" aria-label="${esc(`${b.tooltipTitle}: ${fmtUsd(b.usd)}, ${fmtTokens(b.tokens)} tokens`)}" />
          </g>
        `;
      })
      .join('');

    const trendSvg =
      trendPoints.length >= 2
        ? `
          <polyline class="trend-line" points="${trendPoints.map((p) => `${p.x.toFixed(1)},${p.y.toFixed(1)}`).join(' ')}" />
          ${trendPoints.map((p) => `<circle class="trend-dot" cx="${p.x.toFixed(1)}" cy="${p.y.toFixed(1)}" r="2.6" />`).join('')}
        `
        : '';

    const peakBucket = buckets[maxIdx];
    const activeCount = buckets.filter((b) => b.chatCount > 0).length;

    bodyHtml = `
      <div class="chart-wrap">
        <svg class="svg-chart" viewBox="0 0 ${W} ${H}" role="img" aria-label="${esc(title)}">
          ${gridSvg}
          ${barsSvg}
          ${trendSvg}
        </svg>
      </div>
      <div class="chart-summary-strip">
        <span>Peak: <strong>${esc(peakBucket.label)}</strong> (${esc(metric === 'usd' ? fmtUsd(peakBucket.usd) : fmtTokens(peakBucket.tokens))})</span>
        <span>Active ${scope === 'today' ? 'hours' : 'days'}: <strong>${activeCount}</strong></span>
      </div>
    `;
  }

  return `
    <article class="panel-card">
      <div class="panel-head">
        <div class="panel-titles">
          <h2 class="panel-title">${esc(title)}</h2>
          <p class="panel-subtitle">${esc(subtitle)}</p>
        </div>
        <div class="segmented" role="group" aria-label="Activity metric">
          <button type="button" class="seg-btn compact ${metric === 'usd' ? 'active' : ''}" data-activity-metric="usd">USD</button>
          <button type="button" class="seg-btn compact ${metric === 'tokens' ? 'active' : ''}" data-activity-metric="tokens">Tokens</button>
        </div>
      </div>
      ${bodyHtml}
    </article>
  `;
}

function polarToCartesian(cx, cy, r, angleDeg) {
  const rad = ((angleDeg - 90) * Math.PI) / 180;
  return {
    x: cx + r * Math.cos(rad),
    y: cy + r * Math.sin(rad),
  };
}

function donutArcPath(cx, cy, r, startAngle, endAngle) {
  const start = polarToCartesian(cx, cy, r, endAngle);
  const end = polarToCartesian(cx, cy, r, startAngle);
  const largeArc = endAngle - startAngle <= 180 ? 0 : 1;
  return `M${start.x.toFixed(2)},${start.y.toFixed(2)} A${r},${r} 0 ${largeArc} 0 ${end.x.toFixed(2)},${end.y.toFixed(2)}`;
}

function renderModelDonutCard(analytics, spacious) {
  const metric = state.donutMetric;
  const slices = analytics.models
    .filter((m) => (metric === 'usd' ? m.usd > 0 : m.tokens > 0))
    .sort((a, b) => (metric === 'usd' ? b.usd - a.usd : b.tokens - a.tokens));

  const totalVal = metric === 'usd' ? analytics.totalSliceUsd : analytics.totalSliceTok;

  let bodyHtml = '';
  if (slices.length === 0 || totalVal <= 0) {
    bodyHtml = `
      <div class="empty-state compact">
        <p class="empty-title">No model mix yet</p>
        <p class="empty-desc">Parent and subagent model usage will appear here.</p>
      </div>
    `;
  } else {
    const size = 160;
    const cx = size / 2;
    const cy = size / 2;
    const r = 60;
    const strokeW = 20;
    const gapDeg = slices.length >= 2 ? 2.4 : 0;

    let angle = 0;
    const arcsSvg = slices
      .map((s, idx) => {
        const share = (metric === 'usd' ? s.usd : s.tokens) / totalVal;
        const sweep = share * 360;
        const pct = share * 100;
        const startA = angle + gapDeg / 2;
        const endA = angle + sweep - gapDeg / 2;
        angle += sweep;

        const ttLines = [
          `Share: ${pct.toFixed(1)}%`,
          `Est. Value: ${fmtUsd(s.usd)}`,
          `Tokens: ${fmtTokens(s.tokens)}`,
          `${s.chatCount} ${s.chatCount === 1 ? 'thread' : 'threads'}`,
        ];

        if (slices.length === 1 || endA - startA >= 359) {
          return `
            <circle
              class="donut-slice"
              data-slice-idx="${idx}"
              data-family-jump="${esc(s.name)}"
              data-tt-title="${esc(s.name)}"
              data-tt-lines="${esc(JSON.stringify(ttLines))}"
              cx="${cx}"
              cy="${cy}"
              r="${r}"
              fill="none"
              stroke="${esc(s.color)}"
              stroke-width="${strokeW}"
            />
          `;
        }
        if (endA <= startA) return '';
        return `
          <path
            class="donut-slice"
            data-slice-idx="${idx}"
            data-family-jump="${esc(s.name)}"
            data-tt-title="${esc(s.name)}"
            data-tt-lines="${esc(JSON.stringify(ttLines))}"
            d="${donutArcPath(cx, cy, r, startA, endA)}"
            fill="none"
            stroke="${esc(s.color)}"
            stroke-width="${strokeW}"
            stroke-linecap="butt"
          />
        `;
      })
      .join('');

    const legendHtml = slices
      .map((s, idx) => {
        const share = ((metric === 'usd' ? s.usd : s.tokens) / totalVal) * 100;
        const valText = metric === 'usd' ? fmtUsd(s.usd) : fmtTokens(s.tokens);
        const ttLines = [
          `Share: ${share.toFixed(1)}%`,
          `Est. Value: ${fmtUsd(s.usd)}`,
          `Tokens: ${fmtTokens(s.tokens)}`,
          `Click to filter chats`,
        ];
        return `
          <button
            type="button"
            class="legend-item"
            data-slice-idx="${idx}"
            data-family-jump="${esc(s.name)}"
            data-tt-title="${esc(s.name)}"
            data-tt-lines="${esc(JSON.stringify(ttLines))}"
          >
            <span class="swatch" style="background: ${esc(s.color)}"></span>
            <span class="legend-name">${esc(s.name)}</span>
            <span class="legend-pct">${esc(share.toFixed(0))}%</span>
            <span class="legend-val">${esc(valText)}</span>
          </button>
        `;
      })
      .join('');

    bodyHtml = `
      <div class="donut-layout ${spacious ? 'spacious' : ''}">
        <div class="donut-stage">
          <svg class="donut-svg" viewBox="0 0 ${size} ${size}" role="img" aria-label="Model family breakdown">
            <circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="var(--bg-track)" stroke-width="${strokeW}" />
            ${arcsSvg}
          </svg>
          <div class="donut-center">
            <span class="donut-total">${esc(metric === 'usd' ? fmtUsd(totalVal) : fmtTokens(totalVal))}</span>
            <span class="donut-caption">${slices.length} ${slices.length === 1 ? 'family' : 'families'}</span>
          </div>
        </div>
        <div class="donut-legend">${legendHtml}</div>
      </div>
    `;
  }

  return `
    <article class="panel-card" data-donut-card>
      <div class="panel-head">
        <div class="panel-titles">
          <h2 class="panel-title">Model Family Mix</h2>
          <p class="panel-subtitle">Includes parent and subagent spend</p>
        </div>
        <div class="segmented" role="group" aria-label="Donut metric">
          <button type="button" class="seg-btn compact ${metric === 'usd' ? 'active' : ''}" data-donut-metric="usd">Spend</button>
          <button type="button" class="seg-btn compact ${metric === 'tokens' ? 'active' : ''}" data-donut-metric="tokens">Tokens</button>
        </div>
      </div>
      ${bodyHtml}
    </article>
  `;
}

function renderSplitMeterSvg(leftPct, rightPct, leftColor, rightColor, label) {
  const W = 360;
  const H = 10;
  const clampedL = Math.max(0, Math.min(100, leftPct));
  const clampedR = Math.max(0, Math.min(100 - clampedL, rightPct));
  const wL = (clampedL / 100) * W;
  const wR = (clampedR / 100) * W;
  const gap = wL > 2 && wR > 2 ? 2 : 0;
  const adjL = Math.max(0, wL - gap / 2);
  const adjR = Math.max(0, wR - gap / 2);
  const xR = wL + gap / 2;

  return `
    <svg class="meter-svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" role="img" aria-label="${esc(label)}">
      <rect x="0" y="0" width="${W}" height="${H}" rx="5" fill="var(--bg-track)" />
      ${adjL > 0 ? `<rect x="0" y="0" width="${adjL.toFixed(1)}" height="${H}" rx="5" fill="${esc(leftColor)}" />` : ''}
      ${adjR > 0 ? `<rect x="${xR.toFixed(1)}" y="0" width="${adjR.toFixed(1)}" height="${H}" rx="5" fill="${esc(rightColor)}" />` : ''}
    </svg>
  `;
}

function renderBreakdownCard(analytics) {
  const { ioSplit, agentSplit, pace, medianChatUsd, avgChatUsd } = analytics;
  const beColor = pace.monthMultiple >= 1 ? 'var(--accent-emerald)' : 'var(--accent-amber)';
  const beStatus =
    pace.monthMultiple >= 1
      ? `${fmtUsd(pace.surplusUsd)} over break-even`
      : `${fmtUsd(pace.remainingUsd)} left to break even`;

  return `
    <article class="panel-card">
      <div class="panel-head">
        <div class="panel-titles">
          <h2 class="panel-title">Usage Breakdown</h2>
          <p class="panel-subtitle">Token direction, delegation &amp; subscription pace</p>
        </div>
      </div>

      <div class="meters-list">
        <div class="meter-block">
          <div class="meter-head">
            <span class="meter-title">Input vs Output Tokens</span>
            <span class="meter-meta">${esc(fmtTokens(ioSplit.inputTokens + ioSplit.outputTokens))} total</span>
          </div>
          ${renderSplitMeterSvg(ioSplit.inputPct, ioSplit.outputPct, 'var(--accent-sky)', 'var(--accent-emerald)', 'Input versus output tokens')}
          <div class="meter-legend">
            <span class="meter-key"><span class="swatch" style="background: var(--accent-sky)"></span>Input <strong>${esc(fmtTokens(ioSplit.inputTokens))}</strong> (${esc(ioSplit.inputPct.toFixed(0))}%)</span>
            <span class="meter-key"><span class="swatch" style="background: var(--accent-emerald)"></span>Output <strong>${esc(fmtTokens(ioSplit.outputTokens))}</strong> (${esc(ioSplit.outputPct.toFixed(0))}%)</span>
          </div>
        </div>

        <div class="meter-block">
          <div class="meter-head">
            <span class="meter-title">Parent vs Subagent Cost</span>
            <span class="meter-meta">${esc(fmtUsd(agentSplit.ownUsd + agentSplit.subagentUsd))} total</span>
          </div>
          ${renderSplitMeterSvg(agentSplit.ownPct, agentSplit.subagentPct, 'var(--accent-sky)', 'var(--accent-indigo)', 'Parent versus subagent cost')}
          <div class="meter-legend">
            <span class="meter-key"><span class="swatch" style="background: var(--accent-sky)"></span>Parent <strong>${esc(fmtUsd(agentSplit.ownUsd))}</strong> (${esc(agentSplit.ownPct.toFixed(0))}%)</span>
            <span class="meter-key"><span class="swatch" style="background: var(--accent-indigo)"></span>Subagents <strong>${esc(fmtUsd(agentSplit.subagentUsd))}</strong> (${esc(agentSplit.subagentPct.toFixed(0))}%)</span>
          </div>
        </div>

        <div class="meter-block">
          <div class="meter-head">
            <span class="meter-title">Subscription Break-Even (Month)</span>
            <span class="meter-meta">${esc(pace.monthMultiple.toFixed(2))}x of ${esc(fmtUsd(pace.monthlySubUsd))}</span>
          </div>
          ${renderSplitMeterSvg(pace.breakEvenPct, 0, beColor, 'transparent', 'Monthly subscription break-even progress')}
          <div class="meter-legend">
            <span class="meter-key"><span class="swatch" style="background: ${esc(beColor)}"></span><strong>${esc(fmtUsd(pace.monthUsd))}</strong> logged</span>
            <span>${esc(beStatus)}</span>
          </div>
        </div>
      </div>

      <div class="stat-pair">
        <div class="stat-mini">
          <span class="stat-mini-label">Median Chat</span>
          <span class="stat-mini-value">${esc(fmtUsd(medianChatUsd))}</span>
        </div>
        <div class="stat-mini">
          <span class="stat-mini-label">Average Chat</span>
          <span class="stat-mini-value">${esc(fmtUsd(avgChatUsd))}</span>
        </div>
      </div>
    </article>
  `;
}

function renderTopChatsCard(analytics, limit) {
  const items = analytics.topChats.slice(0, limit);
  const maxUsd = items.length > 0 ? Math.max(...items.map((c) => c.totalUsd)) : 0;

  let bodyHtml = '';
  if (items.length === 0 || maxUsd <= 0) {
    bodyHtml = `
      <div class="empty-state compact">
        <p class="empty-title">No conversations recorded yet</p>
        <p class="empty-desc">Top spend chats will rank here once recorded.</p>
      </div>
    `;
  } else {
    const W = 500;
    const H = 10;
    bodyHtml = `
      <div class="top-chats-list">
        ${items
          .map((c) => {
            const ownW = (c.ownUsd / maxUsd) * W;
            const subW = (c.subagentUsd / maxUsd) * W;
            const gap = ownW > 2 && subW > 2 ? 2 : 0;
            const adjOwn = Math.max(0, ownW - gap / 2);
            const adjSub = Math.max(0, subW - gap / 2);
            const xSub = ownW + gap / 2;

            const ttLines = [
              `Model: ${c.modelLabel}`,
              `Parent: ${fmtUsd(c.ownUsd)}`,
              `Subagents: ${fmtUsd(c.subagentUsd)} (${c.subagentCount})`,
              `Total: ${fmtUsd(c.totalUsd)} · ${fmtTokens(c.totalTokens)} tok`,
              'Click to inspect subagents',
            ];

            return `
              <button
                type="button"
                class="top-chat-btn"
                data-jump-chat="${esc(c.id)}"
                data-tt-title="${esc(c.title)}"
                data-tt-lines="${esc(JSON.stringify(ttLines))}"
              >
                <div class="top-chat-meta">
                  <div class="top-chat-left">
                    <span class="top-chat-title">${esc(c.title)}</span>
                    <span class="top-chat-model">${esc(c.modelLabel)}</span>
                  </div>
                  <div class="top-chat-right">
                    <span class="top-chat-tok">${esc(fmtTokens(c.totalTokens))} tok</span>
                    <span class="top-chat-usd">${esc(fmtUsd(c.totalUsd))}</span>
                  </div>
                </div>
                <svg class="hbar-svg" viewBox="0 0 ${W} ${H}" preserveAspectRatio="none" aria-hidden="true">
                  <rect x="0" y="0" width="${W}" height="${H}" rx="4" fill="var(--bg-track)" />
                  ${adjOwn > 0 ? `<rect x="0" y="0" width="${adjOwn.toFixed(1)}" height="${H}" rx="4" fill="var(--accent-sky)" />` : ''}
                  ${adjSub > 0 ? `<rect x="${xSub.toFixed(1)}" y="0" width="${adjSub.toFixed(1)}" height="${H}" rx="4" fill="var(--accent-indigo)" />` : ''}
                </svg>
              </button>
            `;
          })
          .join('')}
      </div>
      <div class="chart-legend-row">
        <div class="chart-legend-group">
          <span class="meter-key"><span class="swatch" style="background: var(--accent-sky)"></span>Parent</span>
          <span class="meter-key"><span class="swatch" style="background: var(--accent-indigo)"></span>Subagents</span>
        </div>
        <span>Click any bar to expand chat</span>
      </div>
    `;
  }

  return `
    <article class="panel-card">
      <div class="panel-head">
        <div class="panel-titles">
          <h2 class="panel-title">Top Chats</h2>
          <p class="panel-subtitle">Parent vs subagent spend — click to open in Chats</p>
        </div>
      </div>
      ${bodyHtml}
    </article>
  `;
}

function renderKpiGrid(s, scope) {
  const pctFill = Math.min(100, Math.round((s.valueMultiple || 0) * 100));
  const subPctText = s.totalUsd > 0 ? `${Math.round((s.subagentUsd / s.totalUsd) * 100)}%` : '0%';
  const budgetPresets = [20, 100, 200];

  return `
    <section class="kpi-grid">
      <div class="kpi-card">
        <span class="kpi-label">Total Tokens</span>
        <span class="kpi-value">${esc(fmtTokens(s.totalTokens))}</span>
        <span class="kpi-sub">In ${esc(fmtTokens(s.inputTokens))} &middot; Out ${esc(fmtTokens(s.outputTokens))}</span>
      </div>

      <div class="kpi-card">
        <span class="kpi-label">Est. Value</span>
        <span class="kpi-value accent-sky">${esc(fmtUsd(s.totalUsd))}</span>
        <span class="kpi-sub">Subagents ${esc(fmtUsd(s.subagentUsd))} (${esc(subPctText)})</span>
      </div>

      <div class="kpi-card">
        <div class="kpi-head">
          <span class="kpi-label">Sub Multiple</span>
          <button type="button" class="btn-ghost" data-action="toggle-budget">
            ${state.editingBudget ? 'Close' : 'Edit'}
          </button>
        </div>
        <span class="kpi-value ${s.valueMultiple >= 1 ? 'accent-good' : ''}">${esc(Number(s.valueMultiple || 0).toFixed(2))}x</span>
        <span class="kpi-sub">
          of ${esc(fmtUsd(s.monthlySubUsd))}/mo${scope === 'today' ? ` &middot; ${Number(state.payload?.billingResetDay || 1) > 1 ? 'Cycle' : 'Month'} ${esc(Number(s.monthValueMultiple || 0).toFixed(2))}x` : ''}
        </span>
        <div class="progress-track">
          <div class="progress-fill ${s.valueMultiple >= 1 ? 'good' : ''}" style="width: ${pctFill}%"></div>
        </div>
        ${
          state.editingBudget
            ? `
          <div class="budget-editor">
            <div class="preset-row">
              ${budgetPresets
                .map(
                  (p) =>
                    `<button type="button" class="preset-btn tabular ${Math.round(s.monthlySubUsd) === p ? 'active' : ''}" data-budget-preset="${p}" ${state.savingBudget ? 'disabled' : ''}>$${p}</button>`,
                )
                .join('')}
            </div>
            <form id="budget-form" class="budget-custom">
              <input
                id="budget-input"
                class="input tabular"
                type="number"
                min="1"
                max="100000"
                step="1"
                aria-label="Monthly subscription budget in USD"
                placeholder="${esc(String(Math.round(s.monthlySubUsd)))}"
                value="${esc(state.budgetDraft)}"
                ${state.savingBudget ? 'disabled' : ''}
              />
              <button type="submit" class="btn btn-accent" ${state.savingBudget ? 'disabled' : ''}>
                ${state.savingBudget ? '...' : 'Save'}
              </button>
            </form>
            <label class="budget-field-label" for="reset-day-input">Reset day (1–28)</label>
            <form id="reset-day-form" class="budget-custom">
              <input
                id="reset-day-input"
                class="input tabular"
                type="number"
                min="1"
                max="28"
                step="1"
                aria-label="Billing cycle reset day"
                placeholder="${esc(String(Math.round(state.payload?.billingResetDay || 1)))}"
                value="${esc(state.billingResetDraft)}"
                ${state.savingBudget ? 'disabled' : ''}
              />
              <button type="submit" class="btn" ${state.savingBudget ? 'disabled' : ''}>
                ${state.savingBudget ? '...' : 'Set'}
              </button>
            </form>
          </div>
        `
            : ''
        }
      </div>

      <div class="kpi-card">
        <span class="kpi-label">Threads</span>
        <span class="kpi-value">${esc(String(s.rootChats))}</span>
        <span class="kpi-sub">${esc(String(s.subagentThreads))} subagent threads</span>
      </div>
    </section>
  `;
}

function renderRows(rows, scope) {
  if (rows.length === 0) {
    const isTodayEmpty =
      scope === 'today' &&
      state.payload &&
      state.payload.monthCount > 0 &&
      !state.search.trim() &&
      state.familyFilter === 'All';
    if (isTodayEmpty) {
      return `
        <div class="empty-state">
          <p class="empty-title">No chats recorded for ${esc(state.payload.localToday)} yet</p>
          <p class="empty-desc">There are ${state.payload.monthCount} chats recorded in ${esc(state.payload.periodLabel || state.payload.month)}.</p>
          <button type="button" class="btn btn-accent" data-action="switch-month">View Full ${Number(state.payload?.billingResetDay || 1) > 1 ? 'Cycle' : 'Month'}</button>
        </div>
      `;
    }
    return `
      <div class="empty-state">
        <p class="empty-title">No matching conversations</p>
        <p class="empty-desc">${state.search.trim() || state.familyFilter !== 'All' ? 'Try clearing your search or model filter.' : 'New chats will appear here after their first Stop hook completes.'}</p>
        ${state.search.trim() || state.familyFilter !== 'All' ? `<button type="button" class="btn" data-action="clear-filters">Clear Filters</button>` : ''}
      </div>
    `;
  }

  return rows
    .map((r) => {
      const isOpen = state.expanded.has(r.id);
      const isFocused = state.focusedChatId === r.id;
      const timeLabel = fmtTime(r.updatedAt, scope === 'month' && r.dateLocal !== state.payload?.localToday);
      const ownTok = getOwnTokens(r);
      const modelLabel = displayModelName(r.model);
      const famColor = familyColor(modelFamily(r.model));

      const subRowsHtml =
        r.subagents && r.subagents.length > 0
          ? `
            <div class="sub-table-wrap">
              <table class="sub-table">
                <thead>
                  <tr>
                    <th>Subagent</th>
                    <th>Model</th>
                    <th class="num-col">In / Out</th>
                    <th class="num-col">Total</th>
                    <th class="num-col">Cost</th>
                    <th class="num-col">Active</th>
                  </tr>
                </thead>
                <tbody>
                  ${r.subagents
                    .map(
                      (s) => `
                    <tr>
                      <td title="${esc(s.id)}">${esc(s.id.slice(0, 8))}</td>
                      <td title="${esc(s.model)}">${esc(displayModelName(s.model))}</td>
                      <td class="num-col">${esc(fmtTokens(s.inputTokens))} / ${esc(fmtTokens(s.outputTokens))}</td>
                      <td class="num-col">${esc(fmtTokens(s.totalTokens))}</td>
                      <td class="num-col">${esc(fmtUsd(s.totalUsd))}</td>
                      <td class="num-col">${esc(fmtTime(s.updatedAt, false))}</td>
                    </tr>
                  `,
                    )
                    .join('')}
                </tbody>
              </table>
            </div>
          `
          : `<div class="kpi-sub">No subagents recorded for this chat.</div>`;

      return `
        <div class="chat-row ${isFocused ? 'is-focused' : ''}" data-chat-row-id="${esc(r.id)}">
          <button
            type="button"
            class="chat-trigger"
            data-toggle-id="${esc(r.id)}"
            aria-expanded="${isOpen ? 'true' : 'false'}"
          >
            <div class="chat-main">
              <div class="chat-title-line">
                <span class="chevron">&#9656;</span>
                <span class="chat-title" title="${esc(r.title)}">${esc(r.title)}</span>
              </div>
              <div class="chat-submeta">
                ${r.subagentCount > 0 ? `<span class="badge sub">${r.subagentCount} sub</span>` : ''}
                <span class="badge ${r.source === 'exact' ? 'exact' : ''}">${r.source === 'exact' ? 'exact' : 'est'}</span>
                <span class="tabular">In ${esc(fmtTokens(r.inputTokens))} / Out ${esc(fmtTokens(r.outputTokens))}</span>
              </div>
            </div>
            <div class="desktop-cell cell-model" title="${esc(r.model)}">
              <span class="chip-dot" style="background: ${esc(famColor)}"></span>
              <span class="cell-model-text">${esc(modelLabel)}</span>
            </div>
            <div class="desktop-cell cell-time">${esc(timeLabel)}</div>
            <div class="desktop-cell num-col cell-tok">${esc(fmtTokens(r.totalTokens))}</div>
            <div class="desktop-cell num-col cell-cost">${esc(fmtUsd(r.totalUsd))}</div>
            <div class="chat-metrics-mobile">
              <span>${esc(modelLabel)} &middot; ${esc(timeLabel)}</span>
              <span>${esc(fmtTokens(r.totalTokens))} tok &middot; <span class="cost-strong">${esc(fmtUsd(r.totalUsd))}</span></span>
            </div>
          </button>
          ${
            isOpen
              ? `
            <div class="sub-drawer">
              <div class="sub-summary">
                <span>Parent: <strong>${esc(fmtUsd(r.ownUsd))}</strong> (${esc(fmtTokens(ownTok))} tok)</span>
                <span>Subagents: <strong>${esc(fmtUsd(r.subagentUsd))}</strong></span>
                <span>ID: <strong>${esc(r.id.slice(0, 12))}</strong></span>
              </div>
              ${subRowsHtml}
            </div>
          `
              : ''
          }
        </div>
      `;
    })
    .join('');
}

function renderChatsTab(analytics, s, scope) {
  const rows = getVisibleRows();
  const chipsHtml =
    analytics.chipFamilies.length > 0
      ? `
        <div class="chip-row" role="group" aria-label="Filter by model family">
          <button type="button" class="chip ${state.familyFilter === 'All' ? 'active' : ''}" data-family-chip="All">All</button>
          ${analytics.chipFamilies
            .map(
              (fam) => `
                <button type="button" class="chip ${state.familyFilter === fam ? 'active' : ''}" data-family-chip="${esc(fam)}">
                  <span class="chip-dot" style="background: ${esc(familyColor(fam))}"></span>
                  ${esc(fam)}
                </button>
              `,
            )
            .join('')}
        </div>
      `
      : '';

  return `
    <section class="toolbar-stack">
      <div class="toolbar">
        <input
          id="search-input"
          class="input search-input"
          type="search"
          placeholder="Search chats or models..."
          value="${esc(state.search)}"
        />
        <select id="sort-select" class="select" aria-label="Sort chats">
          <option value="cost" ${state.sortBy === 'cost' ? 'selected' : ''}>Highest Cost</option>
          <option value="tokens" ${state.sortBy === 'tokens' ? 'selected' : ''}>Most Tokens</option>
          <option value="recent" ${state.sortBy === 'recent' ? 'selected' : ''}>Most Recent</option>
        </select>
        <span class="row-count">${rows.length} of ${s.rootChats} shown</span>
      </div>
      ${chipsHtml}
    </section>

    <section class="list-card">
      <div class="list-head">
        <div>Conversation</div>
        <div>Model</div>
        <div>Active</div>
        <div class="num-col">Tokens</div>
        <div class="num-col">Cost</div>
      </div>
      ${renderRows(rows, scope)}
    </section>
  `;
}

function renderMotionIcon() {
  if (state.motionEnabled) {
    return `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M2 12c2-4 4-4 6 0s4 4 6 0 4-4 6 0"/><circle cx="12" cy="5" r="1.5" fill="currentColor" stroke="none"/></svg>`;
  }
  return `<svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><line x1="3" y1="12" x2="21" y2="12"/></svg>`;
}

function renderThemeIcon() {
  if (state.theme === 'dark') {
    return `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>`;
  }
  return `<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z"/></svg>`;
}

function render() {
  if (!rootEl) return;
  const activeEl = document.activeElement;
  const activeId = activeEl?.id || '';
  const selStart = typeof activeEl?.selectionStart === 'number' ? activeEl.selectionStart : null;
  const selEnd = typeof activeEl?.selectionEnd === 'number' ? activeEl.selectionEnd : null;

  if (state.loading && !state.payload) {
    rootEl.innerHTML = `
      <div class="shell">
        <div class="topbar">
          <div class="brand">
            <span class="live-dot"></span>
            <div class="brand-copy">
              <h1 class="brand-title">Token &amp; Cost Dashboard</h1>
              <span class="brand-meta">Loading ledger...</span>
            </div>
          </div>
        </div>
        <div class="kpi-card">
          <span class="kpi-sub">Loading ledger data...</span>
        </div>
      </div>
    `;
    return;
  }

  const data = state.payload;
  const s = data?.summary || {
    totalTokens: 0,
    inputTokens: 0,
    outputTokens: 0,
    totalUsd: 0,
    subagentUsd: 0,
    monthlySubUsd: 200,
    valueMultiple: 0,
    monthTotalUsd: 0,
    monthValueMultiple: 0,
    rootChats: 0,
    subagentThreads: 0,
  };
  const scope = data?.scope || 'month';
  const isCycle = Number(data?.billingResetDay || 1) > 1;
  const periodLabel = data?.periodLabel || data?.month || '';
  const periodWord = isCycle ? 'Cycle' : 'Month';
  const analytics = buildAnalytics(data);
  const updatedLabel = data?.updatedAt ? `Updated ${fmtTime(data.updatedAt, false)}` : '';
  const periods =
    Array.isArray(data?.availablePeriods) && data.availablePeriods.length > 0
      ? data.availablePeriods
      : (data?.availableMonths || []).map((m) => ({ key: m, label: m }));
  const scopeLabel = scope === 'today' ? `Today · ${data?.localToday || ''}` : `${periodWord} · ${periodLabel}`;

  let mainContent = '';
  if (state.activeTab === 'overview') {
    mainContent = `
      ${renderKpiGrid(s, scope)}
      ${renderActivityChartCard(analytics, scope, false)}
      <section class="bento-two">
        ${renderModelDonutCard(analytics, false)}
        ${renderBreakdownCard(analytics)}
      </section>
      ${renderTopChatsCard(analytics, 7)}
    `;
  } else if (state.activeTab === 'charts') {
    mainContent = `
      ${renderActivityChartCard(analytics, scope, true)}
      <section class="bento-two">
        ${renderModelDonutCard(analytics, true)}
        ${renderBreakdownCard(analytics)}
      </section>
      ${renderTopChatsCard(analytics, 10)}
    `;
  } else {
    mainContent = renderChatsTab(analytics, s, scope);
  }

  rootEl.innerHTML = `
    <div class="shell">
      <header class="topbar">
        <div class="brand">
          <span class="live-dot"></span>
          <div class="brand-copy">
            <h1 class="brand-title">Token &amp; Cost Dashboard</h1>
            ${updatedLabel ? `<span class="brand-meta tabular">${esc(updatedLabel)}</span>` : ''}
          </div>
        </div>
        <div class="controls">
          <div class="segmented" role="group" aria-label="Time scope">
            <button type="button" class="seg-btn ${scope === 'today' ? 'active' : ''}" data-scope="today">Today</button>
            <button type="button" class="seg-btn ${scope === 'month' ? 'active' : ''}" data-scope="month">${esc(periodWord)}</button>
          </div>
          <select id="month-select" class="select tabular" aria-label="Billing period">
            ${periods.map((p) => `<option value="${esc(p.key)}" ${p.key === data?.month ? 'selected' : ''}>${esc(p.label)}</option>`).join('')}
          </select>
          <button type="button" class="btn" data-action="refresh" ${state.refreshing ? 'disabled' : ''}>
            ${state.refreshing ? 'Refreshing...' : 'Refresh'}
          </button>
          <button type="button" class="btn btn-motion ${state.motionEnabled ? 'is-live' : ''}" data-action="toggle-motion" aria-pressed="${state.motionEnabled}" title="${state.motionEnabled ? 'Pause background animation' : 'Resume background animation'}">
            ${renderMotionIcon()}
            <span>${state.motionEnabled ? 'Live' : 'Still'}</span>
          </button>
          <button type="button" class="btn btn-icon" data-action="toggle-theme" title="Switch to ${state.theme === 'dark' ? 'light' : 'dark'} mode" aria-label="Switch color theme">
            ${renderThemeIcon()}
          </button>
        </div>
      </header>

      <nav class="tab-bar" aria-label="Dashboard views">
        <div class="tabs" role="tablist">
          <button type="button" role="tab" aria-selected="${state.activeTab === 'overview'}" class="tab-btn ${state.activeTab === 'overview' ? 'active' : ''}" data-tab="overview">Overview</button>
          <button type="button" role="tab" aria-selected="${state.activeTab === 'charts'}" class="tab-btn ${state.activeTab === 'charts' ? 'active' : ''}" data-tab="charts">Charts</button>
          <button type="button" role="tab" aria-selected="${state.activeTab === 'chats'}" class="tab-btn ${state.activeTab === 'chats' ? 'active' : ''}" data-tab="chats">
            Chats
            <span class="tab-count">${esc(String(s.rootChats))}</span>
          </button>
        </div>
        <span class="scope-pill tabular">${esc(scopeLabel)}</span>
      </nav>

      ${state.error ? `<div class="error-banner">${esc(state.error)}</div>` : ''}

      ${mainContent}

      <footer class="footer-note tabular">
        <span>${esc(scopeLabel)}</span>
        <span>${state.activeTab === 'chats' ? 'Click any chat row to inspect subagents' : 'Hover charts for details · Click Top Chats to inspect'}</span>
      </footer>
    </div>
  `;

  bindEvents();

  if (activeId) {
    const next = document.getElementById(activeId);
    if (next) {
      next.focus();
      if (selStart !== null && typeof next.setSelectionRange === 'function') {
        try {
          next.setSelectionRange(selStart, selEnd ?? selStart);
        } catch {
          // ignore non-text input types
        }
      }
    }
  }
}

function parseTooltipLines(el) {
  try {
    return JSON.parse(el.getAttribute('data-tt-lines') || '[]');
  } catch {
    return [];
  }
}

function bindTooltipTargets() {
  rootEl.querySelectorAll('[data-tt-title]').forEach((el) => {
    el.addEventListener('pointerenter', (e) => {
      showTooltip(e.clientX, e.clientY, el.getAttribute('data-tt-title') || '', parseTooltipLines(el));
    });
    el.addEventListener('pointermove', (e) => {
      positionTooltip(e.clientX, e.clientY);
    });
    el.addEventListener('pointerleave', () => {
      hideTooltip();
    });
  });

  // Sync Donut slice <-> legend highlight without re-rendering
  rootEl.querySelectorAll('[data-donut-card]').forEach((card) => {
    const svg = card.querySelector('.donut-svg');
    const items = card.querySelectorAll('[data-slice-idx]');
    const setActive = (idx) => {
      if (svg) svg.classList.toggle('has-hover', idx !== null);
      items.forEach((node) => {
        node.classList.toggle('is-active', idx !== null && node.getAttribute('data-slice-idx') === idx);
      });
    };
    items.forEach((node) => {
      const idx = node.getAttribute('data-slice-idx');
      node.addEventListener('pointerenter', () => setActive(idx));
      node.addEventListener('pointerleave', () => setActive(null));
    });
  });
}

function bindEvents() {
  rootEl.querySelectorAll('[data-tab]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const next = btn.getAttribute('data-tab');
      if (next && next !== state.activeTab) {
        hideTooltip();
        state.activeTab = next;
        render();
      }
    });
  });

  rootEl.querySelectorAll('[data-activity-metric]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const next = btn.getAttribute('data-activity-metric');
      if (next && next !== state.activityMetric) {
        hideTooltip();
        state.activityMetric = next;
        render();
      }
    });
  });

  rootEl.querySelectorAll('[data-donut-metric]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const next = btn.getAttribute('data-donut-metric');
      if (next && next !== state.donutMetric) {
        hideTooltip();
        state.donutMetric = next;
        render();
      }
    });
  });

  rootEl.querySelectorAll('[data-scope]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const nextScope = btn.getAttribute('data-scope');
      if (nextScope && nextScope !== state.payload?.scope) {
        fetchData({ scope: nextScope });
      }
    });
  });

  const monthSelect = document.getElementById('month-select');
  if (monthSelect) {
    monthSelect.addEventListener('change', () => {
      fetchData({ month: monthSelect.value });
    });
  }

  const sortSelect = document.getElementById('sort-select');
  if (sortSelect) {
    sortSelect.addEventListener('change', () => {
      state.sortBy = sortSelect.value;
      render();
    });
  }

  const searchInput = document.getElementById('search-input');
  if (searchInput) {
    searchInput.addEventListener('input', () => {
      state.search = searchInput.value;
      render();
    });
  }

  rootEl.querySelectorAll('[data-family-chip]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const fam = btn.getAttribute('data-family-chip') || 'All';
      state.familyFilter = fam;
      render();
    });
  });

  rootEl.querySelectorAll('[data-family-jump]').forEach((el) => {
    el.addEventListener('click', () => {
      const fam = el.getAttribute('data-family-jump');
      if (!fam) return;
      hideTooltip();
      state.activeTab = 'chats';
      state.familyFilter = fam;
      state.search = '';
      render();
    });
  });

  rootEl.querySelectorAll('[data-jump-chat]').forEach((btn) => {
    btn.addEventListener('click', () => {
      jumpToChat(btn.getAttribute('data-jump-chat'));
    });
  });

  rootEl.querySelectorAll('[data-action="refresh"]').forEach((btn) => {
    btn.addEventListener('click', () => fetchData());
  });

  rootEl.querySelectorAll('[data-action="toggle-theme"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      setTheme(state.theme === 'dark' ? 'light' : 'dark', true);
      if (!bgRafId) drawLivingFrame(bgStaticTimeSec);
      render();
    });
  });

  rootEl.querySelectorAll('[data-action="toggle-motion"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.manualMotion = true;
      state.motionEnabled = !state.motionEnabled;
      syncBackgroundMotion();
      render();
    });
  });

  rootEl.querySelectorAll('[data-action="switch-month"]').forEach((btn) => {
    btn.addEventListener('click', () => fetchData({ scope: 'month' }));
  });

  rootEl.querySelectorAll('[data-action="clear-filters"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.search = '';
      state.familyFilter = 'All';
      render();
    });
  });

  rootEl.querySelectorAll('[data-action="toggle-budget"]').forEach((btn) => {
    btn.addEventListener('click', () => {
      state.editingBudget = !state.editingBudget;
      state.error = '';
      if (state.editingBudget) {
        state.budgetDraft = String(Math.round(state.payload?.summary?.monthlySubUsd || 200));
        state.billingResetDraft = String(Math.round(state.payload?.billingResetDay || 1));
      }
      render();
    });
  });

  rootEl.querySelectorAll('[data-budget-preset]').forEach((btn) => {
    btn.addEventListener('click', () => {
      saveBudget({ monthlySubUsd: Number(btn.getAttribute('data-budget-preset')) });
    });
  });

  const budgetInput = document.getElementById('budget-input');
  if (budgetInput) {
    budgetInput.addEventListener('input', () => {
      state.budgetDraft = budgetInput.value;
    });
  }

  const budgetForm = document.getElementById('budget-form');
  if (budgetForm) {
    budgetForm.addEventListener('submit', (e) => {
      e.preventDefault();
      saveBudget({ monthlySubUsd: state.budgetDraft });
    });
  }

  const resetDayInput = document.getElementById('reset-day-input');
  if (resetDayInput) {
    resetDayInput.addEventListener('input', () => {
      state.billingResetDraft = resetDayInput.value;
    });
  }

  const resetDayForm = document.getElementById('reset-day-form');
  if (resetDayForm) {
    resetDayForm.addEventListener('submit', (e) => {
      e.preventDefault();
      saveBudget({
        monthlySubUsd: Number(state.payload?.summary?.monthlySubUsd || 200),
        billingResetDay: Number(state.billingResetDraft),
      });
    });
  }

  rootEl.querySelectorAll('[data-toggle-id]').forEach((btn) => {
    btn.addEventListener('click', () => {
      const id = btn.getAttribute('data-toggle-id');
      if (!id) return;
      if (state.expanded.has(id)) {
        state.expanded.delete(id);
      } else {
        state.expanded.add(id);
      }
      state.focusedChatId = id;
      render();
    });
  });

  bindTooltipTargets();
}

// Register handlers BEFORE connect() so no initial notification is missed.
app.ontoolinput = () => {
  if (!state.payload) {
    state.loading = true;
    render();
  }
};

app.ontoolresult = (result) => {
  if (result?.structuredContent) {
    state.payload = result.structuredContent;
    state.receivedInitial = true;
    state.error = '';
  } else if (result?.isError) {
    state.error = 'Failed to load dashboard data.';
  }
  state.loading = false;
  state.refreshing = false;
  render();
};

app.onhostcontextchanged = (ctx) => {
  applyHostContext(ctx);
  if (!bgRafId) drawLivingFrame(bgStaticTimeSec);
  render();
};

// Apply Midnight Slate dark default (or host/media preference) before first paint.
setTheme(getPreferredInitialTheme(), false);
initLivingBackground();
render();

async function boot() {
  try {
    await app.connect();
    applyHostContext(app.getHostContext());
    render();
    setTimeout(() => {
      if (!state.receivedInitial) {
        fetchData({ scope: 'month' });
      }
    }, 350);
  } catch (err) {
    state.loading = false;
    state.error = err?.message || 'Failed to connect to host.';
    render();
  }
}

boot();
