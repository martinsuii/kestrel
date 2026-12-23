(() => {
  'use strict';
  const api = window.kestrel;
  const canvas = document.getElementById('ink');
  const ctx = canvas.getContext('2d');
  const edge = document.getElementById('edge');
  const captionEl = document.getElementById('caption');
  const captionText = document.getElementById('caption-text');
  const bannerEl = document.getElementById('banner');
  const bannerIcon = document.getElementById('banner-icon');
  const bannerTitle = document.getElementById('banner-title');
  const bannerSub = document.getElementById('banner-sub');

  const C = {
    accent: '#f5f3ee', cream: '#f5f3ee', warn: '#f5f3ee', blue: '#f5f3ee', green: '#f5f3ee',
    ink: '#111111',
    inkShadow: 'rgba(0, 0, 0, 0.55)',
    labelBg: 'rgba(17, 17, 17, 0.92)',
    labelText: '#f5f3ee',
    labelBorder: 'rgba(245, 243, 238, 0.22)'
  };
  const OT = (key, fallback, vars) => (window.KestrelTheme ? window.KestrelTheme.t(key, fallback, vars) : fallback);
  function applyTheme() {
    const ov = window.KestrelTheme && window.KestrelTheme.colors && window.KestrelTheme.colors.overlay;
    if (!ov) return;
    const ink = ov.ink || '#f5f3ee';
    C.accent = ink; C.cream = ink; C.warn = ink; C.blue = ink; C.green = ink;
    if (ov.ink_shadow) C.inkShadow = ov.ink_shadow;
    if (ov.label_background) C.labelBg = ov.label_background;
    if (ov.label_text) C.labelText = ov.label_text;
    if (ov.label_border) C.labelBorder = ov.label_border;
    schedule();
  }

  let W = window.innerWidth;
  let H = window.innerHeight;
  let dpr = Math.min(window.devicePixelRatio || 1, 2);
  let rafId = null;

  const state = {
    active: false,
    pointer: {
      x: 0, y: 0, fx: 0, fy: 0, tx: 0, ty: 0, cx: 0, cy: 0,
      start: 0, duration: 0, moving: false, hasPos: false, alpha: 0, alphaTarget: 0,
      label: '', labelAt: -1e9, mode: 'click'
    },
    trail: [],
    reticles: [],
    annotations: [],
    ripples: [],
    strokes: [],
    typing: null,
    keycap: null
  };

  let captionTimer = null;
  let captionHideTimer = null;
  let bannerVisible = false;

  /* --------------------------------- utils -------------------------------- */
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const easeOutCubic = (t) => 1 - Math.pow(1 - t, 3);
  const easeOutQuart = (t) => 1 - Math.pow(1 - t, 4);
  const easeInOut = (t) => (t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2);
  const nowMs = () => performance.now();

  function parseColor(color) {
    const c = String(color || '').trim();
    if (c.startsWith('#')) {
      const h = c.slice(1);
      const full = h.length === 3 ? h.split('').map((x) => x + x).join('') : h.slice(0, 6);
      const n = parseInt(full, 16);
      if (Number.isFinite(n)) return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
    }
    const m = c.match(/rgba?\(([^)]+)\)/i);
    if (m) {
      const p = m[1].split(',').map((x) => parseFloat(x));
      if (p.length >= 3 && p.slice(0, 3).every(Number.isFinite)) return [p[0], p[1], p[2]];
    }
    return [245, 243, 238];
  }
  function rgba(color, a) {
    const [r, g, b] = parseColor(color);
    return `rgba(${Math.round(r)},${Math.round(g)},${Math.round(b)},${a})`;
  }
  function toneColor() { return C.accent; }

  let hasSized = false;
  function resize() {
    const nw = window.innerWidth, nh = window.innerHeight;
    const nextDpr = Math.min(window.devicePixelRatio || 1, 2);
    if (hasSized && nw === W && nh === H && nextDpr === dpr) { schedule(); return; }
    const changedSize = hasSized && (nw !== W || nh !== H);
    W = nw; H = nh; dpr = nextDpr;
    const cw = Math.max(1, Math.floor(W * dpr));
    const ch = Math.max(1, Math.floor(H * dpr));
    if (canvas.width !== cw) canvas.width = cw;
    if (canvas.height !== ch) canvas.height = ch;
    canvas.style.width = W + 'px';
    canvas.style.height = H + 'px';
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    if (changedSize) {
      // Positions are stored in CSS pixels; drop transient visuals on a real resize.
      state.reticles = []; state.annotations = []; state.ripples = []; state.strokes = []; state.trail = [];
      state.pointer.hasPos = false;
    }
    hasSized = true;
    schedule();
  }

  /* ------------------------------ pointer math ----------------------------- */
  function pointerPosAt(t) {
    const p = state.pointer;
    if (!p.hasPos) return { x: 0, y: 0 };
    if (!p.moving) return { x: p.tx, y: p.ty };
    const u = p.duration <= 0 ? 1 : clamp((t - p.start) / p.duration, 0, 1);
    const e = easeOutQuart(u);
    const s = 1 - e;
    return {
      x: s * s * p.fx + 2 * s * e * p.cx + e * e * p.tx,
      y: s * s * p.fy + 2 * s * e * p.cy + e * e * p.ty
    };
  }

  function startPointerMove(nx, ny, duration, label, mode) {
    const p = state.pointer;
    const t = nowMs();
    const cur = pointerPosAt(t);
    const tx = (nx / 1000) * W;
    const ty = (ny / 1000) * H;
    if (!p.hasPos) { cur.x = tx; cur.y = ty; p.hasPos = true; }
    p.fx = cur.x; p.fy = cur.y; p.tx = tx; p.ty = ty;
    p.start = t; p.duration = Math.max(0, duration || 0);
    p.label = label || ''; p.labelAt = t; p.mode = mode || 'click';
    p.alphaTarget = 1;
    const dx = tx - p.fx, dy = ty - p.fy;
    const dist = Math.hypot(dx, dy);
    if (dist < 2 || p.duration <= 0) {
      p.moving = false; p.x = tx; p.y = ty;
    } else {
      p.moving = true;
      const bend = Math.min(120, dist * 0.16) * (Math.random() < 0.5 ? 1 : -1);
      p.cx = (p.fx + tx) / 2 + (-dy / dist) * bend;
      p.cy = (p.fy + ty) / 2 + (dx / dist) * bend;
    }
    schedule();
  }

  function addReticle(x, y, delay = 0) {
    const t = nowMs();
    // Replace an existing reticle at nearly the same spot.
    state.reticles = state.reticles.filter((r) => Math.hypot(r.x - x, r.y - y) > 10);
    state.reticles.push({ x, y, start: t + delay, clickedAt: -1, ttl: 2400 });
  }

  function addRipple(x, y) {
    const t = nowMs();
    const sparks = Array.from({ length: 5 }, (_, i) => ({
      a: (i / 5) * Math.PI * 2 + Math.random() * 0.5,
      v: 28 + Math.random() * 38,
      s: 1.0 + Math.random() * 1.0
    }));
    state.ripples.push({ x, y, t, sparks, size: 1 });
  }

  function addStroke(from, to) {
    const t = nowMs();
    state.strokes.push({
      from: { x: (from[0] / 1000) * W, y: (from[1] / 1000) * H },
      to: { x: (to[0] / 1000) * W, y: (to[1] / 1000) * H },
      start: t, ttl: 1800
    });
  }

  function addAnnotation(a) {
    if (!a || !a.type) return;
    const t = nowMs();
    const tone = a.tone === 'warn' ? 'warn' : a.tone === 'info' ? 'info' : 'accent';
    const sticky = tone === 'warn' || a.tone === 'warn';
    const base = { start: t, ttl: sticky ? 120000 : 7500, tone, seed: Math.random() * 1000, label: a.label || '' };
    const nx = (v) => (v / 1000) * W;
    const ny = (v) => (v / 1000) * H;
    if (a.type === 'circle') {
      state.annotations.push({ ...base, kind: 'circle', x: nx(a.x), y: ny(a.y), r: Math.max(14, (a.r / 1000) * W), dur: 560 });
    } else if (a.type === 'box') {
      state.annotations.push({
        ...base, kind: 'box',
        x: nx(a.x), y: ny(a.y),
        w: Math.max(24, (a.w / 1000) * W), h: Math.max(18, (a.h / 1000) * H),
        dur: 620
      });
    } else if (a.type === 'arrow') {
      state.annotations.push({
        ...base, kind: 'arrow',
        from: { x: nx(a.from[0]), y: ny(a.from[1]) },
        to: { x: nx(a.to[0]), y: ny(a.to[1]) },
        dur: 620
      });
    } else if (a.type === 'text') {
      state.annotations.push({ ...base, kind: 'text', x: nx(a.x), y: ny(a.y), text: a.text || a.label || '', dur: 380, ttl: 6000 });
    } else if (a.type === 'stroke') {
      // handled elsewhere
    }
    schedule();
  }

  function clearTransient(keepPointer) {
    state.annotations = [];
    state.reticles = [];
    state.ripples = [];
    state.strokes = [];
    if (!keepPointer) { state.trail = []; }
    schedule();
  }

  /* --------------------------------- DOM UI -------------------------------- */
  function showCaption(text, ms) {
    const clean = String(text || '').trim();
    if (!clean) return;
    clearTimeout(captionTimer);
    clearTimeout(captionHideTimer);
    captionText.innerHTML = '';
    const words = clean.split(/\s+/);
    words.forEach((w, i) => {
      const span = document.createElement('span');
      span.className = 'w';
      span.textContent = w;
      if (i < words.length - 1) span.style.marginRight = '0.27em';
      span.style.animationDelay = `${Math.min(900, i * 26)}ms`;
      captionText.appendChild(span);
    });
    captionEl.classList.add('show');
    const visibleFor = Math.max(1800, ms || (2200 + clean.length * 42));
    captionTimer = setTimeout(() => hideCaption(), visibleFor);
  }
  function hideCaption() {
    captionEl.classList.remove('show');
  }
  function hideCaptionSoon(ms = 900) {
    clearTimeout(captionTimer);
    clearTimeout(captionHideTimer);
    captionHideTimer = setTimeout(() => hideCaption(), ms);
  }

  const ICONS = {
    handoff: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><rect x="5" y="11" width="14" height="9" rx="2.6"/><path d="M8 11V8a4 4 0 018 0v3"/><circle cx="12" cy="15.5" r="1.2" fill="currentColor" stroke="none"/></svg>',
    turn: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M8 13V6.5a1.5 1.5 0 013 0V11"/><path d="M11 11V5.5a1.5 1.5 0 013 0V11"/><path d="M14 11V7.5a1.5 1.5 0 013 0V14c0 3.6-2.4 6.5-6 6.5-2.6 0-4.2-1-5.6-3.2L4 14.2c-.6-1 .4-2.2 1.5-1.7L8 14"/></svg>',
    review: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3.5l7.5 3v5.2c0 4.6-3 7.9-7.5 9.3-4.5-1.4-7.5-4.7-7.5-9.3V6.5l7.5-3z"/><path d="M12 9v4"/><circle cx="12" cy="16" r="1" fill="currentColor" stroke="none"/></svg>',
    paused: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round"><path d="M9 6v12M15 6v12"/></svg>',
    question: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M4.5 6.5h15v10h-8l-4.5 3.5v-3.5h-2.5z"/><path d="M9.6 10.2c.2-1 1.2-1.7 2.5-1.7 1.4 0 2.4.8 2.4 2 0 1.5-1.9 1.6-2.4 2.8"/><circle cx="12.1" cy="15.1" r=".9" fill="currentColor" stroke="none"/></svg>'
  };

  function setBanner({ kind, text, sub }) {
    if (!kind) {
      bannerVisible = false;
      bannerEl.classList.remove('show');
      document.body.classList.remove('has-banner');
      return;
    }
    bannerVisible = true;
    bannerEl.dataset.kind = kind;
    bannerIcon.innerHTML = ICONS[kind] || ICONS.handoff;
    bannerTitle.textContent = text || '';
    bannerSub.textContent = sub || '';
    bannerSub.style.display = sub ? '' : 'none';
    bannerEl.classList.add('show');
    document.body.classList.add('has-banner');
  }

  /* ------------------------------ canvas drawing ----------------------------- */
  function pill(text, x, y, opts = {}) {
    const fontSize = opts.fontSize || 11.5;
    const font = `${opts.weight || 550} ${fontSize}px ${opts.mono ? '"Geist Mono", monospace' : '"Manrope", system-ui, sans-serif'}`;
    const padX = opts.padX ?? 10;
    const padY = opts.padY ?? 5.5;
    const dot = !!opts.dot;
    const alpha = opts.alpha ?? 1;
    const scale = opts.scale ?? 1;
    ctx.save();
    ctx.globalAlpha = alpha;
    ctx.font = font;
    const tw = ctx.measureText(text).width;
    const h = fontSize + padY * 2;
    const w = tw + padX * 2 + (dot ? 11 : 0);
    let px = x;
    if (opts.anchor === 'center') px = x - w / 2;
    else if (opts.anchor === 'right') px = x - w;
    const py = y;
    ctx.translate(px + w / 2, py + h / 2);
    ctx.scale(scale, scale);
    ctx.translate(-(px + w / 2), -(py + h / 2));
    const r = Math.min(h / 2, opts.radius ?? 10);
    ctx.beginPath();
    if (ctx.roundRect) ctx.roundRect(px, py, w, h, r); else ctx.rect(px, py, w, h);
    ctx.fillStyle = opts.bg || C.labelBg;
    ctx.fill();
    ctx.lineWidth = 1;
    ctx.strokeStyle = opts.border || C.labelBorder;
    ctx.stroke();
    let tx = px + padX;
    if (dot) {
      ctx.beginPath();
      ctx.arc(px + padX + 1.5, py + h / 2, 2.6, 0, Math.PI * 2);
      ctx.fillStyle = opts.tone || C.accent;
      ctx.fill();
      tx += 11;
    }
    ctx.fillStyle = opts.fg || C.labelText;
    ctx.textBaseline = 'middle';
    ctx.textAlign = 'left';
    ctx.fillText(text, tx, py + h / 2 + 0.6);
    ctx.restore();
    return { x: px, y: py, w, h };
  }

  function drawTonePill(text, x, y, tone, opts = {}) {
    return pill(text, x, y, { ...opts, dot: true, tone: C.accent, border: C.labelBorder });
  }

  function drawTrail(t) {
    const pts = state.trail;
    if (pts.length < 2) return;
    ctx.save();
    ctx.lineCap = 'round';
    ctx.shadowColor = C.inkShadow;
    ctx.shadowBlur = 5;
    for (let i = 1; i < pts.length; i++) {
      const a = pts[i - 1], b = pts[i];
      const age = t - b.t;
      const life = 460;
      if (age > life) continue;
      const alpha = (1 - age / life) * 0.42;
      ctx.beginPath();
      ctx.moveTo(a.x, a.y);
      ctx.lineTo(b.x, b.y);
      ctx.strokeStyle = rgba(C.accent, alpha);
      ctx.lineWidth = 1.2 + (1 - age / life) * 1.4;
      ctx.stroke();
    }
    ctx.restore();
  }

  function drawPointer(t) {
    const p = state.pointer;
    if (!p.hasPos || p.alpha <= 0.012) return;
    if (p.moving) {
      const u = p.duration <= 0 ? 1 : (t - p.start) / p.duration;
      if (u >= 1) { p.moving = false; p.x = p.tx; p.y = p.ty; }
      else {
        const pos = pointerPosAt(t);
        p.x = pos.x; p.y = pos.y;
        const last = state.trail[state.trail.length - 1];
        if (!last || Math.hypot(last.x - p.x, last.y - p.y) > 2.5) state.trail.push({ x: p.x, y: p.y, t });
      }
    } else { p.x = p.tx; p.y = p.ty; }
    state.trail = state.trail.filter((pt) => t - pt.t < 480);
    drawTrail(t);

    const a = p.alpha;
    const x = p.x, y = p.y;
    ctx.save();
    // soft halo
    const g = ctx.createRadialGradient(x, y, 0, x, y, 46);
    g.addColorStop(0, rgba(C.accent, 0.22 * a));
    g.addColorStop(0.55, rgba(C.accent, 0.07 * a));
    g.addColorStop(1, rgba(C.accent, 0));
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(x, y, 46, 0, Math.PI * 2);
    ctx.fill();
    // crosshair ticks (dark under-stroke keeps them readable on light screens)
    ctx.lineCap = 'round';
    for (let i = 0; i < 4; i++) {
      const ang = (i * Math.PI) / 2;
      const r1 = 18, r2 = p.moving ? 23 : 21;
      const x1 = x + Math.cos(ang) * r1, y1 = y + Math.sin(ang) * r1;
      const x2 = x + Math.cos(ang) * r2, y2 = y + Math.sin(ang) * r2;
      ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2);
      ctx.strokeStyle = rgba(C.inkShadow, 0.8 * a); ctx.lineWidth = 3.2; ctx.stroke();
      ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2);
      ctx.strokeStyle = rgba(C.accent, 0.8 * a); ctx.lineWidth = 1.2; ctx.stroke();
    }
    // orbit arc while travelling
    if (p.moving) {
      ctx.beginPath();
      ctx.arc(x, y, 24, t / 180, t / 180 + 1.45);
      ctx.strokeStyle = rgba(C.inkShadow, 0.8 * a);
      ctx.lineWidth = 4;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(x, y, 24, t / 180, t / 180 + 1.45);
      ctx.strokeStyle = rgba(C.accent, 0.85 * a);
      ctx.lineWidth = 1.7;
      ctx.stroke();
    }
    // main ring: ink shadow first, then the white ring
    ctx.beginPath();
    ctx.arc(x, y, 14, 0, Math.PI * 2);
    ctx.fillStyle = 'rgba(17,17,17,.22)';
    ctx.fill();
    ctx.strokeStyle = rgba(C.inkShadow, 0.9 * a);
    ctx.lineWidth = 5;
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(x, y, 14, 0, Math.PI * 2);
    ctx.strokeStyle = rgba(C.accent, a);
    ctx.lineWidth = 2.2;
    ctx.stroke();
    // center dot: dark fill with a white rim
    ctx.beginPath();
    ctx.arc(x, y, 3.4, 0, Math.PI * 2);
    ctx.fillStyle = rgba(C.ink, a);
    ctx.fill();
    ctx.strokeStyle = rgba(C.accent, a);
    ctx.lineWidth = 1.4;
    ctx.stroke();
    ctx.restore();

    // label pill
    if (p.label && t - p.labelAt < 2800) {
      const age = t - p.labelAt;
      const la = clamp(age / 160, 0, 1) * clamp((2800 - age) / 400, 0, 1);
      const label = p.label.length > 34 ? p.label.slice(0, 33) + '…' : p.label;
      const tw = (() => { ctx.save(); ctx.font = '650 12px "Manrope", system-ui, sans-serif'; const w = ctx.measureText(label).width; ctx.restore(); return w; })();
      let lx = x + 24;
      let anchor = 'left';
      if (lx + tw + 34 > W - 12) { lx = x - 24; anchor = 'right'; }
      const ly = y - 42;
      if (p.mode === 'click' || p.mode === 'drag' || p.mode === 'scroll') {
        pill(label, lx, ly, {
          anchor, fontSize: 12, mono: false, weight: 650, padX: 11, padY: 6,
          alpha: la * a, border: C.labelBorder, dot: true, tone: C.accent
        });
      }
    }
  }

  function drawReticles(t) {
    const keep = [];
    for (const r of state.reticles) {
      const age = t - r.start;
      if (age < 0) { keep.push(r); continue; }
      if (age > r.ttl) continue;
      const ap = easeOutCubic(clamp(age / 420, 0, 1));
      const fade = clamp((r.ttl - age) / 480, 0, 1);
      const alpha = ap * fade;
      const x = r.x, y = r.y;
      ctx.save();
      ctx.translate(x, y);
      // base ring (dark under-stroke + light ring)
      ctx.beginPath();
      ctx.arc(0, 0, 28, 0, Math.PI * 2);
      ctx.strokeStyle = rgba(C.inkShadow, 0.75 * alpha);
      ctx.lineWidth = 3.2;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(0, 0, 28, 0, Math.PI * 2);
      ctx.strokeStyle = rgba(C.accent, 0.34 * alpha);
      ctx.lineWidth = 1.2;
      ctx.stroke();
      // sweeping arc
      if (ap < 1 || r.clickedAt < 0) {
        ctx.lineCap = 'round';
        ctx.beginPath();
        ctx.arc(0, 0, 28, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * ap);
        ctx.strokeStyle = rgba(C.inkShadow, 0.85 * alpha);
        ctx.lineWidth = 5;
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(0, 0, 28, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * ap);
        ctx.strokeStyle = rgba(C.accent, 0.95 * alpha);
        ctx.lineWidth = 2.1;
        ctx.stroke();
      }
      // rotating dashed orbit
      ctx.save();
      ctx.rotate(t / 1400);
      ctx.setLineDash([2.5, 7]);
      ctx.beginPath();
      ctx.arc(0, 0, 35, 0, Math.PI * 2);
      ctx.strokeStyle = rgba(C.inkShadow, 0.6 * alpha);
      ctx.lineWidth = 3.2;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(0, 0, 35, 0, Math.PI * 2);
      ctx.strokeStyle = rgba(C.accent, 0.7 * alpha);
      ctx.lineWidth = 1.5;
      ctx.stroke();
      ctx.restore();
      // tick marks
      ctx.lineCap = 'round';
      ctx.setLineDash([]);
      for (let i = 0; i < 4; i++) {
        const ang = (i * Math.PI) / 2 + Math.PI / 4;
        const x1 = Math.cos(ang) * 32, y1 = Math.sin(ang) * 32;
        const x2 = Math.cos(ang) * 37.5, y2 = Math.sin(ang) * 37.5;
        ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2);
        ctx.strokeStyle = rgba(C.inkShadow, 0.75 * alpha); ctx.lineWidth = 3.2; ctx.stroke();
        ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(x2, y2);
        ctx.strokeStyle = rgba(C.accent, 0.75 * alpha); ctx.lineWidth = 1.2; ctx.stroke();
      }
      // click pulse
      if (r.clickedAt > 0) {
        const ca = clamp((t - r.clickedAt) / 380, 0, 1);
        if (ca < 1) {
          ctx.beginPath();
          ctx.arc(0, 0, 28 - 14 * easeOutCubic(ca), 0, Math.PI * 2);
          ctx.strokeStyle = rgba(C.inkShadow, 0.7 * (1 - ca));
          ctx.lineWidth = 4.4;
          ctx.stroke();
          ctx.beginPath();
          ctx.arc(0, 0, 28 - 14 * easeOutCubic(ca), 0, Math.PI * 2);
          ctx.strokeStyle = rgba(C.accent, 0.9 * (1 - ca));
          ctx.lineWidth = 2.2;
          ctx.stroke();
        }
      }
      ctx.restore();
      keep.push(r);
    }
    state.reticles = keep;
  }

  function drawRipples(t) {
    const keep = [];
    for (const rp of state.ripples) {
      const age = t - rp.t;
      if (age > 460) continue;
      keep.push(rp);
      const p = age / 420;
      const e = easeOutCubic(clamp(p, 0, 1));
      const fade = Math.pow(1 - clamp(p, 0, 1), 2);
      ctx.save();
      // central flash
      const fg = ctx.createRadialGradient(rp.x, rp.y, 0, rp.x, rp.y, 34);
      fg.addColorStop(0, rgba(C.accent, 0.18 * fade));
      fg.addColorStop(1, rgba(C.accent, 0));
      ctx.fillStyle = fg;
      ctx.beginPath();
      ctx.arc(rp.x, rp.y, 34, 0, Math.PI * 2);
      ctx.fill();
      // rings (dark under-stroke + light ring)
      ctx.beginPath();
      ctx.arc(rp.x, rp.y, 8 + 22 * e, 0, Math.PI * 2);
      ctx.strokeStyle = rgba(C.inkShadow, 0.75 * fade);
      ctx.lineWidth = 3.6 + 1.6 * fade;
      ctx.stroke();
      ctx.beginPath();
      ctx.arc(rp.x, rp.y, 8 + 22 * e, 0, Math.PI * 2);
      ctx.strokeStyle = rgba(C.accent, fade);
      ctx.lineWidth = 1.4 + 1.6 * fade;
      ctx.stroke();
      // tiny sparks
      for (const sp of rp.sparks) {
        const d = 8 + sp.v * e;
        const sx = rp.x + Math.cos(sp.a) * d;
        const sy = rp.y + Math.sin(sp.a) * d;
        ctx.beginPath();
        ctx.arc(sx, sy, sp.s * (1 - p * 0.6), 0, Math.PI * 2);
        ctx.fillStyle = rgba(C.accent, 0.75 * fade);
        ctx.fill();
      }
      ctx.restore();
    }
    state.ripples = keep;
  }

  function drawStrokes(t) {
    const keep = [];
    for (const s of state.strokes) {
      const age = t - s.start;
      if (age > s.ttl) continue;
      keep.push(s);
      const p = easeOutCubic(clamp(age / 300, 0, 1));
      const fade = clamp((s.ttl - age) / 500, 0, 1);
      ctx.save();
      const ex = s.from.x + (s.to.x - s.from.x) * p;
      const ey = s.from.y + (s.to.y - s.from.y) * p;
      ctx.lineCap = 'round';
      ctx.setLineDash([6, 6]);
      ctx.beginPath(); ctx.moveTo(s.from.x, s.from.y); ctx.lineTo(ex, ey);
      ctx.strokeStyle = rgba(C.inkShadow, 0.8 * fade); ctx.lineWidth = 4.6; ctx.stroke();
      ctx.beginPath(); ctx.moveTo(s.from.x, s.from.y); ctx.lineTo(ex, ey);
      ctx.strokeStyle = rgba(C.accent, 0.9 * fade); ctx.lineWidth = 2.2; ctx.stroke();
      ctx.restore();
    }
    state.strokes = keep;
  }

  function drawAnnotations(t) {
    const keep = [];
    for (const a of state.annotations) {
      const age = t - a.start;
      if (age < 0) { keep.push(a); continue; }
      if (age > a.ttl) continue;
      const sticky = a.ttl > 30000;
      const fadeOut = sticky ? 1 : clamp((a.ttl - age) / 600, 0, 1);
      const fadeIn = clamp(age / 180, 0, 1);
      const alpha = fadeIn * fadeOut;
      const p = easeOutCubic(clamp(age / a.dur, 0, 1));
      const col = toneColor(a.tone);
      ctx.save();
      ctx.globalAlpha = alpha;

      if (a.kind === 'box') {
        const r = Math.min(18, a.w / 4, a.h / 4);
        ctx.beginPath();
        if (ctx.roundRect) ctx.roundRect(a.x, a.y, a.w, a.h, r); else ctx.rect(a.x, a.y, a.w, a.h);
        ctx.fillStyle = rgba(C.inkShadow, 0.05);
        ctx.fill();
        const len = 2 * (a.w + a.h);
        ctx.lineJoin = 'round';
        ctx.save();
        ctx.beginPath();
        if (ctx.roundRect) ctx.roundRect(a.x, a.y, a.w, a.h, r); else ctx.rect(a.x, a.y, a.w, a.h);
        ctx.setLineDash([len * p, len]);
        ctx.strokeStyle = rgba(C.inkShadow, 0.85);
        ctx.lineWidth = 5.4;
        ctx.stroke();
        ctx.beginPath();
        if (ctx.roundRect) ctx.roundRect(a.x, a.y, a.w, a.h, r); else ctx.rect(a.x, a.y, a.w, a.h);
        ctx.setLineDash([len * p, len]);
        ctx.strokeStyle = rgba(C.accent, 0.95);
        ctx.lineWidth = 2.4;
        ctx.stroke();
        ctx.restore();
        if (p > 0.55) {
          const ca = clamp((p - 0.55) / 0.45, 0, 1);
          ctx.lineCap = 'round';
          const tick = 11;
          const corners = [
            [a.x, a.y, 1, 1], [a.x + a.w, a.y, -1, 1],
            [a.x, a.y + a.h, 1, -1], [a.x + a.w, a.y + a.h, -1, -1]
          ];
          for (const [cx, cy, sx, sy] of corners) {
            ctx.beginPath();
            ctx.moveTo(cx + sx * 4, cy + sy * (4 + tick * 0.6));
            ctx.lineTo(cx + sx * 4, cy + sy * 4);
            ctx.lineTo(cx + sx * (4 + tick), cy + sy * 4);
            ctx.strokeStyle = rgba(C.inkShadow, 0.8 * ca); ctx.lineWidth = 5; ctx.stroke();
            ctx.beginPath();
            ctx.moveTo(cx + sx * 4, cy + sy * (4 + tick * 0.6));
            ctx.lineTo(cx + sx * 4, cy + sy * 4);
            ctx.lineTo(cx + sx * (4 + tick), cy + sy * 4);
            ctx.strokeStyle = rgba(C.accent, 0.95 * ca); ctx.lineWidth = 2.4; ctx.stroke();
          }
        }
        if (a.label) {
          const ly = a.y > 44 ? a.y - 36 : a.y + a.h + 10;
          drawTonePill(a.label, clamp(a.x, 12, W - 220), ly, a.tone, { fontSize: 11.5 });
        }
      } else if (a.kind === 'circle') {
        // soft breathing halo
        const halo = 8 + Math.sin(t / 380 + a.seed) * 2.2;
        ctx.beginPath();
        ctx.arc(a.x, a.y, a.r + halo, 0, Math.PI * 2);
        ctx.fillStyle = rgba(C.inkShadow, 0.06);
        ctx.fill();
        // hand-drawn ring, stroked twice so it reads on light and dark screens
        const steps = 84;
        const maxI = Math.max(2, Math.floor(steps * p));
        const ringPath = () => {
          ctx.beginPath();
          for (let i = 0; i <= maxI; i++) {
            const th = -Math.PI / 2 + (i / steps) * Math.PI * 2 * 1.035;
            const rr = a.r * (1 + 0.018 * Math.sin(3 * th + a.seed) + 0.01 * Math.sin(7 * th + a.seed * 2));
            const px = a.x + Math.cos(th) * rr;
            const py = a.y + Math.sin(th) * rr;
            if (i === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
          }
        };
        ringPath();
        ctx.strokeStyle = rgba(C.inkShadow, 0.85);
        ctx.lineWidth = 5.6;
        ctx.lineCap = 'round';
        ctx.stroke();
        ringPath();
        ctx.strokeStyle = rgba(C.accent, 0.95);
        ctx.lineWidth = 2.5;
        ctx.stroke();
        if (p > 0.8) {
          const end = -Math.PI / 2 + Math.PI * 2 * 1.035;
          ctx.beginPath();
          ctx.arc(a.x, a.y, a.r * 0.985, end - 0.22, end + 0.05);
          ctx.strokeStyle = rgba(C.inkShadow, 0.75);
          ctx.lineWidth = 4.6;
          ctx.stroke();
          ctx.beginPath();
          ctx.arc(a.x, a.y, a.r * 0.985, end - 0.22, end + 0.05);
          ctx.strokeStyle = rgba(C.accent, 0.85);
          ctx.lineWidth = 2;
          ctx.stroke();
        }
        if (a.label) {
          const ly = clamp(a.y - a.r - 38, 10, H - 50);
          const lx = clamp(a.x + Math.min(a.r * 0.4, 60), 12, W - 40);
          drawTonePill(a.label, lx, ly, a.tone, { fontSize: 11.5, anchor: a.x > W - 240 ? 'right' : 'left' });
        }
      } else if (a.kind === 'arrow') {
        const dx = a.to.x - a.from.x, dy = a.to.y - a.from.y;
        const dist = Math.hypot(dx, dy) || 1;
        const bend = Math.min(70, dist * 0.18) * (Math.sin(a.seed) > 0 ? 1 : -1);
        const cx = (a.from.x + a.to.x) / 2 + (-dy / dist) * bend;
        const cy = (a.from.y + a.to.y) / 2 + (dx / dist) * bend;
        const len = dist * 1.12;
        ctx.lineCap = 'round';
        ctx.setLineDash([len * p, len]);
        ctx.beginPath(); ctx.moveTo(a.from.x, a.from.y); ctx.quadraticCurveTo(cx, cy, a.to.x, a.to.y);
        ctx.strokeStyle = rgba(C.inkShadow, 0.85); ctx.lineWidth = 5.4; ctx.stroke();
        ctx.beginPath(); ctx.moveTo(a.from.x, a.from.y); ctx.quadraticCurveTo(cx, cy, a.to.x, a.to.y);
        ctx.strokeStyle = rgba(C.accent, 0.95); ctx.lineWidth = 2.4; ctx.stroke();
        ctx.setLineDash([]);
        if (p > 0.82) {
          const head = clamp((p - 0.82) / 0.18, 0, 1);
          const ang = Math.atan2(a.to.y - cy, a.to.x - cx);
          const hl = 14 * head;
          ctx.lineJoin = 'round';
          ctx.beginPath();
          ctx.moveTo(a.to.x - Math.cos(ang - 0.5) * hl, a.to.y - Math.sin(ang - 0.5) * hl);
          ctx.lineTo(a.to.x, a.to.y);
          ctx.lineTo(a.to.x - Math.cos(ang + 0.5) * hl, a.to.y - Math.sin(ang + 0.5) * hl);
          ctx.strokeStyle = rgba(C.inkShadow, 0.85); ctx.lineWidth = 5.2; ctx.stroke();
          ctx.beginPath();
          ctx.moveTo(a.to.x - Math.cos(ang - 0.5) * hl, a.to.y - Math.sin(ang - 0.5) * hl);
          ctx.lineTo(a.to.x, a.to.y);
          ctx.lineTo(a.to.x - Math.cos(ang + 0.5) * hl, a.to.y - Math.sin(ang + 0.5) * hl);
          ctx.strokeStyle = rgba(C.accent, 0.95); ctx.lineWidth = 2.5; ctx.stroke();
        }
        if (a.label) {
          const mx = (a.from.x + 2 * cx + a.to.x) / 4;
          const my = (a.from.y + 2 * cy + a.to.y) / 4;
          drawTonePill(a.label, clamp(mx, 80, W - 80), clamp(my - 44, 10, H - 50), a.tone, { fontSize: 11.5, anchor: 'center' });
        }
      } else if (a.kind === 'text') {
        const sp = clamp(age / 260, 0, 1);
        const sc = 0.9 + 0.1 * easeOutCubic(sp);
        drawTonePill(a.text, clamp(a.x, 100, W - 100), clamp(a.y - 16, 10, H - 44), a.tone, {
          fontSize: 12, anchor: 'center', scale: sc, alpha: alpha
        });
      }
      ctx.restore();
      keep.push(a);
    }
    state.annotations = keep;
  }

  function drawExtras(t) {
    const p = state.pointer;
    if (state.typing) {
      const age = t - state.typing.t;
      if (age > 1800) state.typing = null;
      else if (p.hasPos) {
        const fade = clamp((1800 - age) / 380, 0, 1) * clamp(age / 120, 0, 1);
        const raw = state.typing.text.replace(/\s+/g, ' ');
        const text = raw.length > 30 ? raw.slice(0, 29) + '…' : raw;
        const tw = (() => { ctx.save(); ctx.font = '550 11px "Manrope", system-ui, sans-serif'; const w = ctx.measureText(text).width; ctx.restore(); return w; })();
        let lx = p.x + 22;
        let anchor = 'left';
        if (lx + tw + 50 > W - 10) { lx = p.x - 22; anchor = 'right'; }
        const typingText = OT('overlay.caption_typed', 'typing “{text}”', { text });
        pill(typingText, lx, p.y + 22, {
          anchor, fontSize: 11.5, mono: false, weight: 550, alpha: fade,
          border: C.labelBorder
        });
      }
    }
    if (state.keycap) {
      const age = t - state.keycap.t;
      if (age > 1500) state.keycap = null;
      else {
        const fade = clamp((1500 - age) / 350, 0, 1) * clamp(age / 120, 0, 1);
        const keys = state.keycap.keys.toUpperCase().replace(/\s+/g, '');
        const label = keys.replace(/\+/g, ' + ');
        ctx.save();
        ctx.globalAlpha = fade;
        ctx.font = '650 11.5px "Manrope", system-ui, sans-serif';
        const tw = ctx.measureText(label).width;
        const w = tw + 30, h = 32;
        const x = W - w - 24, y = 26;
        ctx.beginPath();
        if (ctx.roundRect) ctx.roundRect(x, y, w, h, 10); else ctx.rect(x, y, w, h);
        ctx.fillStyle = C.labelBg;
        ctx.fill();
        ctx.strokeStyle = C.labelBorder;
        ctx.lineWidth = 1;
        ctx.stroke();
        ctx.beginPath();
        ctx.arc(x + 13, y + h / 2, 2.6, 0, Math.PI * 2);
        ctx.fillStyle = C.accent;
        ctx.fill();
        ctx.fillStyle = C.labelText;
        ctx.textBaseline = 'middle';
        ctx.textAlign = 'left';
        ctx.fillText(label, x + 22, y + h / 2 + 0.6);
        ctx.restore();
      }
    }
  }

  function hasActive() {
    const p = state.pointer;
    const t = nowMs();
    return (
      (p.moving) ||
      (p.alpha > 0.012 || p.alphaTarget > 0) ||
      state.trail.length > 0 ||
      state.reticles.length > 0 ||
      state.annotations.length > 0 ||
      state.ripples.length > 0 ||
      state.strokes.length > 0 ||
      (state.typing && t - state.typing.t < 1800) ||
      (state.keycap && t - state.keycap.t < 1500)
    );
  }

  let fallbackTimer = null;
  function schedule() {
    if (rafId != null || fallbackTimer != null) return;
    rafId = requestAnimationFrame(() => {
      if (rafId == null) return;
      rafId = null;
      if (fallbackTimer != null) { clearTimeout(fallbackTimer); fallbackTimer = null; }
      tick();
    });
    // Some compositors throttle rAF on transparent/always-on-top windows.
    // A short timer fallback keeps cursor effects animating regardless.
    fallbackTimer = setTimeout(() => {
      fallbackTimer = null;
      if (rafId != null) { try { cancelAnimationFrame(rafId); } catch { /* ignore */ } rafId = null; }
      tick();
    }, 90);
  }

  function tick() {
    if (fallbackTimer != null) { clearTimeout(fallbackTimer); fallbackTimer = null; }
    if (rafId != null) { try { cancelAnimationFrame(rafId); } catch { /* ignore */ } rafId = null; }
    const t = nowMs();
    const p = state.pointer;
    // ease alpha
    p.alpha += (p.alphaTarget - p.alpha) * 0.16;
    if (p.alphaTarget <= 0.01 && p.alpha < 0.015) { p.alpha = 0; p.moving = false; state.trail = []; }
    try {
      ctx.clearRect(0, 0, W, H);
      if (state.active || hasActive()) {
        drawReticles(t);
        drawAnnotations(t);
        drawStrokes(t);
        drawRipples(t);
        drawPointer(t);
        drawExtras(t);
      }
    } catch (err) {
      console.error('overlay tick error', err);
    } finally {
      if (hasActive()) schedule();
    }
  }

  /* -------------------------------- events -------------------------------- */
  function ensureAwake() {
    if (!state.active) {
      state.active = true;
      if (!edge.dataset.tone) edge.dataset.tone = 'accent';
      edge.classList.add('active');
    }
  }

  function handleOverlay(event, d) {
    if (['pointer', 'click', 'drag', 'annotation', 'typing', 'key'].includes(event)) ensureAwake();
    switch (event) {
      case 'pointer':
        if (typeof d.x === 'number' && typeof d.y === 'number') {
          // Keep the screen calm: clear all transient callouts/targets so the
          // cursor is never buried under boxes, reticles or old ripples.
          state.annotations = state.annotations.filter((a) => a.ttl > 30000);
          state.reticles = [];
          state.ripples = [];
          state.pointer.alphaTarget = 1;
          startPointerMove(d.x, d.y, d.duration ?? 450, d.label || '', d.mode || 'click');
        }
        break;
      case 'click':
        addRipple((d.x / 1000) * W, (d.y / 1000) * H);
        schedule();
        break;
      case 'drag':
        if (Array.isArray(d.from) && Array.isArray(d.to)) {
          addStroke(d.from, d.to);
          state.pointer.alphaTarget = 1;
          startPointerMove(d.to[0], d.to[1], 300, 'Drag', 'move');
        }
        break;
      case 'annotation':
        state.annotations = state.annotations.filter((a) => a.ttl > 30000);
        addAnnotation(d.annotation);
        break;
      case 'clear':
        clearTransient(!!d.keepPointer);
        break;
      case 'caption':
        showCaption(d.text, d.ms);
        break;
      case 'typing':
        state.typing = { text: String(d.text || ''), t: nowMs() };
        schedule();
        break;
      case 'key':
        state.keycap = { keys: String(d.keys || ''), t: nowMs() };
        schedule();
        break;
      case 'banner':
        setBanner(d || {});
        break;
      case 'sessionEnd':
        state.active = false;
        edge.classList.remove('active');
        setBanner({});
        if (bannerVisible) bannerVisible = false;
        hideCaptionSoon(1100);
        state.pointer.alphaTarget = 0;
        state.typing = null;
        state.keycap = null;
        for (const a of state.annotations) if (a.ttl > 30000) a.ttl = 600;
        schedule();
        break;
      default:
        break;
    }
  }

  function handleSession(event, d) {
    switch (event) {
      case 'start':
        state.active = true;
        clearTransient(false);
        state.pointer.hasPos = false;
        state.pointer.moving = false;
        state.pointer.alpha = 0;
        state.pointer.alphaTarget = 0;
        state.pointer.label = '';
        hideCaption();
        setBanner({});
        edge.dataset.tone = 'accent';
        edge.classList.add('active');
        break;
      case 'status':
        if (d.status === 'handoff' || d.status === 'review') edge.dataset.tone = 'warn';
        else if (d.status === 'paused') edge.dataset.tone = 'paused';
        else if (d.status === 'error') edge.dataset.tone = 'warn';
        else if (['thinking', 'acting'].includes(d.status)) edge.dataset.tone = 'accent';
        break;
      case 'paused':
        edge.dataset.tone = 'paused';
        break;
      case 'resumed':
        edge.dataset.tone = 'accent';
        break;
      case 'error':
      case 'stopped':
        break;
      default:
        break;
    }
  }

  let captureHiddenTimer = null;
  let lastCaptureSeq = 0;
  function setCaptureHidden(hidden, seq) {
    if (typeof seq === 'number') {
      if (seq < lastCaptureSeq) return; // ignore stale restore/hide events
      lastCaptureSeq = seq;
    }
    document.documentElement.classList.toggle('capture-hidden', hidden);
    clearTimeout(captureHiddenTimer);
    if (hidden) {
      // Secondary safety net; native window opacity is the real hide.
      captureHiddenTimer = setTimeout(() => document.documentElement.classList.remove('capture-hidden'), 1600);
    }
  }
  window.__kestrelClearCapture = () => setCaptureHidden(false, lastCaptureSeq);

  if (api && api.onEvent) {
    api.onEvent(({ type, event, data }) => {
      try {
        if (type === 'overlay') handleOverlay(event, data || {});
        else if (type === 'session') handleSession(event, data || {});
        else if (type === 'ui' && event === 'capture') setCaptureHidden(!!(data && data.hidden), data && data.seq);
      } catch (err) {
        console.error('overlay event error', err);
      }
    });
  }

  window.addEventListener('resize', resize);
  resize();
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => schedule()).catch(() => {});
  // A slow heartbeat makes sure pending effects never stall if a frame is dropped.
  // Heartbeat + frame fallback: keep effects alive even if rAF stalls.
  setInterval(() => { if (hasActive()) schedule(); }, 180);
  if (window.KestrelTheme) {
    window.KestrelTheme.onChange(applyTheme);
    if (window.KestrelTheme.ready()) applyTheme();
  } else {
    applyTheme();
  }
})();
