(() => {
  'use strict';

  const api = window.kestrel;
  const $ = (id) => document.getElementById(id);
  const app = $('app');
  const shell = $('shell');
  const dockBar = $('dockBar');
  const dockPanel = $('dockPanel');
  const tabBody = $('tabBody');
  const gateSlot = $('gateSlot');
  const stepsEl = $('steps');
  const prompt = $('prompt');
  const inputShell = $('inputShell');
  const voiceRow = $('voiceRow');
  const composerError = $('composerError');
  const composerErrorText = $('composerErrorText');

  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const T = (key, fallback, vars) => (window.KestrelTheme ? window.KestrelTheme.t(key, fallback, vars) : (fallback !== undefined ? fallback : ''));

  /* --------------------------------- icons --------------------------------- */
  const I = {
    lock: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="9" rx="2.6"/><path d="M8 11V8a4 4 0 018 0v3"/><circle cx="12" cy="15.5" r="1.2" fill="currentColor" stroke="none"/></svg>',
    shield: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3.5l7.5 3v5.2c0 4.6-3 7.9-7.5 9.3-4.5-1.4-7.5-4.7-7.5-9.3V6.5l7.5-3z"/><path d="M12 9v4"/><circle cx="12" cy="16" r="1" fill="currentColor" stroke="none"/></svg>',
    chat: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 6.5h15v10h-8l-4.5 3.5v-3.5h-2.5z"/><path d="M9.6 10.2c.2-1 1.2-1.7 2.5-1.7 1.4 0 2.4.8 2.4 2 0 1.5-1.9 1.6-2.4 2.8"/><circle cx="12.1" cy="15.1" r=".9" fill="currentColor" stroke="none"/></svg>',
    pause: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M9 6v12M15 6v12"/></svg>',
    play: '<svg viewBox="0 0 24 24" fill="currentColor"><path d="M8 5.6v12.8c0 .8.9 1.3 1.6.9l10.2-6.4c.6-.4.6-1.3 0-1.7L9.6 4.7c-.7-.4-1.6.1-1.6.9z"/></svg>',
    check: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
    checkCircle: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="8.5"/><path d="M8.2 12.3l2.6 2.6 5-5.2"/></svg>',
    x: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round"><path d="M6.5 6.5l11 11M17.5 6.5l-11 11"/></svg>',
    alert: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 4.2l8.2 14.3H3.8L12 4.2z"/><path d="M12 10v4"/><circle cx="12" cy="16.4" r="1" fill="currentColor" stroke="none"/></svg>',
    square: '<svg viewBox="0 0 24 24" fill="currentColor"><rect x="7" y="7" width="10" height="10" rx="2.2"/></svg>',
    refresh: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M20 11a8 8 0 10-2.3 6.3"/><path d="M20 5v6h-6"/></svg>',
    plug: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3v5M15 3v5M7 8h10v4a5 5 0 01-10 0V8zM12 17v4"/></svg>',
    key: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="8.5" cy="15.5" r="3.5"/><path d="M11 13l8-8M16 8l2.5 2.5M13.5 10.5l2 2"/></svg>',
    speaker: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.2L12 18.5v-13L7.2 9.5H4z"/><path d="M15.5 9a4.2 4.2 0 010 6"/><path d="M18 6.5a7.5 7.5 0 010 11"/></svg>',
    speakerOff: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M4 9.5v5h3.2L12 18.5v-13L7.2 9.5H4z"/><path d="M16 9.5l5 5M21 9.5l-5 5"/></svg>',
    arrowUp: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19V5M6 11l6-6 6 6"/></svg>',
    checkSend: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>',
    eye: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 12S6.8 6.5 12 6.5 20.5 12 20.5 12 17.2 17.5 12 17.5 3.5 12 3.5 12z"/><circle cx="12" cy="12" r="2.6"/></svg>',
    doc: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4"/></svg>'
  };

  /* --------------------------------- state --------------------------------- */
  const ui = {
    cfg: null,
    catalog: [],
    view: 'loading',
    tab: 'model',
    status: 'idle',
    goal: '',
    demo: false,
    step: 0,
    maxSteps: 40,
    paused: false,
    gate: null,
    questionOpen: false,
    lastPrompt: '',
    settingsReturn: 'welcome',
    fetchedModels: {},
    stepEls: {},
    thoughtTimer: null,
    gateFlashTimer: null,
    recording: false,
    transcribing: false,
    recCancelled: false,
    mediaRecorder: null,
    mediaStream: null,
    chunks: [],
    recMime: 'audio/webm',
    recStart: 0,
    recTimer: null,
    audioCtx: null,
    analyser: null,
    waveRaf: null,
    audioEl: null,
    micErrorShown: false,
    expanded: false,
    autoExpanded: false,
    lastSnippet: '',
    captureTimer: null,
    setupMode: false,
    setupFinishing: false,
    morphing: false,
    winHeight: null,
    firstResize: true,
    quitting: false,
    whiteboardUsed: false,
    browserSetup: { open: false, installing: false, done: false, returnView: 'welcome', log: [], status: null }
  };

  /* ----------------------------- model labels ------------------------------ */
  const MODEL_LABELS = {
    'deepseek-flash': 'DeepSeek V4.1 Flash — vision + thinking',
    'deepseek-v4-pro': 'DeepSeek V4 Pro — 1M context, text only',
    'deepseek-v4-flash': 'DeepSeek V4 Flash (legacy → V4.1 Flash)',
    'deepseek-chat': 'DeepSeek Chat (legacy → V4.1 Flash non-thinking)',
    'deepseek-reasoner': 'DeepSeek Reasoner (legacy → V4.1 Flash thinking)',
    'gpt-5': 'GPT-5',
    'gpt-5-mini': 'GPT-5 mini',
    'gpt-4.1': 'GPT-4.1',
    'gpt-4.1-mini': 'GPT-4.1 mini',
    'gpt-4o': 'GPT-4o',
    'claude-sonnet-4-5': 'Claude Sonnet 4.5',
    'claude-haiku-4-5': 'Claude Haiku 4.5',
    'claude-opus-4-1': 'Claude Opus 4.1',
    'gemini-2.5-flash': 'Gemini 2.5 Flash',
    'gemini-2.5-pro': 'Gemini 2.5 Pro',
    'gemini-2.0-flash': 'Gemini 2.0 Flash',
    'openai/gpt-4.1': 'GPT-4.1 (OpenRouter)',
    'google/gemini-2.5-flash': 'Gemini 2.5 Flash (OpenRouter)',
    'anthropic/claude-sonnet-4.5': 'Claude Sonnet 4.5 (OpenRouter)',
    'qwen/qwen2.5-vl-72b-instruct': 'Qwen 2.5 VL 72B — strong vision',
    'meta-llama/llama-4-scout-17b-16e-instruct': 'Llama 4 Scout 17B (vision)',
    'meta-llama/llama-4-maverick-17b-128e-instruct': 'Llama 4 Maverick 17B (vision)',
    'llama-3.2-90b-vision-preview': 'Llama 3.2 90B Vision',
    'pixtral-large-latest': 'Pixtral Large (latest)',
    'pixtral-12b-2409': 'Pixtral 12B (2409)',
    'mistral-medium-latest': 'Mistral Medium (latest)',
    'grok-4-fast-non-reasoning': 'Grok 4 Fast — non-reasoning',
    'grok-4-fast-reasoning': 'Grok 4 Fast — reasoning',
    'grok-4': 'Grok 4',
    'qwen/qwen2.5-vl-72b-instruct': 'Qwen 2.5 VL 72B — strong vision',
    'meta-llama/llama-4-scout-17b-16e-instruct': 'Llama 4 Scout 17B (vision)',
    'google/gemma-3-27b-it': 'Gemma 3 27B (instruction tuned)',
    'accounts/fireworks/models/qwen2-vl-72b-instruct': 'Qwen2 VL 72B (vision)',
    'accounts/fireworks/models/llama4-scout-instruct-basic': 'Llama 4 Scout Instruct',
    'llama-4-scout-17b-16e-instruct': 'Llama 4 Scout 17B',
    'llama-4-maverick-17b-128e-instruct': 'Llama 4 Maverick 17B',
    'qwen2.5vl:7b': 'Qwen 2.5 VL 7B (local)',
    'qwen2.5vl:3b': 'Qwen 2.5 VL 3B (local)',
    'llama3.2-vision': 'Llama 3.2 Vision (local)',
    'llava': 'LLaVA (local vision)',
    'gemma3:12b': 'Gemma 3 12B (local)',
    'mistral-small3.1': 'Mistral Small 3.1 (local)',
  };
  const MODEL_BRANDS = {
    deepseek: 'DeepSeek', gpt: 'GPT', claude: 'Claude', gemini: 'Gemini', qwen: 'Qwen',
    qwen2: 'Qwen2', qwen2: 'Qwen2', qwen25: 'Qwen2.5', llama: 'Llama', llama3: 'Llama 3',
    llama4: 'Llama 4', gemma: 'Gemma', gemma3: 'Gemma 3', mistral: 'Mistral', pixtral: 'Pixtral',
    grok: 'Grok', sonnet: 'Sonnet', haiku: 'Haiku', opus: 'Opus', flash: 'Flash', pro: 'Pro',
    mini: 'mini', mini: 'mini', vision: 'Vision', reasoner: 'Reasoner', chat: 'Chat',
    instruct: 'Instruct', vl: 'VL', it: 'IT', oss: 'OSS', latest: 'latest', preview: 'Preview',
    non: 'non', reasoning: 'reasoning', turbo: 'Turbo', lite: 'Lite', max: 'Max',
  };
  function prettyModelName(id) {
    const raw = String(id || '').trim();
    if (!raw) return '';
    const lower = raw.toLowerCase();
    if (MODEL_LABELS[lower]) return MODEL_LABELS[lower];
    // Also try without provider prefix for namespaced ids.
    let base = raw.split('/').pop() || raw;
    const lowerBase = base.toLowerCase();
    if (MODEL_LABELS[lowerBase]) return MODEL_LABELS[lowerBase];
    // Handle local tags like model:tag and version numbers.
    base = base.replace(/[:]/g, ' ').replace(/[-_]+/g, ' ').trim();
    const tokens = base.split(/\s+/).filter(Boolean).map((tok) => {
      const tl = tok.toLowerCase();
      if (MODEL_BRANDS[tl]) return MODEL_BRANDS[tl];
      // qwen2.5 / qwen25 etc.
      if (/^qwen/i.test(tl)) return tok.replace(/^qwen/i, 'Qwen');
      if (/^llama/i.test(tl)) return tok.replace(/^llama/i, 'Llama');
      if (/^gemma/i.test(tl)) return tok.replace(/^gemma/i, 'Gemma');
      if (/^gpt/i.test(tl)) return tok.replace(/^gpt/i, 'GPT');
      if (/^deepseek/i.test(tl)) return tok.replace(/^deepseek/i, 'DeepSeek');
      if (/^claude/i.test(tl)) return tok.replace(/^claude/i, 'Claude');
      if (/^gemini/i.test(tl)) return tok.replace(/^gemini/i, 'Gemini');
      if (/^\d+(\.\d+)?[bmk]$/i.test(tl)) return tok.toUpperCase();
      if (/^\d+(\.\d+)?$/.test(tok)) return tok;
      if (tok.length <= 4 && tok === tok.toUpperCase()) return tok;
      return tok.charAt(0).toUpperCase() + tok.slice(1);
    });
    // Put provider tag in parentheses for known namespaced ids (e.g. Together).
    return tokens.join(' ');
  }
  function updateModelFriendly(p, modelId) {
    const el = $('modelFriendly');
    if (!el) return;
    const id = String(modelId || '').trim();
    if (!id) { el.textContent = ''; return; }
    const nice = prettyModelName(id);
    el.innerHTML = `<span class="model-nice">${esc(nice)}</span>${nice.toLowerCase() !== id.toLowerCase() ? ` <span class="model-raw">· API id: ${esc(id)}</span>` : ''}`;
  }

  /* ------------------------------- utilities ------------------------------- */
  const getPath = (obj, path) => path.split('.').reduce((o, k) => (o == null ? undefined : o[k]), obj);
  const pad2 = (n) => String(n).padStart(2, '0');
  const activeId = () => (ui.cfg ? ui.cfg.activeProvider : null);
  const activeProv = () => (ui.catalog || []).find((p) => p.id === activeId()) || null;
  const activeCfg = () => (ui.cfg && ui.cfg.providers ? (ui.cfg.providers[activeId()] || {}) : {});
  const providerReady = () => {
    const p = activeProv(), c = activeCfg();
    if (!p) return false;
    if (p.local) return true;
    if (p.needsKey) return !!c.hasKey;
    return true;
  };

  function isAttached() {
    return !!(ui.cfg && ui.cfg.behavior && ui.cfg.behavior.dockAttached);
  }
  function applyDockMode() {
    const att = isAttached();
    document.documentElement.dataset.attached = att ? 'true' : 'false';
    if (app) app.dataset.attached = att ? 'true' : 'false';
  }
  function applyServerConfig(newCfg) {
    if (!newCfg) return;
    ui.cfg = { ...(ui.cfg || {}), ...newCfg };
    if (newCfg.defaultSystemPrompt) ui.defaultSystemPrompt = newCfg.defaultSystemPrompt;
    if (Array.isArray(newCfg.ocrLanguagesAvailable)) ui.ocrLanguagesAvailable = newCfg.ocrLanguagesAvailable;
    if (newCfg.browserStatus) ui.browserStatus = newCfg.browserStatus;
    if (ui.cfg.behavior) applyDockMode();
    updateProviderMeta();
    updateMuteButton();
  }

  const ARROW_SVG = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M13 6l6 6-6 6"/></svg>';
  function renderSuggestions() {
    const wrap = $('suggestions');
    if (!wrap) return;
    let items = T('welcome.suggestions', []);
    if (!Array.isArray(items)) items = [];
    wrap.innerHTML = '';
    for (const it of items) {
      const text = typeof it === 'string' ? it : (it && it.text) || '';
      const promptText = typeof it === 'string' ? it : (it && (it.prompt || it.text)) || '';
      if (!text) continue;
      const btn = document.createElement('button');
      btn.className = 'suggestion';
      btn.dataset.prompt = promptText;
      btn.innerHTML = `<span class="sug-text">${esc(text)}</span><span class="sug-arrow">${ARROW_SVG}</span>`;
      wrap.appendChild(btn);
    }
  }

  function updateProviderMeta() {
    if (!ui.cfg) return;
    const p = activeProv(), c = activeCfg();
    const ready = providerReady();
    const meta = $('providerMeta');
    meta.classList.toggle('ok', ready);
    let text = T('welcome.provider_none', 'No model connected yet');
    if (p) {
      if (ready) {
        const model = (c && c.model) || p.defaultModel || '';
        const modelPart = model
          ? T('welcome.provider_model', ' · {model}', { model })
          : T('welcome.provider_model', ' · {model}', { model: T('welcome.provider_choose_model', 'choose a model') });
        text = T('welcome.provider_ready', '{provider}{model}', { provider: p.label, model: modelPart });
      } else if (p.needsKey && !c.hasKey) {
        text = T('welcome.provider_connect', 'Connect {provider}', { provider: p.label });
      }
    }
    $('providerMetaText').textContent = text;
  }

  function setView(view) {
    ui.view = view;
    app.dataset.view = view;
    requestResize();
  }

  function setTopStatus(status, override) {
    ui.status = status;
    app.dataset.status = status;
    const keyMap = {
      idle: 'ready', thinking: 'thinking', acting: 'acting', handoff: 'handoff', review: 'review',
      input: 'input', paused: 'paused', done: 'done', error: 'error', stopped: 'stopped'
    };
    const fallbackMap = {
      idle: 'Ready', thinking: 'Looking at your screen', acting: 'Acting on screen',
      handoff: 'Your turn', review: 'Needs your call', input: 'Waiting for your answer',
      paused: 'Paused — your turn', done: 'Done', error: 'Needs attention', stopped: 'Stopped'
    };
    let text = override || T('status.' + (keyMap[status] || status), fallbackMap[status] || status);
    if (!override && ui.demo && (status === 'thinking' || status === 'acting')) {
      text = status === 'acting' ? T('status.demo_acting', 'Demo · acting') : T('status.demo_watching', 'Demo · watching');
    }
    $('statusText').textContent = text;
    updateDockMeta();
    updateComposer();
  }

  function setThought(text, animate = true) {
    const el = $('thought');
    const clean = String(text || '').trim();
    if (!clean) return;
    ui.lastSnippet = clean;
    updateDockMeta();
    if (ui.thoughtTimer) clearTimeout(ui.thoughtTimer);
    if (!animate || el.textContent.trim() === clean) { el.textContent = clean; el.classList.remove('swap'); return; }
    el.classList.add('swap');
    ui.thoughtTimer = setTimeout(() => {
      el.textContent = clean;
      el.classList.remove('swap');
      ui.thoughtTimer = null;
    }, 140);
  }

  /* -------------------------------- top dock -------------------------------- */
  function updateDockMeta() {
    if (!ui.cfg) return;
    const snippetEl = $('dockSnippet');
    const stepEl = $('dockStep');
    const stopDock = $('btnStopDock');
    const working = ['thinking', 'acting', 'handoff', 'review', 'input', 'paused'].includes(ui.status);
    if (stopDock) stopDock.hidden = !(ui.sessionActive && working);
    if (stepEl) {
      const showStep = !!(ui.sessionActive && ui.step > 0);
      stepEl.hidden = !showStep;
      if (showStep) stepEl.textContent = `${ui.step} / ${ui.maxSteps}`;
    }
    if (!snippetEl) return;
    let text = T('dock.sub_idle', 'Click to ask Kestrel anything');
    if (ui.setupMode) {
      text = T('dock.sub_idle', 'Click to ask Kestrel anything');
    } else if (ui.view === 'settings') {
      text = T('settings.title', 'Settings');
    } else if (ui.sessionActive) {
      if (ui.status === 'handoff') text = T('dock.sub_handoff', 'Your turn — click to review');
      else if (ui.status === 'review') text = T('dock.sub_review', 'Needs your call — click to review');
      else if (ui.status === 'paused') text = T('dock.sub_paused', 'Paused — click to resume');
      else if (ui.status === 'limit') text = T('dock.sub_limit', 'Step limit reached — click to continue');
      else if (ui.status === 'compacting') text = T('dock.sub_compacting', 'Compacting the session…');
      else if (ui.status === 'done') text = T('dock.sub_done', 'Done — click to see the summary');
      else if (ui.status === 'error') text = T('dock.sub_error', 'Something went wrong — click to see');
      else if (ui.status === 'thinking' || ui.status === 'acting') {
        text = ui.lastSnippet || (ui.demo ? T('dock.sub_demo', 'Demo · watching the walkthrough') : T('dock.sub_working', 'Working on it — click to watch'));
      } else text = ui.goal || text;
    } else if (ui.lastSnippet && ui.status === 'error') {
      text = ui.lastSnippet;
    }
    snippetEl.textContent = text;
    snippetEl.title = text;
  }

  function setExpanded(expanded, opts = {}) {
    if (ui.compactMode) return;
    const next = !!expanded;
    const changed = ui.expanded !== next;
    ui.expanded = next;
    app.dataset.expanded = next ? 'true' : 'false';
    const btn = $('btnToggle');
    if (btn) {
      btn.title = next ? T('dock.collapse', 'Collapse to dock') : T('dock.expand', 'Expand dock');
      btn.setAttribute('aria-label', btn.title);
      btn.setAttribute('aria-expanded', next ? 'true' : 'false');
    }
    if (changed && !ui.setupMode) {
      ui.morphing = true;
      // Two frames so the new view/layout is measured before morphing the window.
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          if (ui.setupMode) { ui.morphing = false; return; }
          const target = next ? expandedHeight() : collapsedHeight();
          morphWindowHeight(target, next ? 420 : 330, () => {
            ui.morphing = false;
            if (next) requestResize();
          });
        });
      });
    }
    if (next) {
      if (!opts.noFocus) {
        setTimeout(() => {
          try {
            if (!inputShell.classList.contains('disabled')) prompt.focus();
          } catch { /* ignore */ }
        }, 140);
      }
    } else {
      try { prompt.blur(); } catch { /* ignore */ }
    }
  }

  function joinError(res, fallback) {
    const err = (res && res.error) || fallback || '';
    const hint = res && res.hint;
    if (err && hint) return T('composer.error_joined', '{error} — {hint}', { error: err, hint });
    return err || hint || '';
  }
  function showComposerError(msg) {
    composerError.hidden = false;
    composerErrorText.textContent = msg;
    requestResize();
  }
  function hideComposerError() {
    if (composerError.hidden) return;
    composerError.hidden = true;
    composerErrorText.textContent = '';
    requestResize();
  }

  function autoGrow() {
    // The prompt is a fixed-height field (scrolls internally for multi-line text)
    // so typing never resizes the expanded dock window.
    prompt.style.height = '36px';
  }

  function updateComposer() {
    if (!ui.cfg) return;
    const s = ui.status;
    let disabled = false;
    let placeholder = T('composer.placeholder', 'Tell Kestrel what to do');
    let answer = false;
    let steer = false;
    let hint = T('composer.hint_default', 'Type a task or tap the mic. Moving your mouse pauses Kestrel.');
    if (s === 'thinking' || s === 'acting') {
      disabled = true; placeholder = T('composer.placeholder_working', 'Kestrel is working — press Stop to change course.');
    } else if (s === 'handoff') {
      disabled = true; placeholder = T('composer.placeholder_handoff', 'This step is yours — Kestrel won’t act until you say it’s finished.');
      hint = T('composer.hint_handoff', 'Kestrel will not act on a sensitive step, even if instructed.');
    } else if (s === 'review') {
      disabled = true; placeholder = T('composer.placeholder_review', 'Confirm or skip the action above.');
    } else if (s === 'input') {
      answer = true; placeholder = T('composer.placeholder_answer', 'Type your answer…');
      hint = T('composer.hint_answer', 'Press Enter to send your answer to Kestrel.');
    } else if (s === 'paused') {
      steer = true;
      placeholder = T('composer.placeholder_steer', 'Add steering guidance — Enter resumes Kestrel…');
      hint = T('composer.hint_steer', 'Tell Kestrel what to do next. Enter sends your guidance and resumes.');
    } else if (s === 'limit') {
      disabled = true; placeholder = T('composer.placeholder_limit', 'Step limit reached — continue above.');
      hint = T('composer.hint_limit', 'Kestrel can compact the session and continue from where it left off.');
    } else if (s === 'compacting') {
      disabled = true; placeholder = T('composer.placeholder_compacting', 'Compacting the session…');
      hint = T('composer.hint_compacting', 'Summarizing messages, tool calls and thoughts — the system prompt stays untouched.');
    }
    inputShell.classList.toggle('disabled', disabled);
    prompt.placeholder = placeholder;
    $('hintText').innerHTML = hint;
    const sendBtn = $('btnSend');
    const micBtn = $('btnMic');
    const wantMode = answer ? 'answer' : 'arrow';
    if (ui.sendMode !== wantMode) {
      ui.sendMode = wantMode;
      sendBtn.innerHTML = answer ? I.checkSend : I.arrowUp;
    }
    sendBtn.classList.toggle('answer', answer);
    sendBtn.disabled = disabled || ui.recording || ui.transcribing || !prompt.value.trim();
    micBtn.disabled = disabled || steer || ui.transcribing;
    sendBtn.title = answer ? T('composer.send_title_answer', 'Send answer') : steer ? T('composer.send_title_steer', 'Send guidance & resume') : T('composer.send_title_run', 'Run task');
    updateDockMeta();
  }

  /* -------------------------------- resize --------------------------------- */
  let resizeTimer = null;
  let heightRaf = null;
  let heightFallback = null;

  function collapsedHeight() {
    const barH = (dockBar && dockBar.offsetHeight) || 48;
    return Math.ceil(barH + 2 + (isAttached() ? 12 : 22));
  }
  function expandedHeight() {
    const barH = (dockBar && dockBar.offsetHeight) || 48;
    if (!dockPanel) return collapsedHeight();
    const panelH = Math.min(900, dockPanel.scrollHeight || 0);
    return Math.max(collapsedHeight(), Math.ceil(barH + panelH + 2 + (isAttached() ? 15 : 25)));
  }
  function applyWindowHeight(h) {
    ui.winHeight = h;
    try { api.resizeConsole(h); } catch { /* ignore */ }
  }
  function applyWindowBox(w, h) {
    ui.winWidth = w;
    ui.winHeight = h;
    try {
      if (api.dockSize) api.dockSize(w, h);
      else api.resizeConsole(h);
    } catch { /* ignore */ }
  }
  function morphWindowBox(targetW, targetH, duration = 420, done) {
    if (heightRaf) { cancelAnimationFrame(heightRaf); heightRaf = null; }
    if (heightFallback) { clearTimeout(heightFallback); heightFallback = null; }
    const startW = (ui.winWidth == null ? 680 : ui.winWidth);
    const startH = (ui.winHeight == null ? (window.innerHeight || targetH) : ui.winHeight);
    let finished = false;
    const finish = () => {
      if (finished) return;
      finished = true;
      if (heightRaf) { cancelAnimationFrame(heightRaf); heightRaf = null; }
      if (heightFallback) { clearTimeout(heightFallback); heightFallback = null; }
      applyWindowBox(targetW, targetH);
      if (done) done();
    };
    if (duration <= 0) { finish(); return; }
    const t0 = performance.now();
    const ease = (p) => 1 - Math.pow(1 - p, 3);
    const step = (now) => {
      if (finished) return;
      const p = Math.min(1, (now - t0) / duration);
      const e = ease(p);
      applyWindowBox(startW + (targetW - startW) * e, startH + (targetH - startH) * e);
      if (p < 1) heightRaf = requestAnimationFrame(step);
      else finish();
    };
    heightRaf = requestAnimationFrame(step);
    heightFallback = setTimeout(finish, duration + 240);
  }
  function morphWindowHeight(target, duration = 300, done) {
    if (heightRaf) { cancelAnimationFrame(heightRaf); heightRaf = null; }
    if (heightFallback) { clearTimeout(heightFallback); heightFallback = null; }
    const startH = (ui.winHeight == null ? (window.innerHeight || target) : ui.winHeight);
    const from = Math.max(56, startH);
    let finished = false;
    const finish = () => {
      if (finished) return;
      finished = true;
      if (heightRaf) { cancelAnimationFrame(heightRaf); heightRaf = null; }
      if (heightFallback) { clearTimeout(heightFallback); heightFallback = null; }
      applyWindowHeight(target);
      if (done) done();
    };
    if (duration <= 0 || Math.abs(target - from) < 1.2) { finish(); return; }
    const t0 = performance.now();
    const ease = (p) => 1 - Math.pow(1 - p, 3);
    const step = (now) => {
      if (finished) return;
      const p = Math.min(1, (now - t0) / duration);
      applyWindowHeight(from + (target - from) * ease(p));
      if (p < 1) heightRaf = requestAnimationFrame(step);
      else finish();
    };
    heightRaf = requestAnimationFrame(step);
    heightFallback = setTimeout(finish, duration + 220);
  }
  function requestResize() {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => {
      if (ui.setupMode || ui.morphing || ui.compactMode) return;
      const target = ui.expanded ? expandedHeight() : collapsedHeight();
      if (ui.firstResize) {
        ui.firstResize = false;
        if (ui.winHeight == null) ui.winHeight = window.innerHeight || target;
        morphWindowHeight(target, 0);
        return;
      }
      if (ui.winHeight == null) ui.winHeight = window.innerHeight || target;
      if (Math.abs(target - ui.winHeight) < 2) return;
      morphWindowHeight(target, 230);
    }, 28);
  }
  function watchResize() {
    try {
      const ro = new ResizeObserver(() => requestResize());
      ['viewWelcome', 'viewSession', 'viewSettings', 'composer', 'voiceRow', 'gateSlot'].forEach((id) => {
        const el = $(id);
        if (el) ro.observe(el);
      });
    } catch { /* ignore */ }
    setTimeout(requestResize, 80);
  }

  /* ----------------------------- startup intro ----------------------------- */
  async function runDockIntro() {
    ui.expanded = false;
    app.dataset.expanded = 'false';
    document.documentElement.dataset.intro = 'ball';
    const targetH = collapsedHeight();
    try { api.introFrame(0, targetH); } catch { /* ignore */ }
    // Let the dot paint once, then slide/expand/morph all at once (both sides together).
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    document.documentElement.dataset.intro = 'morph';
    const dur = 900;
    const t0 = performance.now();
    await new Promise((resolve) => {
      let finished = false;
      const finish = () => { if (finished) return; finished = true; resolve(); };
      const step = (now) => {
        if (finished) return;
        const p = Math.min(1, (now - t0) / dur);
        try { api.introFrame(p, targetH); } catch { /* ignore */ }
        if (p < 1) requestAnimationFrame(step); else finish();
      };
      requestAnimationFrame(step);
      setTimeout(finish, dur + 260);
    });
    try { api.introEnd(targetH); } catch { /* ignore */ }
    document.documentElement.dataset.intro = '';
    ui.winHeight = targetH;
    ui.firstResize = false;
    app.dataset.expanded = 'false';
    updateComposer();
    updateDockMeta();
  }

  async function runQuitAnim() {
    if (ui.quitting) return;
    ui.quitting = true;
    try { cancelRecording(); } catch { /* ignore */ }
    stopLocalAudio();
    document.documentElement.dataset.intro = 'quitting';
    const startH = Math.max(60, ui.winHeight || window.innerHeight || collapsedHeight());
    const dur = 900;
    const t0 = performance.now();
    try { api.quitFrame(0, startH); } catch { /* ignore */ }
    await new Promise((resolve) => {
      let finished = false;
      const finish = () => { if (finished) return; finished = true; resolve(); };
      const step = (now) => {
        if (finished) return;
        const p = Math.min(1, (now - t0) / dur);
        try { api.quitFrame(p, startH); } catch { /* ignore */ }
        if (p < 1) requestAnimationFrame(step); else finish();
      };
      requestAnimationFrame(step);
      setTimeout(finish, dur + 240);
    });
    // The dock is now the dot at the top edge; let the dot fade out briefly.
    if (shell) {
      shell.style.transition = 'opacity .14s ease';
      shell.style.opacity = '0';
    }
    await new Promise((r) => setTimeout(r, 150));
    try { await api.quitNow(); } catch { /* ignore */ }
  }

  /* -------------------------------- setup ---------------------------------- */
  function runSetupIntro() {
    const t0 = performance.now();
    const dur = 560;
    const step = (now) => {
      const p = Math.min(1, (now - t0) / dur);
      try { api.setupIntro(p); } catch { /* ignore */ }
      if (p < 1) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  }

  function beginSetup() {
    ui.setupMode = true;
    ui.setupFinishing = false;
    ui.morphing = false;
    ui.firstResize = true;
    app.dataset.setup = 'true';
    app.dataset.morphing = 'false';
    app.dataset.expanded = 'true';
    ui.tab = 'model';
    setView('settings');
    syncTabButtons();
    renderModelTab();
    const doneBtn = $('btnSetupDone');
    const skipBtn = $('btnSetupSkip');
    if (doneBtn) doneBtn.disabled = false;
    if (skipBtn) skipBtn.disabled = false;
    setTopStatus('idle', T('status.ready', 'Ready'));
    updateDockMeta();
    (async () => {
      try { await api.setupBegin(); } catch { /* ignore */ }
      runSetupIntro();
    })();
  }

  async function finishSetup() {
    if (!ui.setupMode || ui.setupFinishing) return;
    ui.setupFinishing = true;
    const doneBtn = $('btnSetupDone');
    const skipBtn = $('btnSetupSkip');
    if (doneBtn) doneBtn.disabled = true;
    if (skipBtn) skipBtn.disabled = true;
    try { await saveConfig({ setupComplete: true }); } catch { /* ignore */ }
    app.dataset.morphing = 'true';
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    const targetH = collapsedHeight();
    const t0 = performance.now();
    const dur = 760;
    await new Promise((resolve) => {
      let finished = false;
      const finish = () => {
        if (finished) return;
        finished = true;
        try { api.setupMorph(1, targetH); } catch { /* ignore */ }
        resolve();
      };
      const step = (now) => {
        if (finished) return;
        const p = Math.min(1, (now - t0) / dur);
        try { api.setupMorph(p, targetH); } catch { /* ignore */ }
        if (p < 1) requestAnimationFrame(step);
        else finish();
      };
      requestAnimationFrame(step);
      setTimeout(finish, dur + 280);
    });
    finalizeSetup(targetH);
  }

  window.__kestrelFinishSetup = () => finishSetup();

  function finalizeSetup(targetH) {
    ui.setupMode = false;
    ui.setupFinishing = false;
    ui.morphing = false;
    ui.firstResize = false;
    ui.expanded = false;
    ui.autoExpanded = false;
    ui.sessionActive = false;
    ui.status = 'idle';
    ui.lastSnippet = '';
    ui.winHeight = targetH;
    if (ui.cfg) ui.cfg.setupComplete = true;
    app.dataset.setup = 'false';
    app.dataset.morphing = 'false';
    app.dataset.expanded = 'false';
    app.dataset.settled = 'true';
    setTimeout(() => { app.dataset.settled = 'false'; }, 760);
    gateSlot.innerHTML = '';
    stepsEl.innerHTML = '';
    ui.stepEls = {};
    setView('welcome');
    setTopStatus('idle', T('status.ready', 'Ready'));
    updateProviderMeta();
    updateMuteButton();
    updateComposer();
    updateDockMeta();
    try { api.resizeConsole(targetH); } catch { /* ignore */ }
    setTimeout(() => { try { api.setupMorph(1, targetH); } catch { /* ignore */ } }, 30);
  }

  function hasToolLeak(text) {
    const words = String(text || '').toLowerCase().split(/[^a-z0-9_]+/).filter(Boolean);
    const banned = new Set(['grid','cell','cells','subcell','microcell','mark','marks','marker','coordinate','coordinates','click_grid','click_mark','click_text','click_subgrid','tool','tools']);
    return words.some((w) => banned.has(w));
  }
  function friendlyText(...cands) {
    for (const c of cands) {
      const t = String(c || '').trim();
      if (t && !hasToolLeak(t)) return t;
    }
    return '';
  }

  /* ----------------------------- browser setup ----------------------------- */
  function bsEls() {
    return {
      wrap: document.querySelector('.bs-wrap'), log: $('bsLog'), err: $('bsError'),
      progress: $('bsProgress'), bar: $('bsProgressBar'),
      install: $('bsInstall'), cont: $('bsContinue'), cancel: $('bsCancel'),
      orb: $('bsOrb'),
    };
  }
  function setBsStep(id, state, sub) {
    const el = $(id); if (!el) return;
    el.dataset.state = state || '';
    if (sub) { const s = el.querySelector('small'); if (s) s.textContent = sub; }
  }
  function renderBrowserSetup() {
    const st = ui.browserSetup.status || {};
    const installing = ui.browserSetup.installing;
    const done = ui.browserSetup.done;
    const els = bsEls();
    if (els.wrap) { els.wrap.dataset.installing = installing ? 'true' : 'false'; els.wrap.dataset.done = done ? 'true' : 'false'; }
    const nodeOk = !!st.node && !!st.npm;
    if (done) {
      setBsStep('bsStepNode', 'done', st.nodeVersion ? `Node ${st.nodeVersion} · npm ready` : 'Ready');
      setBsStep('bsStepRuntime', 'done', 'Playwright runtime installed');
      setBsStep('bsStepChromium', 'done', 'Playwright Chromium installed');
    } else if (installing) {
      setBsStep('bsStepNode', nodeOk ? 'done' : 'error', nodeOk ? `Node ${st.nodeVersion || ''} · npm ready` : 'Node/npm missing');
      const phase = ui.browserSetup.phase || '';
      setBsStep('bsStepRuntime', phase === 'runtime' || phase === 'start' ? 'active' : (phase === 'browser' || phase === 'done' ? 'done' : ''), phase === 'runtime' ? 'Downloading Playwright runtime…' : (phase === 'start' ? 'Preparing…' : (phase === 'browser' || phase === 'done' ? 'Installed' : 'Waiting…')));
      setBsStep('bsStepChromium', phase === 'browser' ? 'active' : (phase === 'done' ? 'done' : ''), phase === 'browser' ? 'Downloading Chromium — this is the big one…' : (phase === 'done' ? 'Installed' : 'Waiting for runtime'));
    } else {
      setBsStep('bsStepNode', nodeOk ? 'done' : 'error', nodeOk ? `Node ${st.nodeVersion || ''} · npm ready` : 'Node/npm not found — install Node.js first');
      setBsStep('bsStepRuntime', st.installed ? 'done' : '', st.installed ? 'Playwright runtime installed' : 'Not downloaded yet');
      setBsStep('bsStepChromium', st.installed ? 'done' : '', st.installed ? 'Playwright Chromium installed' : 'Not downloaded yet');
    }
    if (els.progress) {
      els.progress.classList.toggle('active', installing);
      els.progress.hidden = !installing && !done;
    }
    if (els.bar) {
      if (done) els.bar.style.width = '100%';
      else if (!installing) els.bar.style.width = '0%';
      else if (ui.browserSetup.percent != null) els.bar.style.width = `${ui.browserSetup.percent}%`;
    }
    if (els.log) {
      els.log.innerHTML = (ui.browserSetup.log || []).slice(-30).map((l) => `<div class="line">${esc(l)}</div>`).join('');
      els.log.scrollTop = els.log.scrollHeight;
    }
    if (els.err) { els.err.hidden = !ui.browserSetup.error; els.err.textContent = ui.browserSetup.error || ''; }
    if (els.install) {
      els.install.hidden = installing || done || !!st.installed;
      els.install.disabled = installing || !nodeOk;
    }
    if (els.cont) {
      els.cont.hidden = !(done || (!installing && !!st.installed));
      els.cont.textContent = done ? 'Continue' : 'Use installed browser';
    }
    if (els.cancel) els.cancel.textContent = done ? 'Close' : 'Cancel';
  }
  function openBrowserSetup(status) {
    ui.browserSetup.status = status || {};
    if (!ui.browserSetup.open) {
      ui.browserSetup.returnView = ui.view === 'settings' ? 'settings' : (ui.sessionActive ? 'session' : 'welcome');
    }
    ui.browserSetup.open = true;
    ui.browserSetup.installing = false;
    ui.browserSetup.done = false;
    ui.browserSetup.error = '';
    ui.browserSetup.log = [];
    ui.browserSetup.phase = '';
    ui.browserSetup.percent = null;
    setView('browser-setup');
    setExpanded(true, { noFocus: true });
    renderBrowserSetup();
    setTopStatus('input', T('status.browser_setup', 'Browser setup'));
    requestResize();
  }
  function closeBrowserSetup() {
    ui.browserSetup.open = false;
    const back = ui.browserSetup.returnView || 'welcome';
    setView(back === 'settings' ? 'settings' : (ui.sessionActive ? 'session' : 'welcome'));
    if (back === 'settings') { renderSettingsTab(); setTopStatus(ui.status, T('status.settings', 'Settings')); }
    else if (ui.sessionActive) setTopStatus(ui.status, ui.lastStatusText || '');
    else setTopStatus('idle', T('status.ready', 'Ready'));
    requestResize();
    updateComposer();
  }
  async function installBrowser() {
    if (ui.browserSetup.installing) return;
    ui.browserSetup.installing = true;
    ui.browserSetup.done = false;
    ui.browserSetup.error = '';
    ui.browserSetup.log = [];
    ui.browserSetup.phase = 'start';
    ui.browserSetup.percent = 4;
    renderBrowserSetup();
    requestResize();
    try {
      const res = await api.browserInstall();
      ui.browserSetup.installing = false;
      ui.browserSetup.done = true;
      ui.browserSetup.status = res || { installed: true, node: true, npm: true };
      ui.browserStatus = ui.browserSetup.status;
      ui.browserSetup.phase = 'done';
      ui.browserSetup.percent = 100;
      ui.browserSetup.log.push('✓ Playwright Chromium installed — Kestrel browser is ready.');
      renderBrowserSetup();
      requestResize();
      try { await api.browserSetupDone(); } catch { /* ignore */ }
      if (ui.cfg && ui.cfg.behavior) ui.cfg.behavior.browserReady = true;
      ui.browserSetup.autoClose = setTimeout(() => { if (ui.browserSetup.open) closeBrowserSetup(); }, 1400);
    } catch (err) {
      ui.browserSetup.installing = false;
      ui.browserSetup.error = String((err && err.message) || err || 'Install failed').replace(/^.*Error:\s*/i, '').slice(0, 600);
      renderBrowserSetup();
      requestResize();
    }
  }
  function bindBrowserSetup() {
    const els = bsEls();
    if (els.install) els.install.addEventListener('click', installBrowser);
    if (els.cont) els.cont.addEventListener('click', async () => {
      try { await api.browserSetupDone(); } catch { /* ignore */ }
      closeBrowserSetup();
    });
    if (els.cancel) els.cancel.addEventListener('click', async () => {
      clearTimeout(ui.browserSetup.autoClose);
      try { await api.browserSetupCancel(); } catch { /* ignore */ }
      closeBrowserSetup();
    });
  }

  /* ------------------------------ session view ------------------------------ */
  function actionShort(action) {
    if (!action) return '';
    const L = (k, f) => T('session.action_labels.' + k, f);
    switch (action.type) {
      case 'click':
        if (!action.x && !action.y) return '';
        return T('session.step_clicked', 'at ({x}, {y})', { x: Math.round(action.x ?? 0), y: Math.round(action.y ?? 0) });
      case 'double_click': return T('session.step_clicked', 'at ({x}, {y})', { x: Math.round(action.x ?? 0), y: Math.round(action.y ?? 0) });
      case 'right_click': return T('session.step_clicked', 'at ({x}, {y})', { x: Math.round(action.x ?? 0), y: Math.round(action.y ?? 0) });
      case 'move': return T('session.step_moved', 'Moved pointer to ({x}, {y})', { x: Math.round(action.x ?? 0), y: Math.round(action.y ?? 0) });
      case 'drag': return T('session.step_dragged', 'Dragged to ({x}, {y})', { x: Math.round((action.to && action.to[0]) ?? 0), y: Math.round((action.to && action.to[1]) ?? 0) });
      case 'scroll': return T('session.step_scrolled', 'Scrolled {direction} {n} at ({x}, {y})', {
        direction: action.dy > 0 ? T('session.step_down', 'down') : T('session.step_up', 'up'),
        n: Math.abs(action.dy ?? 0), x: Math.round(action.x ?? 0), y: Math.round(action.y ?? 0) });
      case 'type': {
        const t = String(action.text || '');
        return T('session.step_typed', 'Typed “{text}”', { text: t.length > 26 ? t.slice(0, 26) + '…' : t });
      }
      case 'key': return T('session.step_pressed', 'Pressed {keys}', { keys: action.keys || '' });
      case 'click_mark': return T('session.action_labels.click_mark_short', 'mark {mark}', { mark: action.mark ?? '?' });
      case 'click_text': return T('session.action_labels.click_text_short', '“{text}”', { text: String(action.text || '').slice(0, 28) });
      case 'click_grid': return T('session.action_labels.click_grid_short', 'cell {cell}', { cell: action.cell ?? '?' });
      case 'click_subgrid': return T('session.action_labels.click_subgrid_short', 'sub-cell {cell}', { cell: action.cell ?? '?' });
      case 'bash': return T('session.action_labels.bash_short', 'shell'); 
      case 'duck': return T('session.action_labels.duck_short', 'terminal');
      case 'quit': return T('session.action_labels.quit_short', 'quit');
      case 'clear_overlay': return T('session.action_labels.clear_overlay_short', 'clear');
      case 'mouse_code': return T('session.action_labels.mouse_code_short', 'drawing');
      case 'whiteboard': return T('session.action_labels.whiteboard_short', 'Drawing on the board');
      case 'open': return action.target || '';
      case 'wait': return T('session.step_wait', 'Wait {ms} ms', { ms: action.ms ?? 0 });
      case 'handoff': return T('gates.handoff.default_label', L('handoff_short', 'hand off to you'));
      case 'ask_user': return L('ask_short', 'asking you');
      case 'done': return action.summary || T('session.action_labels.done', 'Done');
      default: return '';
    }
  }
  function actionLabel(action) {
    if (!action) return T('session.action_labels.step', 'Step');
    const L = (k, f, vars) => T('session.action_labels.' + k, f, vars);
    switch (action.type) {
      case 'click': return action.button === 'right' ? L('right_click', 'Right-click') : action.button === 'middle' ? L('middle_click', 'Middle-click') : L('click', 'Click');
      case 'double_click': return L('double_click', 'Double-click');
      case 'right_click': return L('right_click', 'Right-click');
      case 'move': return L('move', 'Move pointer');
      case 'drag': return L('drag', 'Drag');
      case 'scroll': return action.dy > 0 ? L('scroll_down', 'Scroll down') : L('scroll_up', 'Scroll up');
      case 'type': return L('type', 'Type text');
      case 'key': return action.keys ? L('key', 'Press {keys}', { keys: action.keys }) : L('key_default', 'Press key');
      case 'click_mark': return action.mark ? L('click_mark', 'Click mark {mark}', { mark: action.mark }) : L('click_mark_default', 'Click mark');
      case 'click_text': return L('click_text', 'Click text');
      case 'click_grid': return action.cell ? L('click_grid', 'Click grid {cell}', { cell: action.cell }) : L('click_grid_default', 'Click grid cell');
      case 'click_subgrid': return action.cell ? L('click_subgrid', 'Click sub-cell {cell}', { cell: action.cell }) : L('click_subgrid_default', 'Click sub-cell');
      case 'cancel': return L('cancel', 'Cancel');
      case 'bash': return L('bash', 'Run shell command');
      case 'duck': return L('duck', 'Duck');
      case 'quit': return L('quit', 'Quit Kestrel');
      case 'clear_overlay': return L('clear_overlay', 'Clear drawings');
      case 'mouse_code': return L('mouse_code', 'Draw with mouse code');
      case 'whiteboard': return L('whiteboard', 'Whiteboard');
      case 'whiteboard_close': return L('whiteboard_close', 'Close whiteboard');
      case 'open': return L('open', 'Open');
      case 'wait': return L('wait', 'Wait');
      case 'handoff': return L('handoff', 'Hand off to you');
      case 'ask_user': return L('ask_user', 'Ask you');
      case 'done': return L('done', 'Done');
      default: return action.type || L('step', 'Step');
    }
  }

  function startSessionUI(d) {
    ui.sessionActive = true;
    ui.autoExpanded = false;
    ui.lastSnippet = '';
    ui.whiteboardUsed = false;
    setExpanded(false, { noFocus: true });
    ui.demo = !!d.demo;
    ui.goal = d.goal || '';
    ui.maxSteps = d.maxSteps || 40;
    ui.step = 0;
    ui.paused = false;
    ui.gate = null;
    ui.questionOpen = false;
    ui.stepEls = {};
    cancelRecording();
    hideComposerError();
    gateSlot.innerHTML = '';
    stepsEl.innerHTML = '';
    $('stepsWrap').classList.remove('collapsed');
    $('btnStepsToggle').textContent = 'Hide';
    $('goalText').textContent = ui.goal;
    $('goalText').title = ui.goal;
    $('demoNote').hidden = !ui.demo;
    $('vfTagText').textContent = ui.demo ? T('session.demo', 'Demo') : T('session.live', 'Live');
    $('vfEmpty').style.display = 'grid';
    const img = $('frameImg');
    img.classList.remove('has');
    img.removeAttribute('src');
    $('vfStep').textContent = '01';
    $('stepCounter').textContent = `0 / ${ui.maxSteps}`;
    $('windowTitle').textContent = '—';
    $('windowTitle').title = '';
    $('nowLabel').textContent = 'Looking';
    $('btnPause').hidden = ui.demo;
    updatePauseButton(false);
    setThought(ui.demo ? T('session.thought_start_demo', 'Opening the walkthrough — watch the cursor.') : T('session.thought_start_real', 'One moment — looking at your screen.'), false);
    setView('session');
    setTopStatus('thinking', ui.demo ? T('status.demo_starting', 'Demo · starting') : T('status.starting', 'Starting'));
    focusConsoleTop();
  }

  function focusConsoleTop() { /* visual only: main focuses the window when needed */ }

  function applyStatus(d) {
    if (d.maxSteps) ui.maxSteps = d.maxSteps;
    if (typeof d.step === 'number') ui.step = d.step;
    $('stepCounter').textContent = `${ui.step} / ${ui.maxSteps}`;
    $('vfStep').textContent = pad2(ui.step || 1);
    if (typeof d.paused === 'boolean') updatePauseButton(d.paused);
    updateDockMeta();
    if (!d.status) return;
    const nowMap = {
      thinking: ['looking', 'Looking'], acting: ['acting', 'Acting'], handoff: ['handoff', 'Waiting for you'],
      review: ['review', 'Needs your call'], input: ['input', 'Your input'], done: ['done', 'Finished'],
      error: ['error', 'Needs attention'], idle: ['idle', 'Ready'],
      limit: ['limit', 'Step limit reached'], compacting: ['compacting', 'Compacting session…']
    };
    if (nowMap[d.status]) $('nowLabel').textContent = T('session.now_' + nowMap[d.status][0], nowMap[d.status][1]);
    if (d.status === 'idle' && ui.gate && ['stopped', 'done', 'error'].includes(ui.gate.kind)) {
      ui.status = 'idle';
      updateComposer();
      return;
    }
    if (d.status === 'handoff') {
      ui.status = 'handoff'; app.dataset.status = 'handoff';
      updateComposer();
      return;
    }
    if (d.status === 'limit' || d.status === 'compacting') {
      ui.status = d.status; app.dataset.status = d.status;
      updateComposer();
    }
    setTopStatus(d.status, d.note);
  }

  function applyFrame(d) {
    if (!d.image) return;
    const img = $('frameImg');
    img.src = d.image;
    img.classList.add('has');
    $('vfEmpty').style.display = 'none';
    $('vfStep').textContent = pad2(d.step || ui.step || 1);
    const title = d.title || T('session.no_window_title', 'No active window title');
    $('windowTitle').textContent = title;
    $('windowTitle').title = title;
  }

  function appendStep(d) {
    const step = d.step || (ui.step + 1);
    let el = ui.stepEls[step];
    if (el) el.remove();
    el = document.createElement('div');
    el.className = 'step active';
    el.dataset.step = step;
    const friendly = friendlyText(d.say, d.thought, d.label);
    const label = d.error ? T('session.step_retrying', 'Retrying') : (friendly || actionLabel(d.action));
    const sum = d.error ? T('session.step_parse_sum', 'Reply wasn’t valid JSON') : T('session.step_working', 'Working…');
    el.innerHTML = `<span class="step-ico"><span class="spin"></span></span><span class="step-label">${esc(label)}</span><span class="step-sum">${esc(sum)}</span>`;
    stepsEl.appendChild(el);
    ui.stepEls[step] = el;
    stepsEl.scrollTop = stepsEl.scrollHeight;
    $('stepCounter').textContent = `${step} / ${ui.maxSteps}`;
    $('vfStep').textContent = pad2(step);
    const thought = friendlyText(d.say, d.thought);
    if (thought) setThought(thought);
    updateDockMeta();
  }

  function completeStep(d) {
    const step = d.step || ui.step;
    let el = ui.stepEls[step];
    if (!el) {
      el = document.createElement('div');
      el.className = 'step';
      el.dataset.step = step;
      el.innerHTML = `<span class="step-ico"></span><span class="step-label">${esc(T('session.action_labels.step', 'Step'))} ${step}</span><span class="step-sum"></span>`;
      stepsEl.appendChild(el);
      ui.stepEls[step] = el;
    }
    el.classList.remove('active');
    el.classList.add(d.ok ? 'ok' : 'fail');
    const ico = el.querySelector('.step-ico');
    if (ico) ico.innerHTML = d.ok ? I.check : I.x;
    const labelEl = el.querySelector('.step-label');
    const sum = el.querySelector('.step-sum');
    if (sum) {
      const text = friendlyText(d.friendly, d.summary);
      const same = labelEl && text === (labelEl.textContent || '').trim();
      sum.textContent = same ? '' : text;
      sum.title = same ? '' : text;
    }
    stepsEl.scrollTop = stepsEl.scrollHeight;
  }

  function freezeActiveStep(kind) {
    const actives = stepsEl.querySelectorAll('.step.active');
    if (!actives.length) return;
    const el = actives[actives.length - 1];
    el.classList.remove('active');
    const ico = el.querySelector('.step-ico');
    const sum = el.querySelector('.step-sum');
    if (kind === 'hold') {
      el.classList.add('hold');
      if (ico) ico.innerHTML = I.lock;
      if (sum) sum.textContent = T('session.step_waiting', 'Waiting for you');
    } else if (kind === 'paused') {
      el.classList.add('hold');
      if (ico) ico.innerHTML = I.pause;
      if (sum) sum.textContent = T('session.step_paused', 'Paused');
    } else if (kind === 'review') {
      el.classList.add('hold');
      if (ico) ico.innerHTML = I.shield;
      if (sum) sum.textContent = T('session.step_review', 'Waiting for your call');
    } else if (kind === 'limit') {
      g = {
        icon: I.refresh,
        kicker: G('kicker', 'Step limit reached'),
        title: G('title', 'We reached the step limit.'),
        reason: G('reason', 'I can summarize everything we’ve done so far, keep the system prompt intact, and continue from where I left off.'),
        evidence: '',
        actions: `<button class="btn tone" data-gate-act="continue-limit">${esc(G('button_continue', 'Continue from where you left off'))}</button><button class="btn" data-gate-act="stop">${esc(G('button_stop', 'Stop task'))}</button>`,
        note: G('note', 'Only session context is compacted — user messages, tool calls, tool results and thinking. The system prompt stays untouched.')
      };
    } else if (kind === 'compacting') {
      const done = !!(d && d.done);
      g = done ? {
        icon: I.checkCircle,
        kicker: G('kicker_done', 'Session compacted'),
        title: G('title_done', 'Picked up where I left off.'),
        reason: G('reason_done', 'The session was summarized and Kestrel is continuing the task.'),
        evidence: d.summary ? `<div class="gate-evidence" style="white-space:pre-wrap;line-height:1.5;max-height:120px;overflow:auto">${esc(String(d.summary).slice(0, 500))}</div>` : '',
        actions: '',
        note: ''
      } : {
        icon: I.refresh,
        kicker: G('kicker', 'Compacting session'),
        title: G('title', 'Summarizing everything so far…'),
        reason: G('reason', 'Reading our messages, tool calls, results and thinking — then I’ll continue exactly where I left off.'),
        evidence: `<div class="compact-stage"><div class="compact-orbit"><span></span><span></span><span></span></div><div class="compact-lines"><i></i><i></i><i></i><i></i></div><div class="compact-bar"><i></i></div></div>`,
        actions: '',
        note: G('note', 'The system prompt is not compacted — only the session context.')
      };
    } else if (kind === 'done') {
      el.classList.add('ok');
      if (ico) ico.innerHTML = I.check;
      if (sum) sum.textContent = T('session.step_done', 'Done');
    } else if (kind === 'fail') {
      el.classList.add('fail');
      if (ico) ico.innerHTML = I.x;
      if (sum) sum.textContent = T('session.step_stopped', 'Stopped');
    } else if (kind === 'stopped') {
      el.classList.add('hold');
      if (ico) ico.innerHTML = I.pause;
      if (sum) sum.textContent = T('session.step_stopped', 'Stopped');
    }
  }
  function markActiveStepsDone() {
    stepsEl.querySelectorAll('.step.active').forEach((el) => {
      el.classList.remove('active');
      el.classList.add('ok');
      const ico = el.querySelector('.step-ico'); if (ico) ico.innerHTML = I.check;
      const sum = el.querySelector('.step-sum'); if (sum) sum.textContent = T('session.step_done', 'Done');
    });
  }

  function updatePauseButton(paused) {
    ui.paused = !!paused;
    const btn = $('btnPause');
    const ico = $('icoPause');
    if (!btn || !ico) return;
    if (paused) {
      ico.outerHTML = I.play.replace('<svg ', '<svg id="icoPause" ');
      btn.title = T('session.resume', 'Resume');
      btn.classList.add('paused');
    } else {
      ico.outerHTML = I.pause.replace('<svg ', '<svg id="icoPause" ');
      btn.title = T('session.pause', 'Pause');
      btn.classList.remove('paused');
    }
  }

  /* --------------------------------- gates --------------------------------- */
  function gateIcons(kind) {
    switch (kind) {
      case 'review': return I.shield;
      case 'question': return I.chat;
      case 'paused': return I.pause;
      case 'limit': return I.refresh;
      case 'compacting': return I.refresh;
      case 'done': return I.checkCircle;
      case 'error': return I.alert;
      case 'stopped': return I.square;
      default: return I.lock;
    }
  }

  function evidenceHtml(ev) {
    return ev ? `<div class="gate-evidence">${esc(ev)}</div>` : '';
  }

  function handoffHtml(d) {
    const phase = d.phase || 'awaiting';
    const S = (k, f, v) => T('gates.handoff.' + k, f, v);
    const label = d.label || S('default_label', 'Needs you');
    if (phase === 'human') {
      return {
        icon: I.lock,
        kicker: S('kicker', 'Your turn · {label}', { label }),
        title: S('title_human', 'Take your time — it’s yours.'),
        reason: S('reason_human', 'Complete this step yourself. Kestrel is suspended and won’t follow instructions until you say you’re finished.'),
        evidence: evidenceHtml(d.evidence),
        actions: `<button class="btn tone" data-gate-act="resume">${esc(S('button_resume', 'I’ve finished — resume'))}</button><button class="btn" data-gate-act="end">${esc(S('button_end', 'End task'))}</button>`,
        note: ui.demo ? S('note_demo', 'In the demo, click “Place Order” in the mock store to finish this step.') : S('note_human', 'If the screen is still private when you resume, Kestrel will check again and stay put.')
      };
    }
    const recheck = !!d.recheck;
    return {
      icon: I.lock,
      kicker: recheck ? S('kicker_recheck', 'Still your turn · {label}', { label }) : S('kicker', 'Your turn · {label}', { label }),
      title: recheck ? S('title_recheck', 'The sensitive screen is still up.') : S('title', 'I’ve stopped here.'),
      reason: d.reason || S('default_reason', 'This step needs a human.'),
      evidence: evidenceHtml(d.evidence),
      actions: `<button class="btn tone" data-gate-act="takeover">${esc(S('button_takeover', 'Take over & finish this step'))}</button><button class="btn" data-gate-act="end">${esc(S('button_end', 'End task'))}</button>`,
      note: S('note_awaiting', 'Kestrel will not act on this screen again until you’ve taken over and confirmed it’s finished.')
    };
  }

  function gateHtml(kind, d) {
    const G = (k, f, v) => T('gates.' + kind + '.' + k, f, v);
    let g;
    if (kind === 'handoff') {
      g = handoffHtml(d);
    } else if (kind === 'review') {
      g = {
        icon: I.shield,
        kicker: G('kicker', 'Your call · {label}', { label: d.label || G('default_label', 'Review') }),
        title: G('title', 'May I go ahead?'),
        reason: d.reason || G('default_reason', 'This action needs your approval.'),
        evidence: evidenceHtml(d.evidence),
        actions: `<button class="btn tone" data-gate-act="review-yes">${esc(G('button_confirm', 'Confirm — go ahead'))}</button><button class="btn" data-gate-act="review-no">${esc(G('button_skip', 'Skip this'))}</button>`,
        note: G('note', 'Only you can approve this, right here on your desktop.')
      };
    } else if (kind === 'question') {
      g = {
        icon: I.chat,
        kicker: G('kicker', 'Kestrel asked'),
        title: d.text || G('default_question', 'What should I do?'),
        reason: G('reason', 'Type your answer below — Kestrel is waiting for it.'),
        evidence: '',
        actions: `<button class="btn quiet" data-gate-act="stop">${esc(G('button_end', 'End task'))}</button>`,
        note: ''
      };
    } else if (kind === 'paused') {
      g = {
        icon: I.pause,
        kicker: G('kicker', 'Paused'),
        title: G('title', 'Your turn — take your time.'),
        reason: d.reason || G('default_reason', 'Kestrel stepped back. Resume whenever you’re ready.'),
        evidence: '',
        actions: `<button class="btn tone" data-gate-act="resume-pause">${esc(G('button_resume', 'Resume'))}</button><button class="btn" data-gate-act="stop">${esc(G('button_stop', 'Stop task'))}</button>`,
        note: G('note_steer', 'Moving the mouse pauses Kestrel automatically. Type guidance below and press Enter to steer before resuming.')
      };
    } else if (kind === 'done') {
      const evKey = d.step === 1 ? (ui.demo ? 'evidence_demo_one' : 'evidence_one') : (ui.demo ? 'evidence_demo' : 'evidence');
      const evFallback = d.step === 1 ? '{step} step · session complete' : '{step} steps · session complete';
      g = {
        icon: I.checkCircle,
        kicker: G('kicker', 'Completed'),
        title: G('title', 'Done.'),
        reason: d.summary || G('default_summary', 'Task complete.'),
        evidence: d.step ? `<div class="gate-evidence">${esc(G(evKey, evFallback, { step: d.step }))}</div>` : '',
        actions: `<button class="btn tone" data-gate-act="new-task">${esc(G('button_new', 'New task'))}</button>${ui.demo ? '' : `<button class="btn" data-gate-act="demo">${esc(G('button_demo', 'Watch the demo'))}</button>`}`,
        note: ''
      };
    } else if (kind === 'error') {
      g = {
        icon: I.alert,
        kicker: G('kicker', 'Something went wrong'),
        title: G('title', 'I couldn’t finish that.'),
        reason: d.message || G('default_message', 'An unexpected error occurred.'),
        evidence: d.hint ? `<div class="gate-evidence" style="white-space:normal;line-height:1.45">${esc(d.hint)}</div>` : '',
        actions: `<button class="btn tone" data-gate-act="settings">${esc(G('button_settings', 'Open settings'))}</button><button class="btn" data-gate-act="new-task">${esc(G('button_new', 'New task'))}</button>`,
        note: ''
      };
    } else {
      g = {
        icon: I.square,
        kicker: G('kicker', 'Stopped'),
        title: G('title', 'Stopped cleanly.'),
        reason: G('reason', 'Kestrel isn’t doing anything else until you give a new instruction.'),
        evidence: '',
        actions: `<button class="btn tone" data-gate-act="new-task">${esc(G('button_new', 'New task'))}</button>${ui.demo ? '' : `<button class="btn" data-gate-act="demo">${esc(G('button_demo', 'Watch the demo'))}</button>`}`,
        note: ''
      };
    }
    return `<div class="gate" data-kind="${kind}" role="group" aria-label="${esc(g.kicker)}">
      <div class="gate-icon">${g.icon}</div>
      <div class="gate-body">
        <div class="gate-kicker">${esc(g.kicker)}</div>
        <div class="gate-title">${esc(g.title)}</div>
        <div class="gate-reason">${esc(g.reason)}</div>
        ${g.evidence || ''}
        ${g.actions ? `<div class="gate-actions">${g.actions}</div>` : ''}
        ${g.note ? `<div class="gate-note">${I.lock}${esc(g.note)}</div>` : ''}
        <div class="gate-flash"></div>
      </div>
    </div>`;
  }

  function showGate(kind, data) {
    ui.gate = { kind, ...(data || {}) };
    gateSlot.innerHTML = gateHtml(kind, data || {});
    requestResize();
  }
  function clearGate() {
    ui.gate = null;
    gateSlot.innerHTML = '';
    requestResize();
  }
  function gateFlash(msg) {
    const g = gateSlot.querySelector('.gate');
    const input = inputShell;
    if (input) {
      input.classList.remove('shake'); void input.offsetWidth; input.classList.add('shake');
      setTimeout(() => input.classList.remove('shake'), 500);
    }
    if (!g) return;
    g.classList.remove('shake'); void g.offsetWidth; g.classList.add('shake');
    const f = g.querySelector('.gate-flash');
    if (f) f.textContent = msg;
    clearTimeout(ui.gateFlashTimer);
    ui.gateFlashTimer = setTimeout(() => {
      const f2 = gateSlot.querySelector('.gate-flash');
      if (f2) f2.textContent = '';
    }, 3600);
  }

  function gateClick(e) {
    const btn = e.target.closest('[data-gate-act]');
    if (!btn) return;
    const act = btn.dataset.gateAct;
    if (ui.testAnim) { handleTestGateAct(act); return; }
    if (act === 'takeover' || act === 'resume' || act === 'end') {
      disableGateButtons();
      api.handoffDecision(act);
    } else if (act === 'review-yes') {
      disableGateButtons(); api.reviewDecision(true);
    } else if (act === 'review-no') {
      disableGateButtons(); api.reviewDecision(false);
    } else if (act === 'stop') {
      api.stop();
    } else if (act === 'resume-pause') {
      api.togglePause();
    } else if (act === 'continue-limit') {
      if (ui.testAnim) { handleTestGateAct(act); return; }
      disableGateButtons();
      clearGate();
      ui.status = 'compacting';
      app.dataset.status = 'compacting';
      enterCompactingUI({ percent: 0, stage: 'Preparing session context', detail: 'Starting compaction…' });
      setTopStatus('thinking', T('status.compacting', 'Compacting session…'));
      setThought(T('session.thought_compacting', 'Summarizing our progress so I can continue…'), false);
      updateComposer();
      try { api.continueLimit(); } catch { /* ignore */ }
    } else if (act === 'new-task') {
      goWelcome();
    } else if (act === 'settings') {
      openSettings();
    } else if (act === 'demo') {
      startDemo();
    }
  }
  function disableGateButtons() {
    gateSlot.querySelectorAll('button').forEach((b) => { b.disabled = true; });
  }

  function goWelcome() {
    clearTimeout(ui.compactCloseTimer);
    ui.sessionActive = false;
    ui.gate = null;
    ui.questionOpen = false;
    ui.demo = false;
    ui.whiteboardUsed = false;
    ui.status = 'idle';
    gateSlot.innerHTML = '';
    stepsEl.innerHTML = '';
    ui.stepEls = {};
    setTopStatus('idle', T('status.ready', 'Ready'));
    setView('welcome');
    ui.lastSnippet = '';
    ui.autoExpanded = false;
    setExpanded(true);
    prompt.value = '';
    autoGrow();
    updateComposer();
    updateProviderMeta();
    updateDockMeta();
    setTimeout(() => { try { prompt.focus(); } catch { /* ignore */ } }, 120);
  }

  /* ------------------------------ session events ---------------------------- */
  function onSession(event, d) {
    if (ui.compactMode && ['stopped', 'error', 'handoff', 'review', 'question', 'paused', 'limit', 'done'].includes(event)) {
      clearTimeout(ui.compactCloseTimer);
      finishCompacting({ expand: true });
    }
    switch (event) {
      case 'start':
        startSessionUI(d);
        break;
      case 'status':
        applyStatus(d);
        break;
      case 'frame':
        applyFrame(d);
        break;
      case 'plan': {
        const step = d.step || ui.step;
        if (d.action && (d.action.type === 'whiteboard' || d.action.type === 'whiteboard_close')) ui.whiteboardUsed = true;
        $('nowLabel').textContent = d.error ? T('session.now_retrying', 'Retrying') : T('session.now_planning', 'Planning');
        appendStep(d);
        if (d.say || d.thought) setThought(friendlyText(d.say, d.thought) || d.thought);
        else if (d.error) setThought(T('session.thought_parse_error', 'That reply didn’t parse — asking again.'));
        break;
      }
      case 'result':
        completeStep(d);
        break;
      case 'handoff': {
        cancelRecording();
        freezeActiveStep('hold');
        showGate('handoff', d);
        ui.autoExpanded = true;
        setExpanded(true);
        const phase = d.phase || 'awaiting';
        if (phase === 'human') {
          setTopStatus('handoff', ui.demo ? T('status.demo_your_turn', 'Demo · your turn') : T('status.take_over_hint', 'Your turn — take your time'));
          setThought(T('session.thought_handoff_human', 'It’s yours now. Press “I’ve finished — resume” when it’s done.'));
        } else {
          setTopStatus('handoff', d.recheck ? T('status.still_your_turn', 'Still your turn') : T('status.handoff', 'Your turn'));
          setThought(d.reason || T('gates.handoff.title', 'I’ve stopped here.'));
          $('nowLabel').textContent = T('session.now_handoff', 'Waiting for you');
        }
        updateComposer();
        break;
      }
      case 'review':
        cancelRecording();
        freezeActiveStep('review');
        showGate('review', d);
        ui.autoExpanded = true;
        setExpanded(true);
        setTopStatus('review', T('status.review', 'Needs your call'));
        setThought(d.reason || T('session.thought_review', 'I need your go-ahead.'));
        updateComposer();
        break;
      case 'question':
        ui.questionOpen = true;
        freezeActiveStep('hold');
        showGate('question', d);
        ui.autoExpanded = true;
        setExpanded(true);
        setTopStatus('input', T('status.input', 'Waiting for your answer'));
        setThought(d.text || T('session.thought_question', 'Kestrel has a question for you.'));
        updateComposer();
        setTimeout(() => { try { prompt.focus(); } catch { /* ignore */ } }, 120);
        break;
      case 'resolved':
        // Ignore a late resolve after the final Done/error gate is already shown.
        if (ui.gate && ['done', 'error', 'stopped'].includes(ui.gate.kind)) break;
        ui.questionOpen = false;
        clearGate();
        if (ui.autoExpanded) { ui.autoExpanded = false; setExpanded(false); }
        if (['handoff', 'review', 'input'].includes(ui.status)) setTopStatus('thinking', T('status.picking_up', 'Picking it back up'));
        updateDockMeta();
        updateComposer();
        break;
      case 'limit': {
        ui.status = 'limit';
        app.dataset.status = 'limit';
        freezeActiveStep('hold');
        showGate('limit', d);
        ui.autoExpanded = true;
        setExpanded(true);
        setTopStatus('paused', T('status.limit', 'Step limit reached'));
        setThought(T('session.thought_limit', 'We reached the step limit. Continue from where we left off?'), false);
        ui.questionOpen = false;
        updateComposer();
        break;
      }
      case 'compacting': {
        ui.status = 'compacting';
        app.dataset.status = 'compacting';
        if (ui.compactMode) renderCompactProgress({ percent: 4, stage: 'Reading messages and tool calls', detail: 'Preparing session context…' });
        else enterCompactingUI({ percent: 4, stage: 'Reading messages and tool calls', detail: 'Preparing session context…' });
        setThought(T('session.thought_compacting', 'Summarizing our progress so I can continue…'), false);
        setTopStatus('thinking', T('status.compacting', 'Compacting session…'));
        updateComposer();
        break;
      }
      case 'compact_progress': {
        if (!ui.compactMode) enterCompactingUI(d || {});
        else renderCompactProgress(d || {});
        break;
      }
      case 'compacted': {
        ui.step = 0;
        if (d && d.maxSteps) ui.maxSteps = d.maxSteps;
        $('stepCounter').textContent = `0 / ${ui.maxSteps}`;
        clearGate();
        if (!ui.compactMode) enterCompactingUI({ percent: 100, done: true, summary: d && d.summary, messages: 23 });
        renderCompactProgress({ percent: 100, done: true, summary: d && d.summary, messages: 23 });
        setThought(T('session.thought_compacted', 'Picked up where I left off.'), false);
        clearTimeout(ui.compactCloseTimer);
        ui.compactCloseTimer = setTimeout(() => {
          ui.status = 'thinking';
          app.dataset.status = 'thinking';
          setTopStatus('thinking', T('status.picking_up', 'Picking it back up'));
          finishCompacting({ expand: !!ui.testAnim });
          updateComposer();
        }, 1050);
        break;
      }
      case 'done': {
        markActiveStepsDone();
        showGate('done', d);
        if (ui.whiteboardUsed) {
          ui.autoExpanded = false;
          if (ui.expanded) setExpanded(false, { noFocus: true });
        } else {
          ui.autoExpanded = true;
          setExpanded(true);
        }
        setTopStatus('done', ui.demo ? T('status.demo_complete', 'Demo complete') : T('status.done', 'Done'));
        setThought(d.summary || T('gates.done.default_summary', 'Task complete.'));
        ui.questionOpen = false;
        updateComposer();
        break;
      }
      case 'error': {
        freezeActiveStep('fail');
        showGate('error', d);
        ui.autoExpanded = true;
        setExpanded(true);
        setTopStatus('error', T('status.error', 'Needs attention'));
        setThought(d.message || T('gates.error.default_message', 'An unexpected error occurred.'));
        ui.questionOpen = false;
        updateComposer();
        break;
      }
      case 'stopped':
        freezeActiveStep('stopped');
        showGate('stopped', {});
        ui.autoExpanded = true;
        setExpanded(true);
        setTopStatus('idle', T('status.stopped', 'Stopped'));
        setThought(T('session.thought_stopped', 'Stopped. Nothing else will happen until you give a new instruction.'));
        ui.questionOpen = false;
        updateComposer();
        break;
      case 'paused':
        freezeActiveStep('paused');
        showGate('paused', { reason: d.reason === 'physical' ? T('overlay.paused_physical', 'You moved the mouse. Your turn.') : T('overlay.paused_user', 'Take your time.') });
        ui.autoExpanded = true;
        setExpanded(true);
        setTopStatus('paused', T('status.paused', 'Paused — your turn'));
        setThought(T('session.thought_paused', 'Paused — take your time.'));
        updatePauseButton(true);
        updateComposer();
        break;
      case 'steer':
        if (d && d.text) setThought(T('session.thought_steer', 'Steering: {text}', { text: d.text }), false);
        break;
      case 'resumed':
        if (ui.gate && ui.gate.kind === 'paused') clearGate();
        if (ui.autoExpanded) { ui.autoExpanded = false; setExpanded(false); }
        updatePauseButton(false);
        if (!ui.gate) {
          setTopStatus('thinking', T('status.picking_up', 'Picking it back up'));
          setThought(T('session.thought_resumed', 'Picking it back up…'));
        }
        break;
      default:
        break;
    }
  }

  /* -------------------------------- audio out ------------------------------- */
  function stopLocalAudio() {
    if (ui.audioEl) {
      try { ui.audioEl.pause(); ui.audioEl.src = ''; } catch { /* ignore */ }
      ui.audioEl = null;
    }
    try { window.speechSynthesis?.cancel(); } catch { /* ignore */ }
  }
  function onAudio(event, d) {
    if (!ui.cfg || !ui.cfg.voice.speak) return;
    if (event === 'play' && d.dataUrl) {
      stopLocalAudio();
      try {
        const a = new Audio(d.dataUrl);
        ui.audioEl = a;
        a.onended = () => { if (ui.audioEl === a) ui.audioEl = null; };
        a.play().catch(() => {});
      } catch { /* ignore */ }
    } else if (event === 'stop') {
      stopLocalAudio();
    } else if (event === 'fallback' && d.text) {
      stopLocalAudio();
      if (!('speechSynthesis' in window)) return;
      try {
        const u = new SpeechSynthesisUtterance(String(d.text));
        u.lang = 'en-US'; u.rate = 1.04; u.pitch = 1;
        const voices = window.speechSynthesis.getVoices?.() || [];
        const pick = voices.find((v) => /en-US/i.test(v.lang) && /natural|google|samantha|female/i.test(v.name)) || voices.find((v) => /en/i.test(v.lang));
        if (pick) u.voice = pick;
        window.speechSynthesis.speak(u);
      } catch { /* ignore */ }
    }
  }

  /* -------------------------------- recording -------------------------------- */
const WAVE_BARS = 22;
let wavePhase = 0;
let idleWaveTimer = null;

function initWave() {
  const wave = $('wave');
  wave.innerHTML = '';
  for (let i = 0; i < WAVE_BARS; i++) {
    const s = document.createElement('span');
    s.style.height = '4px';
    wave.appendChild(s);
  }
}
function setVoiceRow(mode) {
  if (mode === 'off') { voiceRow.hidden = true; return; }
  voiceRow.hidden = false;
  if (mode === 'recording') {
    $('voiceTitle').textContent = T('composer.voice_listening', 'Listening…');
    $('voiceSub').textContent = T('composer.voice_listening_sub', 'Tap the mic again when you’re done');
    $('voiceTime').textContent = '0:00';
    $('voiceCancel').textContent = T('composer.voice_cancel', 'Cancel');
    $('voiceCancel').style.display = '';
  } else if (mode === 'transcribing') {
    $('voiceTitle').textContent = T('composer.voice_transcribing', 'Transcribing…');
    $('voiceSub').textContent = T('composer.voice_transcribing_sub', 'Turning your voice into a task');
    $('voiceTime').textContent = '';
    $('voiceCancel').style.display = 'none';
  }
}
function paintWave(level) {
  const bars = Array.from($('wave').children);
  wavePhase += 0.55;
  const lv = Math.min(1, Math.max(0, Number.isFinite(level) ? level : 0.15));
  for (let i = 0; i < bars.length; i++) {
    const shape = 0.45 + 0.55 * Math.abs(Math.sin(wavePhase + i * 0.62) * Math.cos(wavePhase * 0.43 + i * 0.27));
    const h = 4 + lv * 17 * shape + 1.5 * Math.abs(Math.sin(wavePhase * 1.7 + i));
    bars[i].style.height = Math.round(Math.min(24, h)) + 'px';
  }
}
function resetWave() {
  const bars = $('wave')?.children || [];
  for (const b of bars) b.style.height = '4px';
}
function startIdleWave() {
  if (idleWaveTimer) return;
  idleWaveTimer = setInterval(() => paintWave(0.22), 110);
}
function stopIdleWave() {
  clearInterval(idleWaveTimer);
  idleWaveTimer = null;
  resetWave();
}
function recTimerTick() {
  const sec = Math.floor((Date.now() - ui.recStart) / 1000);
  $('voiceTime').textContent = Math.floor(sec / 60) + ':' + pad2(sec % 60);
}
function onVoiceLevel(level) {
  const l = Number(level);
  if (Number.isFinite(l)) paintWave(l);
}

async function startRecording() {
  if (ui.recording || ui.transcribing) return;
  hideComposerError();
  let res;
  try { res = await api.startRecording(); } catch (err) { res = { ok: false, error: err?.message || String(err) }; }
  if (!res || !res.ok) {
    showComposerError(joinError(res, T('composer.error_mic_start', 'Could not start the microphone')));
    return;
  }
  ui.recording = true;
  ui.recCancelled = false;
  ui.recStart = Date.now();
  $('btnMic').classList.add('recording');
  setVoiceRow('recording');
  startIdleWave();
  clearInterval(ui.recTimer);
  ui.recTimer = setInterval(recTimerTick, 250);
  requestResize();
  updateComposer();
}

async function stopRecording() {
  if (!ui.recording) return;
  ui.recording = false;
  $('btnMic').classList.remove('recording');
  clearInterval(ui.recTimer); ui.recTimer = null;
  stopIdleWave();
  setVoiceRow('transcribing');
  ui.transcribing = true;
  updateComposer();
  let res;
  try { res = await api.stopRecording(); } catch (err) { res = { ok: false, error: err?.message || String(err) }; }
  if (ui.recCancelled) {
    ui.transcribing = false;
    setVoiceRow('off');
    requestResize();
    updateComposer();
    return;
  }
  ui.transcribing = false;
  setVoiceRow('off');
  requestResize();
  if (!res || !res.ok) {
    showComposerError(joinError(res, T('composer.error_transcription', 'Transcription failed: {error}', { error: res?.error || '' })));
    updateComposer();
    return;
  }
  const text = String(res.text || '').trim();
  if (!text) {
    showComposerError(T('composer.error_no_words', 'I didn’t catch any words — try again?'));
    updateComposer();
    return;
  }
  prompt.value = text;
  autoGrow();
  updateComposer();
  if (ui.view === 'settings') await closeSettings();
  if (['input', 'idle', 'done', 'error'].includes(ui.status) || ui.view === 'welcome') {
    await submitPrompt();
  } else {
    try { prompt.focus(); } catch { /* ignore */ }
  }
}

async function cancelRecording() {
  if (!ui.recording && !ui.transcribing) return;
  ui.recCancelled = true;
  ui.recording = false;
  ui.transcribing = false;
  $('btnMic').classList.remove('recording');
  clearInterval(ui.recTimer); ui.recTimer = null;
  stopIdleWave();
  try { await api.cancelRecording(); } catch { /* ignore */ }
  setVoiceRow('off');
  requestResize();
  updateComposer();
}

/* -------------------------------- composer -------------------------------- */
  async function submitPrompt() {
    const text = prompt.value.trim();
    if (!text) return;
    hideComposerError();
    if (ui.view === 'settings') await closeSettings();
    if (ui.status === 'handoff' || ui.status === 'review') {
      gateFlash(T('gates.handoff.flash_blocked', 'This part is yours. Take over above, then tell Kestrel when it’s finished.'));
      return;
    }
    if (ui.status === 'paused') {
      prompt.value = '';
      autoGrow();
      updateComposer();
      let res = { ok: false };
      try { res = await api.steerSession(text); } catch { /* ignore */ }
      if (!res || !res.ok) {
        prompt.value = text;
        autoGrow();
        gateFlash(T('gates.paused.steer_failed', 'Couldn’t send that guidance — try Resume, or pause again.'));
        updateComposer();
      }
      return;
    }
    if (ui.status === 'thinking' || ui.status === 'acting') {
      gateFlash(T('gates.blocked_working', 'Kestrel is still working. Press Stop first if you want to change direction.'));
      return;
    }
    if (ui.questionOpen) {
      prompt.value = '';
      autoGrow();
      updateComposer();
      await api.answerQuestion(text);
      return;
    }
    if (!providerReady()) {
      ui.lastPrompt = text;
      openSettings();
      const note = $('testResult');
      if (note) {
        note.hidden = false;
        note.className = 'test-result err';
        note.textContent = T('settings.model.test_connect_first', 'Connect a model first — paste an API key, or pick Ollama / LM Studio for a local model.');
      }
      return;
    }
    ui.lastPrompt = text;
    prompt.value = '';
    autoGrow();
    updateComposer();
    try { prompt.blur(); } catch { /* ignore */ }
    const res = await api.run(text);
    if (!res.ok) {
      prompt.value = text;
      autoGrow();
      showComposerError([res.error, res.hint].filter(Boolean).join(' — '));
      updateComposer();
    }
  }

  async function startDemo() {
    hideComposerError();
    if (ui.view === 'settings') await closeSettings();
    const res = await api.runDemo();
    if (!res.ok) showComposerError(res.error || T('composer.error_busy', 'Kestrel is already doing something. Stop it first.'));
  }

  /* -------------------------------- settings -------------------------------- */
  function openSettings(tab) {
    setExpanded(true, { noFocus: true });
    if (ui.view !== 'settings') {
      ui.settingsReturn = ['welcome', 'session'].includes(ui.view) ? ui.view : (ui.sessionActive ? 'session' : 'welcome');
    }
    if (tab) ui.tab = tab;
    setView('settings');
    setTopStatus(ui.status, T('status.settings', 'Settings'));
    syncTabButtons();
    renderSettingsTab();
    requestResize();
  }
  async function closeSettings() {
    setView(ui.sessionActive ? 'session' : 'welcome');
    if (ui.sessionActive && ui.status !== 'idle') {
      setTopStatus(ui.status);
    } else {
      setTopStatus('idle', T('status.ready', 'Ready'));
    }
    updateProviderMeta();
    requestResize();
    if (!ui.sessionActive) setTimeout(() => { try { prompt.focus(); } catch { /* ignore */ } }, 60);
  }
  function syncTabButtons() {
    document.querySelectorAll('#settingsTabs .tab-btn').forEach((b) => b.classList.toggle('on', b.dataset.tab === ui.tab));
  }
  function renderSettingsTab() {
    if (!ui.cfg) return;
    if (ui.tab === 'model') renderModelTab();
    else if (ui.tab === 'voice') renderVoiceTab();
    else if (ui.tab === 'behavior') renderBehaviorTab();
    else renderSafetyTab();
    requestResize();
  }

  async function saveConfig(patch) {
    try {
      const res = await api.saveConfig(patch);
      if (res && res.ok) { applyServerConfig(res.config); return true; }
    } catch { /* ignore */ }
    return false;
  }
  async function saveProviderFields(id, fields) {
    const res = await api.saveConfig({ providers: { [id]: fields } });
    if (res && res.ok) { applyServerConfig(res.config); updateProviderMeta(); }
    return res;
  }

  function refreshModelDatalist(extra) {
    const p = activeProv();
    const list = Array.from(new Set([...(p?.models || []), ...(extra || [])]));
    document.getElementById('modelOptions').innerHTML = list.map((m) => `<option value="${esc(m)}" label="${esc(prettyModelName(m))}"></option>`).join('');
    return list;
  }

  function warnNode(text, cls = 'err') {
    return `<div class="test-result ${cls}">${I.alert}<div>${esc(text)}</div></div>`;
  }

  /* ---- Model tab ---- */
  function keyFieldHtml(p, c) {
    const M = (k, f, v) => T('settings.model.' + k, f, v);
    if (!p.needsKey && !p.optionalKey) {
      return `<div class="s-field"><div class="s-label-row"><span class="s-label">${esc(M('api_key', 'API key'))}</span><span class="s-saved"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>${esc(M('key_local', 'Not needed — runs locally'))}</span></div></div>`;
    }
    const status = c.hasKey
      ? `<span class="s-saved ${c.keyFromEnv ? 'env' : ''}">${c.keyFromEnv ? esc(M('key_env', 'From ${env}', { env: p.keyEnv || 'env' })) : esc(M('key_saved', 'Saved · ••••{hint}', { hint: c.keyHint || '' }))}</span>`
      : `<span class="s-saved warn">${esc(p.needsKey ? M('no_key', 'No key yet') : M('optional', 'Optional'))}</span>`;
    const placeholder = c.hasKey
      ? M('key_placeholder_replace', 'Enter a new key to replace it')
      : (p.keyEnv ? M('key_placeholder_env', 'Paste a key, or set ${env}', { env: p.keyEnv }) : M('key_placeholder', 'Paste your API key'));
    return `<div class="s-field">
      <div class="s-label-row"><span class="s-label">${esc(p.optionalKey ? M('api_key_optional', 'API key (optional)') : M('api_key', 'API key'))}</span>${status}</div>
      <div class="s-row-input">
        <input class="s-input" id="keyInput" type="password" spellcheck="false" autocomplete="off" placeholder="${esc(placeholder)}">
        <button class="s-btn accent" id="btnSaveKey">${esc(M('save_key', 'Save key'))}</button>
        ${c.hasKey && !c.keyFromEnv ? `<button class="s-btn" id="btnClearKey">${esc(M('remove', 'Remove'))}</button>` : ''}
      </div>
      <div class="s-hint">${esc(p.optionalKey ? M('key_hint_optional', 'Only needed if your endpoint requires authentication.') : M('key_hint', 'Saved only on this device — encrypted with your system keyring when available.'))}</div>
    </div>`;
  }

  function renderModelTab() {
    const p = activeProv();
    if (!p) return;
    const M = (k, f, v) => T('settings.model.' + k, f, v);
    const c = activeCfg();
    const fetched = ui.fetchedModels[p.id] || [];
    const list = refreshModelDatalist(fetched);
    const options = list.map((m) => `<option value="${esc(m)}">${esc(prettyModelName(m))}</option>`).join('');
    const lede = M('lede', 'Bring your own model. Your key travels straight from this app to {provider} — no middleman, and never used for training.', { provider: p.label });
    const ledeHtml = esc(lede).replace(esc(p.label), `<b>${esc(p.label)}</b>`);
    tabBody.innerHTML = `
      <p class="set-lede">${ledeHtml}</p>
      <div class="provider-grid">
        ${ui.catalog.map((q) => `<button class="prov ${q.id === p.id ? 'on' : ''}" data-prov="${esc(q.id)}" title="${esc(q.hint || q.label)}"><span class="prov-mono">${esc(q.monogram)}</span><span class="prov-label">${esc(q.label)}</span>${q.local ? '<span class="prov-local"></span>' : ''}</button>`).join('')}
      </div>
      ${keyFieldHtml(p, c)}
      <div class="s-field">
        <div class="s-label-row"><span class="s-label">${esc(M('model', 'Model'))}</span><span class="s-label" id="modelCount">${list.length ? esc(M('model_count', '{count} suggested', { count: list.length })) : ''}</span></div>
        <div class="s-row-input">
          <input class="s-input" id="modelInput" list="modelOptions" spellcheck="false" autocomplete="off" placeholder="${esc(p.defaultModel || M('model_placeholder', 'Model id'))}" value="${esc(c.model || '')}">
          <button class="s-btn square" id="btnRefreshModels" title="${esc(M('refresh_models', 'Refresh model list'))}" aria-label="${esc(M('refresh_models', 'Refresh model list'))}">${I.refresh}</button>
        </div>
        ${list.length ? `<select class="s-select" id="modelPick" style="margin-top:8px"><option value="">${esc(fetched.length ? M('model_pick_found', 'Pick from {count} models found…', { count: list.length }) : M('model_pick_suggested', 'Pick a suggested model…'))}</option>${options}</select>` : ''}
        <div class="s-hint" id="modelFriendly"></div>
        <div class="s-hint">${esc(p.hint || '')}</div>
      </div>
      <div class="s-field">
        <div class="s-label-row"><span class="s-label">${esc(M('base_url', 'Base URL'))}</span><span class="s-label">${esc(p.local ? M('base_local', 'local') : (p.needsBase ? M('base_required', 'required') : M('base_optional', 'optional')))}</span></div>
        <input class="s-input" id="baseInput" spellcheck="false" autocomplete="off" placeholder="${esc(p.basePlaceholder || p.baseUrl || 'https://api.example.com/v1')}" value="${esc(c.baseUrl || '')}">
        <div class="s-hint">${esc(p.needsBase ? M('base_hint_required', 'Required for this provider. Point it at your endpoint.') : M('base_hint_default', 'Leave blank to use the default endpoint.'))}</div>
      </div>
      <div class="test-row">
        <button class="s-btn" id="btnTest">${I.plug} ${esc(M('test_connection', 'Test connection'))}</button>
        <span class="s-label">${esc(p.local ? M('test_local', 'Runs on your machine — nothing leaves the device') : M('test_saved', 'Key stays in this app'))}</span>
      </div>
      <div class="test-result" id="testResult" hidden></div>
    `;

    tabBody.querySelectorAll('[data-prov]').forEach((b) => {
      b.addEventListener('click', async () => {
        if (b.dataset.prov === p.id) return;
        await saveConfig({ activeProvider: b.dataset.prov });
        renderModelTab();
      });
    });

    const keyInput = $('keyInput');
    const saveKey = async () => {
      if (!keyInput) return;
      const val = keyInput.value.trim();
      if (!val) { keyInput.focus(); return; }
      const res = await api.setKey(p.id, val);
      if (res && res.ok) {
        applyServerConfig(res.config);
        renderModelTab();
        setTestResultHtml(`<span class="s-saved"><svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12.5l4.5 4.5L19 7.5"/></svg>${esc(M('test_key_saved', 'Key saved on this device'))}</span>`, 'ok');
      }
    };
    if ($('btnSaveKey')) $('btnSaveKey').addEventListener('click', saveKey);
    if (keyInput) keyInput.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); saveKey(); } });
    if ($('btnClearKey')) $('btnClearKey').addEventListener('click', async () => {
      const res = await api.clearKey(p.id);
      if (res && res.ok) { applyServerConfig(res.config); renderModelTab(); }
    });

    const modelInput = $('modelInput');
    const baseInput = $('baseInput');
    updateModelFriendly(p, modelInput.value.trim() || p.defaultModel || '');
    modelInput.addEventListener('input', () => updateModelFriendly(p, modelInput.value.trim()));
    const saveModel = () => saveProviderFields(p.id, { model: modelInput.value.trim(), baseUrl: baseInput.value.trim() });
    modelInput.addEventListener('change', saveModel);
    baseInput.addEventListener('change', saveModel);
    const pick = $('modelPick');
    if (pick) pick.addEventListener('change', async () => {
      if (!pick.value) return;
      modelInput.value = pick.value;
      updateModelFriendly(p, pick.value);
      await saveProviderFields(p.id, { model: pick.value, baseUrl: baseInput.value.trim() });
      const testEl = $('testResult');
      if (testEl) testEl.hidden = true;
    });

    const overrides = () => ({
      model: modelInput.value.trim(),
      baseUrl: baseInput.value.trim(),
      apiKey: keyInput && keyInput.value.trim() ? keyInput.value.trim() : undefined
    });

    const refreshBtn = $('btnRefreshModels');
    refreshBtn.addEventListener('click', async () => {
      refreshBtn.classList.add('spinning');
      refreshBtn.disabled = true;
      setTestResultHtml(M('test_listing', 'Asking for the model list…'), '');
      const res = await api.listModels({ providerId: p.id, overrides: overrides() });
      refreshBtn.classList.remove('spinning');
      refreshBtn.disabled = false;
      if (!res.ok) {
        setTestResultHtml(`<strong>${esc(M('test_list_failed', 'Couldn’t list models.'))}</strong> ${esc(res.error || '')}${res.hint ? `<span class="hint">${esc(res.hint)}</span>` : ''}`, 'err');
        return;
      }
      ui.fetchedModels[p.id] = res.models || [];
      let autoPicked = '';
      if (!modelInput.value.trim() && res.models?.includes(p.defaultModel)) autoPicked = p.defaultModel;
      if (!modelInput.value.trim() && !autoPicked && res.models?.length) autoPicked = res.models[0];
      if (autoPicked) await saveProviderFields(p.id, { model: autoPicked, baseUrl: baseInput.value.trim() });
      renderModelTab();
      setTestResultHtml(res.models?.length
        ? M('test_found', 'Found {count} models.{selected}', { count: res.models.length, selected: autoPicked ? M('test_selected', ' Selected {model}.', { model: prettyModelName(autoPicked) }) : '' })
        : M('test_none', 'The provider returned an empty model list.'), res.models?.length ? 'ok' : 'err');
    });

    const testBtn = $('btnTest');
    testBtn.addEventListener('click', async () => {
      testBtn.disabled = true;
      testBtn.innerHTML = `${I.refresh} ${esc(M('testing', 'Testing…'))}`;
      setTestResultHtml(M('test_checking', 'Checking the connection…'), '');
      const res = await api.testProvider({ providerId: p.id, overrides: overrides() });
      testBtn.disabled = false;
      testBtn.innerHTML = `${I.plug} ${esc(M('test_connection', 'Test connection'))}`;
      if (res.ok) {
        const ms = res.latencyMs != null ? ` · ${res.latencyMs} ms` : '';
        setTestResultHtml(`<strong>${esc(M('test_connected', 'Connected.'))}</strong> ${esc(res.detail || 'Model replied')}${ms}`, 'ok');
      } else {
        setTestResultHtml(`<strong>${esc(M('test_failed', 'Connection failed.'))}</strong> ${esc(res.error || M('unknown_error', 'Unknown error'))}${res.hint ? `<span class="hint">${esc(res.hint)}</span>` : ''}`, 'err');
      }
    });
  }

  function setTestResultHtml(html, cls) {
    const el = $('testResult');
    if (!el) return;
    el.hidden = false;
    el.className = `test-result ${cls || ''}`;
    const isPlain = !html.trim().startsWith('<');
    el.innerHTML = isPlain ? `${cls === 'err' ? I.alert : I.refresh}<div>${esc(html)}</div>` : `${cls === 'ok' ? I.checkCircle : cls === 'err' ? I.alert : I.refresh}<div>${html}</div>`;
  }

  /* ---- shared setting widgets ---- */
  function toggleRowHtml({ title, desc, on, path }) {
    return `<div class="toggle-row">
      <div class="toggle-copy">${esc(title)}${desc ? `<small>${esc(desc)}</small>` : ''}</div>
      <button class="switch ${on ? 'on' : ''}" role="switch" aria-checked="${on ? 'true' : 'false'}" data-toggle="${esc(path)}" aria-label="${esc(title)}"></button>
    </div>`;
  }
  function bindToggles() {
    tabBody.querySelectorAll('[data-toggle]').forEach((btn) => {
      btn.addEventListener('click', async () => {
        const path = btn.dataset.toggle;
        const [group, key] = path.split('.');
        const current = !!(ui.cfg[group] && ui.cfg[group][key]);
        const next = !current;
        btn.classList.toggle('on', next);
        btn.setAttribute('aria-checked', next ? 'true' : 'false');
        const ok = await saveConfig({ [group]: { [key]: next } });
        if (!ok) { btn.classList.toggle('on', current); btn.setAttribute('aria-checked', current ? 'true' : 'false'); return; }
        if (path === 'voice.speak') { updateMuteButton(); if (!next) stopLocalAudio(); }
        if (path === 'behavior.dockAttached') { requestResize(); }
        updateProviderMeta();
      });
    });
  }

  /* ---- Voice tab ---- */
  function renderVoiceTab() {
    const V = (k, f, v) => T('settings.voice.' + k, f, v);
    const v = ui.cfg.voice;
    const stt = v.sttProvider || 'auto';
    const tts = v.ttsProvider || 'auto';
    const wave = Array.from({ length: 7 }, (_, i) => `<span style="display:inline-block;width:3px;height:${[8, 12, 20, 24, 20, 12, 8][i]}px;border-radius:2px;background:var(--accent);margin-right:2px"></span>`).join('');
    const sttField = stt === 'custom'
      ? `<div class="s-field">
          <div class="s-label-row"><span class="s-label">${esc(V('stt_server_url', 'Speech server URL'))}</span></div>
          <input class="s-input" id="sttBaseUrl" spellcheck="false" autocomplete="off" placeholder="http://127.0.0.1:8080/v1" value="${esc(v.sttBaseUrl || '')}">
        </div>
        <div class="s-field">
          <div class="s-label-row"><span class="s-label">${esc(V('stt_server_model', 'Speech model'))}</span></div>
          <input class="s-input" id="sttModel" spellcheck="false" autocomplete="off" placeholder="whisper-1" value="${esc(v.sttModel || '')}">
        </div>
        <div class="s-field">
          <div class="s-label-row"><span class="s-label">${esc(V('stt_server_key', 'Speech server key'))}</span>${v.sttKeySet ? `<span class="s-saved">${esc(V('stt_saved', 'Saved'))}</span>` : `<span class="s-saved warn">${esc(V('stt_optional', 'Optional'))}</span>`}</div>
          <div class="s-row-input"><input class="s-input" id="sttKey" type="password" spellcheck="false" autocomplete="off" placeholder="${esc(v.sttKeySet ? V('stt_key_placeholder_replace', 'Enter a new key to replace it') : V('stt_key_placeholder', 'Optional key'))}"><button class="s-btn accent" id="btnSaveSttKey">${esc(V('save_key', 'Save key'))}</button></div>
        </div>`
      : stt === 'local'
        ? `<div class="s-field">
            <div class="s-label-row"><span class="s-label">${esc(V('whisper_model', 'whisper.cpp model'))}</span></div>
            <input class="s-input" id="sttModel" spellcheck="false" autocomplete="off" placeholder="/path/to/ggml-base.en.bin" value="${esc(v.sttModel || '')}">
            <div class="s-hint">${esc(V('stt_local_hint', 'Uses whisper-cli (whisper.cpp) or whisper with ffmpeg. Everything stays local.'))}</div>
          </div>`
        : `<div class="s-hint" style="margin-top:8px">${esc(stt === 'auto' ? V('stt_auto_hint', 'Auto uses your active provider when it supports transcription, then OpenAI, Groq, or Mistral — falling back to local whisper.') : V('stt_provider_hint', 'Uses this provider’s speech-to-text endpoint. Make sure its API key is saved on the Model tab.'))}</div>`;

    tabBody.innerHTML = `
      <p class="set-lede">${esc(V('lede', 'Talk to Kestrel and let it talk back. Recordings live only in memory for the length of one request.'))}</p>
      <div class="s-section-title">${esc(V('output', 'Speech output'))}</div>
      ${toggleRowHtml({ title: V('speak', 'Speak actions aloud'), desc: V('speak_desc', 'Kestrel narrates what it is doing using your chosen voice.'), on: !!v.speak, path: 'voice.speak' })}
      ${toggleRowHtml({ title: V('narrate', 'Narrate thoughts'), desc: V('narrate_desc', 'When there is nothing to say, speak the short thought instead.'), on: !!v.narrate, path: 'voice.narrate' })}
      <div class="s-field">
        <div class="s-label-row"><span class="s-label">${esc(V('voice_engine', 'Voice engine'))}</span></div>
        <select class="s-select" data-vselect="voice.ttsProvider">
          <option value="auto" ${tts === 'auto' ? 'selected' : ''}>${esc(V('tts_auto', 'Auto — provider voice, then system voice'))}</option>
          <option value="openai" ${tts === 'openai' ? 'selected' : ''}>${esc(V('tts_openai', 'OpenAI-compatible speech endpoint'))}</option>
          <option value="system" ${tts === 'system' ? 'selected' : ''}>${esc(V('tts_system', 'System voice only'))}</option>
        </select>
      </div>
      ${tts !== 'system' ? `<div class="s-field">
        <div class="s-label-row"><span class="s-label">${esc(V('provider_voice', 'Provider voice'))}</span></div>
        <select class="s-select" data-vselect="voice.ttsVoice">
          ${['alloy', 'ash', 'ballad', 'coral', 'echo', 'fable', 'nova', 'onyx', 'sage', 'shimmer', 'verse'].map((n) => `<option value="${n}" ${v.ttsVoice === n ? 'selected' : ''}>${n[0].toUpperCase() + n.slice(1)}</option>`).join('')}
        </select>
      </div>` : ''}
      <div class="s-section-title">${esc(V('input', 'Speech input'))}</div>
      <div class="s-field" style="margin-top:0">
        <div class="s-label-row"><span class="s-label">${esc(V('stt_provider', 'Speech-to-text provider'))}</span></div>
        <select class="s-select" data-vselect="voice.sttProvider">
          <option value="auto" ${stt === 'auto' ? 'selected' : ''}>${esc(V('stt_auto', 'Auto — best available'))}</option>
          <option value="openai" ${stt === 'openai' ? 'selected' : ''}>${esc(V('stt_openai', 'OpenAI (Whisper)'))}</option>
          <option value="groq" ${stt === 'groq' ? 'selected' : ''}>${esc(V('stt_groq', 'Groq (Whisper, very fast)'))}</option>
          <option value="mistral" ${stt === 'mistral' ? 'selected' : ''}>${esc(V('stt_mistral', 'Mistral (Voxtral)'))}</option>
          <option value="custom" ${stt === 'custom' ? 'selected' : ''}>${esc(V('stt_custom', 'Custom OpenAI-compatible server'))}</option>
          <option value="local" ${stt === 'local' ? 'selected' : ''}>${esc(V('stt_local', 'Local whisper (whisper.cpp / whisper)'))}</option>
        </select>
        ${sttField}
      </div>
      <div class="set-block" style="display:flex;gap:12px;align-items:center">
        <span style="flex:none">${wave}</span>
        <span class="s-hint" style="margin:0">${esc(V('try_voice', 'Tap the mic to try your voice. With OpenAI or Groq keys, transcription works out of the box.'))}</span>
      </div>
    `;

    bindToggles();

    tabBody.querySelectorAll('[data-vselect]').forEach((sel) => {
      sel.addEventListener('change', async () => {
        const [group, key] = sel.dataset.vselect.split('.');
        await saveConfig({ [group]: { [key]: sel.value } });
        renderVoiceTab();
      });
    });

    const bindText = (id, key, immediate) => {
      const el = $(id);
      if (!el) return;
      let timer = null;
      const save = async () => {
        clearTimeout(timer);
        await saveConfig({ voice: { [key]: el.value.trim() } });
      };
      el.addEventListener('input', () => { if (immediate) { clearTimeout(timer); timer = setTimeout(save, 500); } });
      el.addEventListener('change', save);
    };
    bindText('sttBaseUrl', 'sttBaseUrl', true);
    bindText('sttModel', 'sttModel', true);

    const sttKey = $('sttKey');
    if ($('btnSaveSttKey') && sttKey) {
      $('btnSaveSttKey').addEventListener('click', async () => {
        const val = sttKey.value.trim();
        if (!val) return;
        const ok = await saveConfig({ voice: { sttKey: val } });
        if (ok) renderVoiceTab();
      });
      sttKey.addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('btnSaveSttKey').click(); } });
    }
  }

  function renderBehaviorTab() {
    const B = (k, f, v) => T('settings.behavior.' + k, f, v);
    const b = ui.cfg.behavior;
    const speed = b.speed || 'balanced';
    const desc = {
      relaxed: B('relaxed_desc', 'Takes its time between actions — easy to watch and interrupt.'),
      balanced: B('balanced_desc', 'A natural pace: quick to act, with a beat to see each step.'),
      swift: B('swift_desc', 'Minimal pauses. Best for fast models and familiar workflows.')
    }[speed];
    tabBody.innerHTML = `
      <p class="set-lede">${esc(B('lede', 'Tune how Kestrel moves. You can always take over by moving your mouse or pressing Stop.'))}</p>
      <div class="s-section-title">${esc(B('pace', 'Pace'))}</div>
      <div class="seg" id="speedSeg">
        <button data-speed="relaxed" class="${speed === 'relaxed' ? 'on' : ''}">${esc(B('relaxed', 'Relaxed'))}</button>
        <button data-speed="balanced" class="${speed === 'balanced' ? 'on' : ''}">${esc(B('balanced', 'Balanced'))}</button>
        <button data-speed="swift" class="${speed === 'swift' ? 'on' : ''}">${esc(B('swift', 'Swift'))}</button>
      </div>
      <div class="seg-sub" id="speedSub">${esc(desc)}</div>
      <div class="s-field">
        <div class="s-label-row"><span class="s-label">${esc(B('max_steps', 'Maximum steps per task'))}</span><span class="range-val" id="maxStepsVal">${b.maxSteps}</span></div>
        <div class="range-row"><input type="range" id="maxSteps" min="5" max="100" step="5" value="${b.maxSteps}"></div>
        <div class="s-hint">${esc(B('max_steps_hint', 'Stops and asks for you at this many actions (default 40).'))}</div>
      </div>
      <div class="s-section-title">${esc(B('on_screen', 'On screen'))}</div>
      ${toggleRowHtml({ title: B('show_view', 'Show the live screen preview'), desc: B('show_view_desc', 'A small “what Kestrel sees” frame in this panel. Frames stay in memory only.'), on: b.showView !== false, path: 'behavior.showView' })}
      ${toggleRowHtml({ title: B('motion', 'Animated pointer & annotations'), desc: B('motion_desc', 'Smooth cursor travel, click ripples, highlighted targets and hand-drawn callouts.'), on: b.motion !== false, path: 'behavior.motion' })}
      ${toggleRowHtml({ title: B('dock_attached', 'Attached dock (Dynamic Island style)'), desc: B('dock_attached_desc', 'Attach the dock flush to the top edge of the screen instead of floating below it.'), on: !!b.dockAttached, path: 'behavior.dockAttached' })}
      ${toggleRowHtml({ title: B('dock_intro', 'Play launch dot animation'), desc: B('dock_intro_desc', 'Start as a dark dot at the top-centre webcam edge and morph into the minimised dock.'), on: b.dockIntro !== false, path: 'behavior.dockIntro' })}
      <div class="s-field">
        <div class="s-label-row"><span class="s-label">${esc(B('ocr_languages', 'OCR languages'))}</span></div>
        <input class="s-input" id="ocrLanguages" spellcheck="false" autocomplete="off" value="${esc(b.ocrLanguages || 'auto')}" placeholder="auto or eng+deu">
        <div class="s-hint">${esc(B('ocr_languages_hint', 'Installed: {langs}. Use “auto” or combine packs like “eng+deu”.', { langs: (ui.ocrLanguagesAvailable || []).join(', ') || 'none' }))}</div>
      </div>
      <div class="s-section-title">${esc(B('system_prompt', 'System prompt'))}</div>
      <div class="s-field" style="margin-top:0">
        <textarea class="s-textarea" id="customSystemPrompt" spellcheck="false" aria-label="${esc(B('system_prompt', 'System prompt'))}">${esc(b.systemPrompt || ui.defaultSystemPrompt || '')}</textarea>
        <div class="s-hint">${esc(B('system_prompt_hint', 'Edit or replace the instructions sent to the model. Clear / reset to use the built-in prompt again. Local safety guards still apply.'))}</div>
        <div style="margin-top:8px"><button class="s-btn" id="btnResetPrompt">${esc(B('system_prompt_reset', 'Reset to default'))}</button></div>
      </div>
      <div class="s-section-title">${esc(B('experimental', 'Experimental'))}</div>
      ${toggleRowHtml({ title: B('experimental_bash', 'Enable Bash tool'), desc: B('experimental_bash_desc', 'Lets the model run shell commands on this computer with your user permissions. Off by default — only enable it when you trust the task and the model.'), on: !!b.experimentalBash, path: 'behavior.experimentalBash' })}
      ${toggleRowHtml({ title: B('experimental_mouse_code', 'Enable mouse-code drawing (Python turtle)'), desc: B('experimental_mouse_code_desc', 'Lets the model write short Python turtle code that moves the real mouse to draw precise circles, squares and paths in paint programs. Runs Python locally — off by default.'), on: !!b.experimentalMouseCode, path: 'behavior.experimentalMouseCode' })}
      <div class="s-section-title">${esc(B('browser_skill', 'Browser skill'))}</div>
      ${toggleRowHtml({ title: B('playwright_browser', 'Use Kestrel’s own Playwright browser only'), desc: B('playwright_browser_desc', 'Optional extra. Off: Kestrel can use regular desktop browsers as before. On: system browsers/URLs are disabled and Kestrel controls its own managed Chromium via DOM tools (requires the separate download).'), on: !!b.playwrightBrowser, path: 'behavior.playwrightBrowser' })}
      <div class="bs-skill-card">
        <div><b>${esc(B('browser_title', 'Kestrel’s own Playwright Chromium'))}</b><small>${esc((ui.browserStatus && ui.browserStatus.installed) ? B('browser_installed', 'Installed — the browser skill is ready to load.') : B('browser_missing', 'Optional separate download — needed only for own-browser mode.'))}</small></div>
        <button class="s-btn accent" id="btnBrowserSetup">${esc((ui.browserStatus && ui.browserStatus.installed) ? B('browser_check', 'Check / setup') : B('browser_setup', 'Set up browser'))}</button>
      </div>
      <div class="set-block">
        <div class="rule" style="padding:0;border:0">
          <div class="rule-ico">${I.pause}</div>
          <div class="rule-body">
            <div class="rule-title">${esc(B('takeover', 'Physical takeover'))} <span class="rule-badge lock">${esc(B('always_on', 'Always on'))}</span></div>
            <div class="rule-desc">${esc(B('takeover_desc', 'Moving your mouse while Kestrel works pauses it immediately and gives the screen back to you.'))}</div>
          </div>
        </div>
      </div>
    `;
    bindToggles();
    tabBody.querySelectorAll('#speedSeg button').forEach((btn) => {
      btn.addEventListener('click', async () => {
        await saveConfig({ behavior: { speed: btn.dataset.speed } });
        renderBehaviorTab();
      });
    });
    const range = $('maxSteps');
    range.addEventListener('input', () => { $('maxStepsVal').textContent = range.value; });
    range.addEventListener('change', async () => {
      await saveConfig({ behavior: { maxSteps: Number(range.value) } });
    });
    const ocrEl = $('ocrLanguages');
    if (ocrEl) {
      let timer = null;
      const saveOcr = async () => { clearTimeout(timer); await saveConfig({ behavior: { ocrLanguages: ocrEl.value.trim() || 'auto' } }); };
      ocrEl.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(saveOcr, 600); });
      ocrEl.addEventListener('change', saveOcr);
    }
    const promptEl = $('customSystemPrompt');
    if (promptEl) {
      let timer = null;
      const savePrompt = async () => { clearTimeout(timer); await saveConfig({ behavior: { systemPrompt: promptEl.value } }); };
      promptEl.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(savePrompt, 700); });
      promptEl.addEventListener('change', savePrompt);
    }
    const btnBrowser = $('btnBrowserSetup');
    if (btnBrowser) btnBrowser.addEventListener('click', async () => {
      let st = ui.browserStatus;
      try { st = await api.browserCheck(); ui.browserStatus = st; } catch { /* ignore */ }
      openBrowserSetup(st || {});
    });
    const resetPrompt = $('btnResetPrompt');
    if (resetPrompt) {
      resetPrompt.addEventListener('click', async () => {
        const def = ui.defaultSystemPrompt || '';
        if (promptEl) promptEl.value = def;
        await saveConfig({ behavior: { systemPrompt: '' } });
      });
    }
  }

  /* ---- Safety tab ---- */
  function ruleHtml(icon, title, badge, desc, locked = true) {
    return `<div class="rule">
      <div class="rule-ico">${icon}</div>
      <div class="rule-body">
        <div class="rule-title">${esc(title)} ${badge ? `<span class="rule-badge ${locked ? 'lock' : ''}">${esc(badge)}</span>` : ''}</div>
        <div class="rule-desc">${esc(desc)}</div>
      </div>
    </div>`;
  }
  function renderSafetyTab() {
    const S = (k, f) => T('settings.safety.' + k, f);
    const s = ui.cfg.safety;
    const badge = S('lock_badge', 'Always on');
    tabBody.innerHTML = `
      <p class="set-lede">${esc(S('lede', 'Privacy isn’t a setting here. The rules below are enforced locally on every frame and every action — a prompt cannot switch them off.'))}</p>
      <div class="set-block">
        ${ruleHtml(I.lock, S('payments_title', 'Payments & checkout'), badge, S('payments_desc', 'Kestrel may browse and fill a cart, then stops when a checkout or payment screen appears. It never clicks Place Order, Pay, Buy, or Subscribe, and never types card numbers, expiry dates, CVV/CVC or billing details.'))}
        ${ruleHtml(I.key, S('secrets_title', 'Passwords & secrets'), badge, S('secrets_desc', 'Passwords, passcodes, 2FA and verification codes, recovery codes, API keys, private keys and seed phrases are never entered or revealed.'))}
        ${ruleHtml(I.shield, S('banking_title', 'Banking & identity'), badge, S('banking_desc', 'No money transfers, bank account / routing / IBAN numbers, SSNs, passport or licence numbers, tax IDs or dates of birth.'))}
        ${ruleHtml(I.doc, S('verify_title', 'Local verification'), badge, S('verify_desc', 'Before each action, the current frame is OCR-scanned and the window title checked for sensitive screens — independently of the model.'))}
      </div>
      <div class="s-section-title">${esc(S('extra', 'Extra caution'))}</div>
      ${toggleRowHtml({ title: S('confirm_risky', 'Ask before messages, deletes and account changes'), desc: S('confirm_risky_desc', 'Sending a message or email, posting, deleting, unsubscribing or signing out pauses for your explicit Confirm on this panel.'), on: s.confirmRisky !== false, path: 'safety.confirmRisky' })}
      <div class="set-block">
        ${ruleHtml(I.eye, S('handoff_title', 'Local handoff gate'), badge, S('handoff_desc', 'Handoff and confirmation cards only work on this desktop panel — external callers and the model cannot approve them.'))}
        <div class="rule" style="padding-bottom:0;border:0">
          <div class="rule-ico">${I.checkCircle}</div>
          <div class="rule-body">
            <div class="rule-title">${esc(S('boundary_title', 'Data boundary'))}</div>
            <div class="rule-desc">${esc(S('boundary_desc', 'Screenshots are captured to memory and sent only to your selected model provider. They are never written to disk or used for training. Recordings are transient. API keys are stored locally (encrypted with your system keyring when available).'))}</div>
          </div>
        </div>
      </div>
      <div class="safety-foot">
        <span class="note">${esc(S('clear_note', 'Removing a key deletes it from this device. Environment-variable keys aren’t stored here.'))}</span>
        <button class="btn danger small" id="btnClearAll">${esc(S('clear_button', 'Clear saved keys'))}</button>
      </div>
    `;
    bindToggles();
    let armed = false;
    let armTimer = null;
    $('btnClearAll').addEventListener('click', async () => {
      const btn = $('btnClearAll');
      if (!armed) {
        armed = true;
        btn.textContent = S('clear_confirm', 'Click again to clear');
        armTimer = setTimeout(() => { armed = false; btn.textContent = S('clear_button', 'Clear saved keys'); }, 3000);
        return;
      }
      clearTimeout(armTimer);
      armed = false;
      btn.disabled = true;
      for (const q of ui.catalog) {
        if (ui.cfg.providers[q.id] && ui.cfg.providers[q.id].hasKey && !ui.cfg.providers[q.id].keyFromEnv) {
          const res = await api.clearKey(q.id);
          if (res && res.ok) applyServerConfig(res.config);
        }
      }
      await saveConfig({ voice: { clearSttKey: true } });
      renderSafetyTab();
      updateProviderMeta();
    });
  }

  /* --------------------------------- mute ---------------------------------- */
  function updateMuteButton() {
    if (!ui.cfg) return;
    const on = !!ui.cfg.voice.speak;
    const btn = $('btnMute');
    btn.innerHTML = on ? I.speaker : I.speakerOff;
    btn.classList.toggle('muted', !on);
    btn.title = on ? 'Voice on — click to mute' : 'Voice muted — click to unmute';
  }
  async function toggleMute() {
    const next = !ui.cfg.voice.speak;
    await saveConfig({ voice: { speak: next } });
    if (!next) stopLocalAudio();
    updateMuteButton();
  }

  /* -------------------------------- events ---------------------------------- */
  let lastCaptureSeq = 0;
  function setCaptureHidden(hidden, seq) {
    if (typeof seq === 'number') {
      if (seq < lastCaptureSeq) return;
      lastCaptureSeq = seq;
    }
    document.documentElement.classList.toggle('capture-hidden', hidden);
    clearTimeout(ui.captureTimer);
    if (hidden) {
      // Safety net: never let the dock stay invisible if an event is missed.
      ui.captureTimer = setTimeout(() => document.documentElement.classList.remove('capture-hidden'), 1600);
    }
  }
  window.__kestrelClearCapture = () => setCaptureHidden(false, lastCaptureSeq);
  function onEvent(payload) {
    if (!payload) return;
    const { type, event, data } = payload;
    try {
      if (type === 'session') onSession(event, data || {});
      else if (type === 'audio') onAudio(event, data || {});
      else if (type === 'voice' && event === 'level') onVoiceLevel(data && data.level);
      else if (type === 'ui' && event === 'capture') setCaptureHidden(!!(data && data.hidden), data && data.seq);
      else if (type === 'app' && event === 'dock') {
        if (data && data.action === 'show') { setExpanded(data.expand === false ? ui.expanded : true); }
      }
      else if (type === 'app' && event === 'quit') {
        runQuitAnim();
      }
      else if (type === 'browser' && event === 'setup_open') {
        openBrowserSetup(data || {});
      }
      else if (type === 'browser' && event === 'setup_progress') {
        if (!ui.browserSetup.open) openBrowserSetup(ui.browserStatus || { node: true, npm: true });
        ui.browserSetup.installing = true;
        ui.browserSetup.phase = data && data.phase || '';
        if (typeof (data && data.percent) === 'number') ui.browserSetup.percent = data.percent;
        if (data && data.line) ui.browserSetup.log.push(String(data.line));
        if (ui.browserSetup.log.length > 80) ui.browserSetup.log.shift();
        renderBrowserSetup();
      }
      else if (type === 'app' && event === 'hello' && data) {
        if (!ui.cfg) { ui.cfg = data; }
      }
    } catch (err) {
      console.error('event error', err);
    }
  }

  /* -------------------------------- bindings -------------------------------- */
  function bind() {
    dockBar.addEventListener('click', (e) => {
      if (ui.setupMode) return;
      if (e.target.closest('button')) return;
      if (!ui.expanded) setExpanded(true);
    });
    dockBar.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        if (e.target.closest('button')) return;
        e.preventDefault();
        setExpanded(!ui.expanded);
      }
    });
    $('btnToggle').addEventListener('click', (e) => {
      e.stopPropagation();
      if (ui.setupMode) return;
      setExpanded(!ui.expanded);
    });
    $('btnSetupDone').addEventListener('click', () => finishSetup());
    $('btnSetupSkip').addEventListener('click', () => finishSetup());
    $('btnStopDock').addEventListener('click', (e) => {
      e.stopPropagation();
      $('statusText').textContent = T('status.stopping', 'Stopping…');
      api.stop();
    });
    $('btnMute').addEventListener('click', (e) => { e.stopPropagation(); toggleMute(); });
    $('btnSettings').addEventListener('click', (e) => {
      e.stopPropagation();
      if (ui.view === 'settings') closeSettings();
      else openSettings();
    });
    $('btnBack').addEventListener('click', closeSettings);

    document.querySelectorAll('#settingsTabs .tab-btn').forEach((b) => {
      b.addEventListener('click', () => {
        ui.tab = b.dataset.tab;
        syncTabButtons();
        renderSettingsTab();
      });
    });

    $('btnDemo').addEventListener('click', startDemo);
    $('btnConnect').addEventListener('click', () => openSettings('model'));
    $('providerMeta').addEventListener('click', () => openSettings('model'));

    $('suggestions').addEventListener('click', (e) => {
      const btn = e.target.closest('.suggestion');
      if (!btn) return;
      prompt.value = btn.dataset.prompt || '';
      autoGrow();
      updateComposer();
      hideComposerError();
      prompt.focus();
      prompt.setSelectionRange(prompt.value.length, prompt.value.length);
    });

    $('btnSend').addEventListener('click', () => {
      if (ui.recording) { stopRecording(); return; }
      submitPrompt();
    });
    $('btnMic').addEventListener('click', () => {
      if (ui.recording) stopRecording();
      else if (!ui.transcribing) startRecording();
    });
    $('voiceCancel').addEventListener('click', cancelRecording);

    prompt.addEventListener('input', () => { autoGrow(); updateComposer(); });
    prompt.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        if (ui.recording) stopRecording();
        else submitPrompt();
      }
      if (e.key === 'Escape') { hideComposerError(); prompt.blur(); }
    });

    inputShell.addEventListener('click', (e) => {
      if (inputShell.classList.contains('disabled')) {
        e.preventDefault();
        e.stopPropagation();
        const msg = ui.status === 'handoff'
          ? T('gates.handoff.flash_blocked', 'This part is yours. Take over above, then tell Kestrel when it’s finished.')
          : ui.status === 'review'
            ? T('gates.review.flash_blocked', 'Answer the confirmation above first — Kestrel is waiting for your call.')
            : T('gates.blocked_working', 'Kestrel is still working. Press Stop first if you want to change direction.');
        gateFlash(msg);
      }
    }, true);

    $('composerErrorClose').addEventListener('click', hideComposerError);

    $('btnStop').addEventListener('click', () => {
      $('statusText').textContent = T('status.stopping', 'Stopping…');
      api.stop();
    });
    $('btnPause').addEventListener('click', () => api.togglePause());
    $('btnStepsToggle').addEventListener('click', () => {
      const wrap = $('stepsWrap');
      const collapsed = wrap.classList.toggle('collapsed');
      $('btnStepsToggle').textContent = collapsed ? T('session.show', 'Show') : T('session.hide', 'Hide');
      requestResize();
    });

    gateSlot.addEventListener('click', gateClick);

    window.addEventListener('keydown', (e) => {
      if (e.key !== 'Escape') return;
      if (ui.setupMode) return;
      if (ui.view === 'settings') { e.preventDefault(); closeSettings(); }
      else if (ui.recording) { e.preventDefault(); cancelRecording(); }
      else if (!composerError.hidden) hideComposerError();
    });

    window.addEventListener('beforeunload', () => { cancelRecording(); stopLocalAudio(); });
  }

  /* ---------------------------------- init ---------------------------------- */
  async function maybeAutoDetectOllama() {
    try {
      const res = await api.detectOllama();
      if (!res || !res.ok || !Array.isArray(res.models) || !res.models.length) return;
      ui.fetchedModels.ollama = res.models;
      if (!providerReady() && activeProv() && activeId() !== 'ollama') {
        const pick = res.models.find((m) => /qwen.*vl|vision|llava|gemma3|minicpm|moondream|mistral-small3/i.test(m)) || '';
        if (pick) {
          await saveConfig({ activeProvider: 'ollama', providers: { ollama: { model: pick } } });
          updateProviderMeta();
        }
      }
    } catch { /* ignore */ }
  }


  /* -------------------------- compacting dock widget ------------------------- */
  const CP_SPINNER_SVG = '<svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 3a9 9 0 019 9"/></svg>';
  const CP_CHECK_SVG = '<svg viewBox="0 0 24 24"><path d="M5 12.7l4.3 4.3L19 7.4"/></svg>';
  function compactWidth() { return 480; }
  function compactHeight() {
    const card = $('compactCard');
    const pad = isAttached() ? 12 : 20;
    return Math.ceil((card ? card.offsetHeight : 148) + pad);
  }
  function renderCompactProgress(d) {
    const data = d || {};
    const card = $('compactCard');
    if (!card) return;
    const done = !!data.done;
    const pct = done ? 100 : Math.max(0, Math.min(100, Number(data.percent) || 0));
    card.dataset.done = done ? 'true' : 'false';
    const bar = $('cpBar');
    if (bar) bar.style.width = `${pct.toFixed(1)}%`;
    const prog = $('cpProgress');
    if (prog) prog.setAttribute('aria-valuenow', String(Math.round(pct)));
    const pctEl = $('cpPct');
    if (pctEl) pctEl.textContent = `${Math.round(pct)}%`;
    const spinner = card.querySelector('.cp-spinner');
    if (spinner) spinner.innerHTML = done ? CP_CHECK_SVG : CP_SPINNER_SVG;
    if ($('cpKicker')) $('cpKicker').textContent = done ? 'Compacted' : 'Compacting session';
    if ($('cpTitle')) $('cpTitle').textContent = done
      ? 'Session compacted — ready to continue'
      : (data.title || 'Summarizing everything so far…');
    if ($('cpStage')) $('cpStage').textContent = done
      ? 'Compacted — ready to continue'
      : (data.stage || 'Reading messages and tool calls…');
    if ($('cpDetail')) $('cpDetail').textContent = done
      ? (data.summary ? String(data.summary).replace(/\s+/g, ' ').trim() : 'Session context compressed into one summary · system prompt untouched')
      : (data.detail || 'Preparing session context…');
    if ($('cpMetaLeft')) $('cpMetaLeft').textContent = done ? 'System prompt untouched' : (data.left || 'System prompt untouched');
    if ($('cpMetaRight')) {
      const count = data.messages != null ? `${data.messages} items` : (data.count || 'Session context');
      $('cpMetaRight').textContent = done ? `${count} → 1 summary` : `${count} → 1 summary`;
    }
  }
  function enterCompactingUI(data) {
    if (!ui.compactMode) {
      ui.compactReturnView = (ui.view && ui.view !== 'compacting') ? ui.view : (ui.sessionActive ? 'session' : 'welcome');
      ui.compactMode = true;
      ui.autoExpanded = true;
      document.documentElement.dataset.compact = 'true';
      app.dataset.compact = 'true';
      app.dataset.expanded = 'true';
      ui.expanded = true;
      app.dataset.view = 'compacting';
      ui.view = 'compacting';
      renderCompactProgress(data || { percent: 0, stage: 'Reading messages and tool calls…', detail: 'Preparing session context…' });
      requestAnimationFrame(() => {
        requestAnimationFrame(() => {
          if (!ui.compactMode) return;
          morphWindowBox(compactWidth(), compactHeight(), 420);
        });
      });
    } else if (data) {
      renderCompactProgress(data);
    }
  }
  function finishCompacting(opts = {}) {
    clearTimeout(ui.compactCloseTimer);
    if (!ui.compactMode) return;
    const expand = !!opts.expand;
    const back = (ui.compactReturnView && ui.compactReturnView !== 'compacting')
      ? ui.compactReturnView : (ui.sessionActive ? 'session' : 'welcome');
    ui.compactReturnView = null;
    ui.compactMode = false;
    delete document.documentElement.dataset.compact;
    app.dataset.compact = 'false';
    ui.morphing = true;
    ui.expanded = expand;
    app.dataset.expanded = expand ? 'true' : 'false';
    setView(back);
    requestAnimationFrame(() => {
      const targetH = expand ? expandedHeight() : collapsedHeight();
      morphWindowBox(680, targetH, 440, () => {
        ui.morphing = false;
        ui.winHeight = targetH;
        ui.winWidth = 680;
        ui.firstResize = false;
        if (expand) requestResize();
        updateComposer();
        updateDockMeta();
      });
    });
  }
  async function simulateCompaction(totalMs = 6200) {
    const stages = [
      { t: 0.00, p: 0,  stage: 'Reading messages and tool calls', detail: 'Scanning 23 messages · 14 tool calls · 9 thoughts' },
      { t: 0.12, p: 15, stage: 'Packing session context', detail: '23 items packed — system prompt kept separate' },
      { t: 0.26, p: 31, stage: 'Asking the model to summarize', detail: 'Compressing progress, current screen state and next steps' },
      { t: 0.62, p: 71, stage: 'Summarizing with the model', detail: 'Distilling 23 items into one dense handoff summary' },
      { t: 0.86, p: 92, stage: 'Compressing key details', detail: 'Keeping labels, URLs, failed attempts and safety notes' },
      { t: 1.00, p: 100, stage: 'Compacted — ready to continue', detail: '23 items → 1 summary · system prompt untouched' }
    ];
    const t0 = performance.now();
    await new Promise((resolve) => {
      const tick = (now) => {
        const f = Math.min(1, (now - t0) / totalMs);
        let i = 0;
        while (i < stages.length - 2 && f > stages[i + 1].t) i++;
        const a = stages[i];
        const b = stages[i + 1] || a;
        const span = Math.max(0.0001, b.t - a.t);
        const local = Math.max(0, Math.min(1, (f - a.t) / span));
        const pct = a.p + (b.p - a.p) * local;
        const cur = local > 0.55 && b.stage ? b : a;
        renderCompactProgress({ percent: pct, stage: cur.stage, detail: cur.detail, messages: 23 });
        if (f < 1) requestAnimationFrame(tick);
        else resolve();
      };
      requestAnimationFrame(tick);
    });
  }

  /* ------------------------------ animation tests ------------------------------ */
  function testDelay(ms) { return new Promise((r) => setTimeout(r, ms)); }
  function normalizeTestAnim(raw) {
    const n = String(raw || '').trim().toLowerCase().replace(/_/g, '-');
    const map = {
      compacting: 'compact', compaction: 'compact', summarize: 'compact', summarizing: 'compact',
      launch: 'intro', startup: 'intro', start: 'intro', dot: 'intro',
      closing: 'quit', exit: 'quit', bye: 'quit',
      browser: 'browser', 'browser-setup': 'browser', setupbrowser: 'browser', install: 'browser',
      onboarding: 'setup', firstrun: 'setup',
      working: 'scan', thinking: 'scan', acting: 'scan', steps: 'scan', step: 'scan', loading: 'scan',
      pause: 'paused', stop: 'stopped',
      human: 'handoff', 'ask-user': 'question', ask: 'question',
      limit: 'limit', steplimit: 'limit',
      error: 'error', failed: 'error', fail: 'error',
      done: 'done', success: 'done',
      all: 'all', everything: 'all'
    };
    return map[n] || n;
  }
  function testFrameData() {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="800" viewBox="0 0 1280 800">
      <rect width="1280" height="800" fill="#ececec"/>
      <rect x="0" y="0" width="1280" height="52" fill="#f7f7f7"/>
      <circle cx="26" cy="26" r="6" fill="#c9c9c9"/><circle cx="46" cy="26" r="6" fill="#c9c9c9"/><circle cx="66" cy="26" r="6" fill="#c9c9c9"/>
      <rect x="110" y="14" width="420" height="24" rx="12" fill="#e2e2e2"/>
      <rect x="0" y="52" width="228" height="748" fill="#f3f3f3"/>
      <rect x="26" y="86" width="130" height="14" rx="7" fill="#cfcfcf"/>
      <rect x="26" y="128" width="176" height="12" rx="6" fill="#dfdfdf"/>
      <rect x="26" y="160" width="150" height="12" rx="6" fill="#dfdfdf"/>
      <rect x="26" y="192" width="164" height="12" rx="6" fill="#dfdfdf"/>
      <rect x="26" y="224" width="120" height="12" rx="6" fill="#dfdfdf"/>
      <rect x="270" y="88" width="360" height="28" rx="8" fill="#d2d2d2"/>
      <rect x="270" y="132" width="230" height="14" rx="7" fill="#dedede"/>
      <rect x="270" y="190" width="288" height="196" rx="16" fill="#ffffff" stroke="#d8d8d8"/>
      <rect x="296" y="218" width="160" height="16" rx="8" fill="#c9c9c9"/>
      <rect x="296" y="252" width="220" height="12" rx="6" fill="#e2e2e2"/>
      <rect x="296" y="278" width="192" height="12" rx="6" fill="#e2e2e2"/>
      <rect x="296" y="326" width="116" height="34" rx="17" fill="#1b1b1b"/>
      <rect x="590" y="190" width="288" height="196" rx="16" fill="#ffffff" stroke="#d8d8d8"/>
      <rect x="616" y="218" width="140" height="16" rx="8" fill="#c9c9c9"/>
      <rect x="616" y="252" width="220" height="12" rx="6" fill="#e2e2e2"/>
      <rect x="616" y="278" width="176" height="12" rx="6" fill="#e2e2e2"/>
      <rect x="616" y="326" width="116" height="34" rx="17" fill="#d9d9d9"/>
      <rect x="910" y="190" width="288" height="196" rx="16" fill="#ffffff" stroke="#d8d8d8"/>
      <rect x="936" y="218" width="150" height="16" rx="8" fill="#c9c9c9"/>
      <rect x="936" y="252" width="220" height="12" rx="6" fill="#e2e2e2"/>
      <rect x="936" y="278" width="200" height="12" rx="6" fill="#e2e2e2"/>
      <rect x="936" y="326" width="116" height="34" rx="17" fill="#d9d9d9"/>
      <rect x="270" y="420" width="928" height="300" rx="16" fill="#ffffff" stroke="#d8d8d8"/>
      <rect x="300" y="452" width="250" height="16" rx="8" fill="#cdcdcd"/>
      <rect x="300" y="490" width="860" height="12" rx="6" fill="#e5e5e5"/>
      <rect x="300" y="518" width="810" height="12" rx="6" fill="#e5e5e5"/>
      <rect x="300" y="546" width="840" height="12" rx="6" fill="#e5e5e5"/>
      <rect x="300" y="574" width="640" height="12" rx="6" fill="#e5e5e5"/>
      <rect x="300" y="632" width="170" height="42" rx="21" fill="#1b1b1b"/>
    </svg>`;
    return 'data:image/svg+xml;charset=utf-8,' + encodeURIComponent(svg);
  }
  function testFakeSession(goal) {
    ui.sessionActive = true;
    ui.autoExpanded = true;
    ui.lastSnippet = '';
    ui.whiteboardUsed = false;
    ui.demo = false;
    ui.goal = goal || 'Animation test';
    ui.maxSteps = 40;
    ui.step = 0;
    ui.paused = false;
    ui.gate = null;
    ui.questionOpen = false;
    ui.stepEls = {};
    cancelRecording();
    hideComposerError();
    gateSlot.innerHTML = '';
    stepsEl.innerHTML = '';
    $('stepsWrap').classList.remove('collapsed');
    $('btnStepsToggle').textContent = 'Hide';
    $('goalText').textContent = ui.goal;
    $('goalText').title = ui.goal;
    $('demoNote').hidden = true;
    $('vfTagText').textContent = T('session.live', 'Live');
    $('vfEmpty').style.display = 'grid';
    const img = $('frameImg');
    img.classList.remove('has');
    img.removeAttribute('src');
    $('vfStep').textContent = '01';
    $('stepCounter').textContent = `0 / ${ui.maxSteps}`;
    $('windowTitle').textContent = '—';
    $('windowTitle').title = '';
    $('nowLabel').textContent = 'Looking';
    $('btnPause').hidden = false;
    updatePauseButton(false);
    setView('session');
    requestAnimationFrame(() => setExpanded(true, { noFocus: true }));
  }
  function handleTestGateAct(act) {
    if (act === 'continue-limit') {
      disableGateButtons();
      clearGate();
      ui.status = 'compacting';
      app.dataset.status = 'compacting';
      enterCompactingUI({ percent: 0, stage: 'Reading messages and tool calls', detail: 'Starting compaction…' });
      setThought(T('session.thought_compacting', 'Summarizing our progress so I can continue…'), false);
      setTopStatus('thinking', T('status.compacting', 'Compacting session…'));
      updateComposer();
      simulateCompaction(5600).then(() => {
        onSession('compacted', { summary: '• Original task: demo task\n• Progress: checked the screen and gathered the key details\n• Next: continue from where it left off', step: 0, maxSteps: 40 });
      });
    } else if (act === 'stop' || act === 'end') {
      onSession('stopped', {});
    } else if (act === 'resume-pause') {
      onSession('resumed', {});
      ui.status = 'acting'; app.dataset.status = 'acting';
      setTopStatus('acting', T('status.acting', 'Acting on screen'));
      updateComposer();
    } else {
      clearGate();
      ui.status = 'thinking'; app.dataset.status = 'thinking';
      setTopStatus('thinking', T('status.thinking', 'Looking at your screen'));
      updateComposer();
    }
  }
  async function testCompactingOnce() {
    testFakeSession('Compacting test — summarize and continue where we left off');
    applyFrame({ image: testFrameData(), title: 'Example — Workspace', step: 12 });
    // Pre-populate a few finished steps instantly, then start compacting right away.
    for (let i = 1; i <= 5; i++) {
      ui.step = i;
      appendStep({ step: i, say: 'Working on it', action: { type: i % 2 ? 'click_grid' : 'scroll' } });
      completeStep({ step: i, ok: true, summary: i === 1 ? 'Found it' : (i === 2 ? 'Opened' : 'Checked') });
    }
    ui.step = 12;
    $('stepCounter').textContent = `12 / ${ui.maxSteps}`;
    setExpanded(true, { noFocus: true });
    await testDelay(650);
    ui.status = 'compacting';
    app.dataset.status = 'compacting';
    enterCompactingUI({ percent: 0, stage: 'Reading messages and tool calls', detail: 'Scanning 23 messages · 14 tool calls · 9 thoughts' });
    await testDelay(500);
    await simulateCompaction(6200);
    renderCompactProgress({ percent: 100, done: true, summary: '• Original task: complete the task · Progress: reviewed the screen and clicked through the first steps · Next: continue where it left off', messages: 23 });
    await testDelay(1100);
    finishCompacting({ expand: true });
    await testDelay(950);
  }
  async function testScanOnce() {
    testFakeSession('Scan animation test — watching the screen');
    applyFrame({ image: testFrameData(), title: 'Example — Workspace', step: 1 });
    ui.step = 1;
    appendStep({ step: 1, say: 'Looking at the screen', action: { type: 'click_grid', cell: 'D4' } });
    setTopStatus('thinking', T('status.thinking', 'Looking at your screen'));
    await testDelay(900);
    completeStep({ step: 1, ok: true, summary: 'Clicked' });
    setTopStatus('acting', T('status.acting', 'Acting on screen'));
    ui.step = 2;
    appendStep({ step: 2, say: 'Checking what changed', action: { type: 'scroll' } });
    await testDelay(2600);
    completeStep({ step: 2, ok: true, summary: 'Scrolled' });
    ui.step = 3;
    appendStep({ step: 3, say: 'Typing the answer', action: { type: 'type' } });
    await testDelay(1500);
    completeStep({ step: 3, ok: true, summary: 'Typed' });
  }
  async function testGateOnce(kind) {
    const goals = {
      handoff: 'Handoff gate test — I stop before private steps',
      review: 'Review gate test — ask before acting',
      question: 'Question gate test — ask when unsure',
      paused: 'Paused gate test — your turn',
      limit: 'Step limit gate test — continue from where you left off',
      error: 'Error gate test — something went wrong',
      stopped: 'Stopped gate test', done: 'Done gate test — task complete'
    };
    testFakeSession(goals[kind] || 'Gate animation test');
    applyFrame({ image: testFrameData(), title: 'Example — Checkout', step: 1 });
    ui.step = 1;
    appendStep({ step: 1, say: 'Checking the screen', action: { type: 'click_grid', cell: 'C3' } });
    await testDelay(300);
    completeStep({ step: 1, ok: true, summary: 'Clicked' });
    await testDelay(320);
    if (kind === 'handoff') onSession('handoff', { phase: 'awaiting', reason: 'This is a private step — payment details need you.', evidence: 'Checkout · Payment' });
    else if (kind === 'review') onSession('review', { reason: 'Kestrel wants to send this message.', label: 'Send message', evidence: 'To: Alex · Subject: Lunch' });
    else if (kind === 'question') onSession('question', { text: 'Which folder should I save this in?' });
    else if (kind === 'paused') onSession('paused', { reason: 'user' });
    else if (kind === 'error') onSession('error', { message: 'The model request timed out.', hint: 'Try again or pick a faster model.' });
    else if (kind === 'stopped') onSession('stopped', {});
    else if (kind === 'done') onSession('done', { summary: 'Finished the test task.' });
    else if (kind === 'limit') onSession('limit', { step: 40, maxSteps: 40 });
    await testDelay(2400);
  }
  async function testBrowserSetupOnce() {
    openBrowserSetup({ node: true, npm: true, nodeVersion: 'v22.0.0', installed: false });
    await testDelay(450);
    ui.browserSetup.installing = true;
    ui.browserSetup.phase = 'start';
    ui.browserSetup.percent = 4;
    ui.browserSetup.log = ['Preparing browser setup…'];
    renderBrowserSetup(); requestResize();
    await testDelay(800);
    ui.browserSetup.phase = 'runtime';
    ui.browserSetup.percent = 22;
    ui.browserSetup.log.push('Installing Playwright runtime…');
    renderBrowserSetup(); requestResize();
    await testDelay(1500);
    ui.browserSetup.percent = 48;
    ui.browserSetup.log.push('Resolved packages — downloading runtime…');
    renderBrowserSetup();
    await testDelay(1400);
    ui.browserSetup.phase = 'browser';
    ui.browserSetup.percent = 62;
    ui.browserSetup.log.push('Downloading Chromium — this is the big one…');
    renderBrowserSetup(); requestResize();
    await testDelay(1600);
    ui.browserSetup.percent = 94;
    ui.browserSetup.log.push('Extracting Chromium…');
    renderBrowserSetup();
    await testDelay(1100);
    ui.browserSetup.installing = false;
    ui.browserSetup.done = true;
    ui.browserSetup.phase = 'done';
    ui.browserSetup.percent = 100;
    ui.browserSetup.status = { node: true, npm: true, nodeVersion: 'v22.0.0', installed: true };
    ui.browserSetup.log.push('✓ Playwright Chromium installed — Kestrel browser is ready.');
    renderBrowserSetup(); requestResize();
    await testDelay(2100);
    if (ui.browserSetup.open) closeBrowserSetup();
    await testDelay(500);
  }
  async function testAnimAll() {
    const seq = ['scan', 'limit', 'compact', 'handoff', 'review', 'question', 'paused', 'error', 'stopped', 'done', 'browser'];
    while (true) {
      for (const name of seq) {
        await testAnimOnce(name);
        await testDelay(750);
      }
    }
  }
  async function testAnimOnce(name) {
    if (name === 'compact') return testCompactingOnce();
    if (name === 'scan') return testScanOnce();
    if (name === 'browser') return testBrowserSetupOnce();
    if (['handoff', 'review', 'question', 'paused', 'limit', 'error', 'stopped', 'done'].includes(name)) return testGateOnce(name);
  }
  async function runAnimTest(raw) {
    const name = normalizeTestAnim(raw);
    ui.testAnim = name;
    if (name === 'setup') return;
    if (name === 'quit') {
      await testDelay(900);
      await runQuitAnim();
      return;
    }
    if (name === 'intro') return;
    if (name === 'all') { await testAnimAll(); return; }
    const known = ['compact', 'scan', 'browser', 'handoff', 'review', 'question', 'paused', 'limit', 'error', 'stopped', 'done'];
    if (!known.includes(name)) {
      console.warn('[Kestrel test anim] unknown animation:', raw, '— try: compact, intro, quit, scan, browser-setup, setup, handoff, review, question, paused, limit, error, done, stopped, all');
      setTopStatus('idle', 'Unknown animation — try compact, intro, quit, all…');
      return;
    }
    while (true) {
      await testAnimOnce(name);
      await testDelay(900);
    }
  }

  async function init() {
    initWave();
    bind();
    bindBrowserSetup();
    watchResize();
    if (api && api.onEvent) api.onEvent(onEvent);
    try {
      const { config, catalog } = await api.getConfig();
      ui.cfg = config;
      ui.catalog = catalog || [];
      ui.defaultSystemPrompt = config.defaultSystemPrompt || '';
      ui.ocrLanguagesAvailable = Array.isArray(config.ocrLanguagesAvailable) ? config.ocrLanguagesAvailable : [];
      ui.browserStatus = config.browserStatus || null;
      applyDockMode();
      if (window.KestrelTheme) window.KestrelTheme.init(config.theme, config.copy);
      renderSuggestions();
      updateProviderMeta();
      updateMuteButton();
      updateComposer();
      autoGrow();
      renderModelTab(); // pre-render so settings opens instantly
      updateDockMeta();
      const testAnim = String(config.testAnim || '').trim().toLowerCase();
      if (testAnim) {
        ui.testAnim = normalizeTestAnim(testAnim);
        if (ui.testAnim === 'setup') {
          beginSetup();
          return;
        }
        setView('welcome');
        setTopStatus('idle', T('status.ready', 'Ready'));
        updateDockMeta();
        if (ui.testAnim === 'intro') {
          ui.expanded = false;
          app.dataset.expanded = 'false';
          await runDockIntro();
          return;
        }
        requestResize();
        setTimeout(() => { runAnimTest(testAnim); }, 380);
        return;
      }
      if (config.setupComplete === false) {
        beginSetup();
        return;
      }
      setView('welcome');
      setTopStatus('idle', T('status.ready', 'Ready'));
      updateDockMeta();
      if (config.skipIntro || (config.behavior && config.behavior.dockIntro === false)) {
        requestResize();
        setTimeout(requestResize, 220);
      } else {
        await runDockIntro();
      }
      maybeAutoDetectOllama();
    } catch (err) {
      $('statusText').textContent = T('status.failed_start', 'Failed to start');
      console.error(err);
    }
  }

  init();
})();
