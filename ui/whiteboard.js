(() => {
  'use strict';
  const api = window.kestrel;
  const $ = (id) => document.getElementById(id);
  const board = $('wbBoard');
  const svg = $('wbSvg');
  const nodes = $('wbNodes');
  const empty = $('wbEmpty');
  const titleEl = $('wbTitle');
  const NS = 'http://www.w3.org/2000/svg';

  const T = (key, fallback, vars) => (window.KestrelTheme ? window.KestrelTheme.t(key, fallback, vars) : (fallback !== undefined ? fallback : ''));
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const num = (v, d) => { const n = Number(v); return Number.isFinite(n) ? n : d; };
  const escText = (v) => String(v ?? '');
  const cleanExpr = (v) => {
    let s = String(v ?? '').trim();
    if (s.startsWith('$$') && s.endsWith('$$') && s.length > 4) s = s.slice(2, -2);
    else if (s.startsWith('$') && s.endsWith('$') && s.length > 2) s = s.slice(1, -1);
    else if (s.startsWith('\\[') && s.endsWith('\\]')) s = s.slice(2, -2);
    else if (s.startsWith('\\(') && s.endsWith('\\)')) s = s.slice(2, -2);
    return s.trim();
  };

  let current = { title: 'Whiteboard', elements: [] };
  let lastElements = [];

  function svgNode(tag, attrs = {}) {
    const el = document.createElementNS(NS, tag);
    for (const [k, v] of Object.entries(attrs)) {
      if (v !== undefined && v !== null) el.setAttribute(k, String(v));
    }
    return el;
  }

  function makeDefs() {
    const defs = svgNode('defs');
    for (const [id, cls] of [['wbArrow', 'wb-marker-ink'], ['wbArrowMuted', 'wb-marker-muted']]) {
      const marker = svgNode('marker', {
        id, viewBox: '0 0 10 10', refX: 8.2, refY: 5,
        markerWidth: 7, markerHeight: 7, orient: 'auto-start-reverse', markerUnits: 'strokeWidth'
      });
      const path = svgNode('path', { d: 'M 0.5 0.8 L 9.5 5 L 0.5 9.2 z', class: cls });
      marker.appendChild(path);
      defs.appendChild(marker);
    }
    return defs;
  }

  function anim(el, delayMs, animate) {
    if (animate) {
      el.style.animationDelay = `${Math.max(0, Math.round(delayMs))}ms`;
      el.style.visibility = 'visible';
    } else {
      el.style.animation = 'none';
      el.style.opacity = '1';
      el.style.clipPath = 'none';
    }
  }

  // Progressive stroke drawing for SVG paths and outlines.
  function drawStroke(el, animate, delay = 0, dur = 720) {
    if (!animate) {
      el.style.opacity = '1';
      return;
    }
    if (el.classList.contains('wb-stroke-dashed')) {
      el.classList.add('wb-fade-svg');
      el.style.animationDelay = `${Math.round(delay)}ms`;
      return;
    }
    let len = 0;
    try { len = typeof el.getTotalLength === 'function' ? el.getTotalLength() : 0; } catch { len = 0; }
    if (!len || typeof el.animate !== 'function') {
      el.classList.add('wb-fade-svg');
      el.style.animationDelay = `${Math.round(delay)}ms`;
      return;
    }
    el.style.strokeDasharray = `${len}`;
    el.style.strokeDashoffset = `${len}`;
    try {
      const a = el.animate(
        [{ strokeDashoffset: len }, { strokeDashoffset: 0 }],
        { duration: dur, delay: Math.max(0, delay), easing: 'cubic-bezier(.32,.72,.3,1)', fill: 'both' }
      );
      const settle = () => {
        el.style.strokeDasharray = '';
        el.style.strokeDashoffset = '0';
        el.style.opacity = '1';
        try { a.cancel(); } catch { /* ignore */ }
      };
      if (a.finished && typeof a.finished.then === 'function') a.finished.then(settle).catch(settle);
      else a.onfinish = settle;
    } catch {
      el.style.strokeDashoffset = '0';
    }
  }

  function addFadeSvg(el, delay) {
    el.classList.add('wb-fade-svg');
    el.style.animationDelay = `${Math.max(0, Math.round(delay))}ms`;
  }

  function textNode(cls, text, x, y, opts = {}) {
    const el = document.createElement('div');
    el.className = `wb-el ${cls}${opts.write ? ' wb-write' : ''}`;
    el.textContent = escText(text);
    el.style.left = `${x}px`;
    el.style.top = `${y}px`;
    if (opts.fontSize) el.style.fontSize = `${clamp(opts.fontSize, 9, 140)}px`;
    if (opts.weight) el.style.fontWeight = String(clamp(opts.weight, 100, 800));
    if (opts.width) el.style.width = `${opts.width}px`;
    if (opts.maxWidth) el.style.maxWidth = `${opts.maxWidth}px`;
    if (opts.align === 'left') el.classList.add('align-left');
    if (opts.tone === 'muted') el.classList.add('tone-muted');
    if (opts.tone === 'strong') el.classList.add('tone-strong');
    anim(el, opts.delay || 0, opts.animate !== false);
    return el;
  }

  function mapX(v, W) { return (clamp(num(v, 500), -200, 1200) / 1000) * W; }
  function mapY(v, H) { return (clamp(num(v, 500), -200, 1200) / 1000) * H; }

  function renderElement(el, relIdx, W, H, animate, wrap) {
    if (!el || typeof el !== 'object') return;
    let type = String(el.type || '').toLowerCase();
    if (!type) {
      if (el.latex !== undefined || el.formula !== undefined || el.expression !== undefined) type = 'latex';
      else if (el.text !== undefined || el.label !== undefined) type = 'text';
      else return;
    }
    const x = mapX(el.x ?? el.cx, W);
    const y = mapY(el.y ?? el.cy, H);
    const tone = el.tone === 'muted' ? 'muted' : el.tone === 'strong' ? 'strong' : '';
    const size = num(el.size ?? el.fontSize, 0);
    const base = 240 + (animate ? relIdx * 400 : 0);

    switch (type) {
      case 'text': {
        const txt = el.text ?? el.label ?? el.content ?? '';
        if (!String(txt).trim()) return;
        const opts = {
          fontSize: size || 20, weight: num(el.weight, tone === 'strong' ? 700 : 500),
          align: el.align === 'left' ? 'left' : 'center', tone, delay: base, animate: animate !== false,
          write: true
        };
        const rawW = num(el.w ?? el.width, 0);
        if (rawW > 0) opts.width = (rawW / 1000) * W;
        const node = textNode('wb-text', txt, x, y, opts);
        if (el.italic) node.style.fontStyle = 'italic';
        if (el.serif) node.style.fontFamily = 'var(--serif)';
        wrap.appendChild(node);
        return;
      }
      case 'latex':
      case 'math':
      case 'formula': {
        const expr = cleanExpr(el.latex ?? el.expr ?? el.expression ?? el.formula ?? el.text ?? '');
        if (!expr) return;
        const node = document.createElement('div');
        node.className = 'wb-el wb-latex wb-write';
        node.style.left = `${x}px`;
        node.style.top = `${y}px`;
        node.style.fontSize = `${clamp(size || 30, 10, 120)}px`;
        if (el.align === 'left') node.classList.add('align-left');
        if (tone === 'muted') node.style.color = 'var(--wb-muted)';
        if (window.katex && typeof window.katex.render === 'function') {
          try {
            window.katex.render(expr, node, {
              throwOnError: false,
              displayMode: el.display !== false,
              strict: 'ignore',
              trust: false
            });
          } catch {
            node.innerHTML = '';
            const fb = document.createElement('span');
            fb.className = 'wb-latex-fallback';
            fb.textContent = expr;
            node.appendChild(fb);
          }
        } else {
          const fb = document.createElement('span');
          fb.className = 'wb-latex-fallback';
          fb.textContent = expr;
          node.appendChild(fb);
        }
        anim(node, base + 60, animate !== false);
        wrap.appendChild(node);
        return;
      }
      case 'box':
      case 'rect':
      case 'rectangle':
      case 'rounded': {
        const w = Math.max(16, (clamp(num(el.w ?? el.width, 260), 20, 1000) / 1000) * W);
        const h = Math.max(14, (clamp(num(el.h ?? el.height, 110), 16, 1000) / 1000) * H);
        const rx = clamp(num(el.radius ?? el.rx, Math.min(18, Math.min(w, h) * 0.18)), 0, Math.min(w, h) / 2);
        const g = svgNode('g');
        if (el.fill !== 'none') {
          const fill = svgNode('rect', {
            x: x - w / 2, y: y - h / 2, width: w, height: h, rx,
            class: `wb-fill-surface`
          });
          if (animate) addFadeSvg(fill, base + 320);
          g.appendChild(fill);
        }
        const stroke = svgNode('rect', {
          x: x - w / 2, y: y - h / 2, width: w, height: h, rx,
          class: `wb-stroke ${el.dashed ? 'wb-stroke-dashed' : ''}${tone === 'muted' ? ' wb-stroke-muted' : ''}`
        });
        g.appendChild(stroke);
        svg.appendChild(g);
        drawStroke(stroke, animate, base, 820);
        const label = el.label ?? el.text ?? el.content ?? '';
        if (String(label).trim()) {
          const node = textNode('wb-box-label', label, x, y, {
            fontSize: size || 17, weight: num(el.weight, 600), width: Math.max(30, w - 16),
            tone: tone || '', delay: base + 620, animate: animate !== false, write: true
          });
          wrap.appendChild(node);
        }
        return;
      }
      case 'circle':
      case 'ellipse': {
        const m = Math.min(W, H);
        let rxp, ryp;
        if (el.rx !== undefined || el.ry !== undefined) {
          rxp = (clamp(num(el.rx, 80), 5, 500) / 1000) * W;
          ryp = (clamp(num(el.ry, 80), 5, 500) / 1000) * H;
        } else {
          const r = clamp(num(el.r ?? el.radius, 70), 3, 500);
          rxp = (r / 1000) * m;
          ryp = (r / 1000) * m;
        }
        rxp = Math.max(8, rxp); ryp = Math.max(8, ryp);
        const g = svgNode('g');
        if (el.fill !== 'none') {
          const fill = svgNode('ellipse', { cx: x, cy: y, rx: rxp, ry: ryp, class: 'wb-fill-surface' });
          if (animate) addFadeSvg(fill, base + 320);
          g.appendChild(fill);
        }
        const stroke = svgNode('ellipse', {
          cx: x, cy: y, rx: rxp, ry: ryp,
          class: `wb-stroke ${el.dashed ? 'wb-stroke-dashed' : ''}${tone === 'muted' ? ' wb-stroke-muted' : ''}`
        });
        g.appendChild(stroke);
        svg.appendChild(g);
        drawStroke(stroke, animate, base, 840);
        const label = el.label ?? el.text ?? '';
        if (String(label).trim()) {
          const node = textNode('wb-box-label', label, x, y, {
            fontSize: size || 16, weight: num(el.weight, 600), width: Math.max(24, rxp * 1.7),
            tone: tone || '', delay: base + 600, animate: animate !== false, write: true
          });
          wrap.appendChild(node);
        }
        return;
      }
      case 'arrow':
      case 'line': {
        const from = Array.isArray(el.from) ? el.from : Array.isArray(el.start) ? el.start : [el.x1 ?? 200, el.y1 ?? 500];
        const to = Array.isArray(el.to) ? el.to : Array.isArray(el.end) ? el.end : [el.x2 ?? 800, el.y2 ?? 500];
        if (from.length < 2 || to.length < 2) return;
        const x1 = mapX(from[0], W), y1 = mapY(from[1], H);
        const x2 = mapX(to[0], W), y2 = mapY(to[1], H);
        const dx = x2 - x1, dy = y2 - y1;
        const dist = Math.hypot(dx, dy) || 1;
        const curved = el.curved === true || el.curve === true;
        let cx = (x1 + x2) / 2, cy = (y1 + y2) / 2;
        if (curved) {
          const bend = clamp(dist * 0.16, 12, 70) * (num(el.bend, 1) >= 0 ? 1 : -1);
          cx += (-dy / dist) * bend;
          cy += (dx / dist) * bend;
        }
        const g = svgNode('g');
        const cls = `wb-stroke ${tone === 'muted' ? 'wb-stroke-muted' : ''} ${el.dashed ? 'wb-stroke-dashed' : ''}`.trim();
        const path = svgNode('path', {
          d: curved ? `M ${x1} ${y1} Q ${cx} ${cy} ${x2} ${y2}` : `M ${x1} ${y1} L ${x2} ${y2}`,
          class: cls
        });
        g.appendChild(path);
        svg.appendChild(g);
        const dur = 780;
        drawStroke(path, animate, base, dur);
        if (type === 'arrow') {
          const marker = tone === 'muted' ? 'url(#wbArrowMuted)' : 'url(#wbArrow)';
          if (animate && !el.dashed) {
            setTimeout(() => { try { path.setAttribute('marker-end', marker); } catch { /* ignore */ } }, Math.max(0, base + dur * 0.72));
          } else {
            path.setAttribute('marker-end', marker);
          }
        }
        const label = el.label ?? el.text ?? '';
        if (String(label).trim()) {
          const mx = curved ? 0.25 * x1 + 0.5 * cx + 0.25 * x2 : (x1 + x2) / 2;
          const my = curved ? 0.25 * y1 + 0.5 * cy + 0.25 * y2 : (y1 + y2) / 2;
          const lab = document.createElement('div');
          lab.className = 'wb-edge-label wb-el';
          lab.textContent = String(label);
          lab.style.left = `${mx}px`;
          lab.style.top = `${my}px`;
          lab.style.transform = 'translate(-50%, -50%)';
          anim(lab, base + dur * 0.55, animate !== false);
          wrap.appendChild(lab);
        }
        return;
      }
      case 'note': {
        const text = el.text ?? el.label ?? el.content ?? '';
        if (!String(text).trim()) return;
        const w = (clamp(num(el.w ?? el.width, 260), 80, 800) / 1000) * W;
        const h = (clamp(num(el.h ?? el.height, 140), 60, 600) / 1000) * H;
        const node = document.createElement('div');
        node.className = 'wb-el wb-note';
        node.textContent = String(text);
        node.style.left = `${x}px`;
        node.style.top = `${y}px`;
        node.style.width = `${w}px`;
        node.style.minHeight = `${h}px`;
        if (size) node.style.fontSize = `${clamp(size, 10, 60)}px`;
        anim(node, base, animate !== false);
        wrap.appendChild(node);
        return;
      }
      case 'draw':
      case 'path':
      case 'stroke': {
        const pts = Array.isArray(el.points) ? el.points : [];
        if (pts.length < 2) return;
        const d = pts.map((p, i) => `${i === 0 ? 'M' : 'L'} ${mapX(p[0], W)} ${mapY(p[1], H)}`).join(' ') + (el.closed ? ' Z' : '');
        const g = svgNode('g');
        const path = svgNode('path', {
          d,
          class: `wb-stroke ${tone === 'muted' ? 'wb-stroke-muted' : ''}`,
          'stroke-width': clamp(num(el.width ?? el.strokeWidth, 2.4), 1, 8)
        });
        g.appendChild(path);
        svg.appendChild(g);
        drawStroke(path, animate, base, 680);
        return;
      }
      case 'mindmap': {
        drawMindmap(el, relIdx, W, H, animate, wrap);
        return;
      }
      default: {
        if (el.latex !== undefined) renderElement({ ...el, type: 'latex' }, relIdx, W, H, animate, wrap);
        else if (el.text !== undefined) renderElement({ ...el, type: 'text' }, relIdx, W, H, animate, wrap);
      }
    }
  }

  function drawMindmap(el, relIdx, W, H, animate, wrap) {
    const cx = mapX(el.x ?? 500, W);
    const cy = mapY(el.y ?? 520, H);
    const centerText = String(el.center ?? el.label ?? el.text ?? el.topic ?? 'Mind map');
    const rawBranches = Array.isArray(el.branches) ? el.branches : [];
    const branches = rawBranches.map((b) => {
      if (typeof b === 'string') return { label: b, children: [] };
      if (!b || typeof b !== 'object') return { label: '', children: [] };
      const childrenRaw = Array.isArray(b.children) ? b.children : [];
      return {
        label: String(b.label ?? b.text ?? b.name ?? ''),
        children: childrenRaw.map((c) => typeof c === 'string' ? c : String(c?.label ?? c?.text ?? c?.name ?? ''))
      };
    }).filter((b) => b.label);
    const N = Math.max(1, branches.length);
    const marginX = Math.min(120, W * 0.14);
    const marginY = Math.min(74, H * 0.12);
    const clampX = (v) => clamp(v, marginX, W - marginX);
    const clampY = (v) => clamp(v, marginY, H - marginY);
    const rx = W * (N <= 2 ? 0.28 : 0.31);
    const ry = H * (N <= 2 ? 0.26 : 0.31);
    const base = 240 + (animate ? relIdx * 400 : 0);

    const branchPositions = [];
    branches.forEach((b, i) => {
      const angle = -Math.PI / 2 + (i * 2 * Math.PI) / N + (el.rotate ? (num(el.rotate, 0) * Math.PI) / 180 : 0);
      branchPositions.push({
        x: clampX(cx + Math.cos(angle) * rx),
        y: clampY(cy + Math.sin(angle) * ry),
        angle
      });
    });

    // Center → branch connectors draw first.
    branches.forEach((b, i) => {
      const bp = branchPositions[i];
      const mx = (cx + bp.x) / 2, my = (cy + bp.y) / 2;
      const perpX = -(bp.y - cy), perpY = bp.x - cx;
      const plen = Math.hypot(perpX, perpY) || 1;
      const bend = Math.min(36, plen * 0.08) * (Math.sin(i * 2.1 + 0.7) >= 0 ? 1 : -1);
      const qx = mx + (perpX / plen) * bend, qy = my + (perpY / plen) * bend;
      const path = svgNode('path', {
        d: `M ${cx} ${cy} Q ${qx} ${qy} ${bp.x} ${bp.y}`,
        class: 'wb-connector'
      });
      svg.appendChild(path);
      drawStroke(path, animate, base + 260 + i * 170, 600);
    });

    // Branch → child connectors + positions.
    const childPlans = [];
    branches.forEach((b, i) => {
      const bp = branchPositions[i];
      const dx = bp.x - cx, dy = bp.y - cy;
      const len = Math.hypot(dx, dy) || 1;
      const ux = dx / len, uy = dy / len;
      const pxv = -uy, pyv = ux;
      const n = b.children.length;
      const branchAppear = base + 260 + i * 170 + 540;
      b.children.forEach((child, j) => {
        if (!child) return;
        const out = 78 + (j % 2) * 6;
        const side = (j - (n - 1) / 2) * 58;
        const chx = clampX(bp.x + ux * out + pxv * side);
        const chy = clampY(bp.y + uy * out + pyv * side);
        const mx = (bp.x + chx) / 2, my = (bp.y + chy) / 2;
        const bend = Math.min(22, Math.hypot(chx - bp.x, chy - bp.y) * 0.12) * (j % 2 === 0 ? 1 : -1);
        const qx = mx + pxv * bend, qy = my + pyv * bend;
        const path = svgNode('path', {
          d: `M ${bp.x} ${bp.y} Q ${qx} ${qy} ${chx} ${chy}`,
          class: 'wb-connector',
          'stroke-width': 1.4
        });
        svg.appendChild(path);
        const connDelay = branchAppear + 60 + j * 130;
        drawStroke(path, animate, connDelay, 440);
        childPlans.push({ text: child, x: chx, y: chy, delay: connDelay + 360 });
      });
    });

    const centerNode = document.createElement('div');
    centerNode.className = 'wb-node center wb-el';
    centerNode.textContent = centerText;
    centerNode.style.left = `${cx}px`;
    centerNode.style.top = `${cy}px`;
    centerNode.style.maxWidth = `${Math.min(250, W * 0.3)}px`;
    anim(centerNode, base, animate !== false);
    wrap.appendChild(centerNode);

    branches.forEach((b, i) => {
      const bp = branchPositions[i];
      const node = document.createElement('div');
      node.className = 'wb-node wb-el';
      node.textContent = b.label;
      node.style.left = `${bp.x}px`;
      node.style.top = `${bp.y}px`;
      node.style.maxWidth = `${Math.min(210, W * 0.24)}px`;
      anim(node, base + 260 + i * 170 + 540, animate !== false);
      wrap.appendChild(node);
    });

    childPlans.forEach((cp) => {
      const node = document.createElement('div');
      node.className = 'wb-node child wb-el';
      node.textContent = cp.text;
      node.style.left = `${cp.x}px`;
      node.style.top = `${cp.y}px`;
      node.style.maxWidth = `${Math.min(170, W * 0.2)}px`;
      anim(node, cp.delay, animate !== false);
      wrap.appendChild(node);
    });
  }

  function elementsEqual(a, b) {
    try { return JSON.stringify(a) === JSON.stringify(b); } catch { return false; }
  }

  function render(data, opts = {}) {
    if (!data || typeof data !== 'object') return;
    const nextEls = Array.isArray(data.elements) ? data.elements : [];
    const nextTitle = String(data.title || T('whiteboard.title', 'Whiteboard'));
    const wantAnimate = opts.animate !== false;
    let animateFrom = 0;
    let prefix = false;
    if (wantAnimate && lastElements.length && nextEls.length >= lastElements.length) {
      prefix = lastElements.every((e, i) => elementsEqual(e, nextEls[i]));
      if (prefix) animateFrom = lastElements.length;
    }
    if (wantAnimate && prefix && animateFrom === nextEls.length) {
      // Same board re-sent (or delayed sync): do not replay the drawing.
      current = { title: nextTitle, elements: nextEls };
      titleEl.textContent = nextTitle;
      document.title = `${nextTitle} — Kestrel`;
      return;
    }

    current = { title: nextTitle, elements: nextEls };
    lastElements = nextEls;
    titleEl.textContent = nextTitle;
    document.title = `${nextTitle} — Kestrel`;
    const W = Math.max(1, board.clientWidth);
    const H = Math.max(1, board.clientHeight);
    svg.setAttribute('viewBox', `0 0 ${W} ${H}`);
    svg.innerHTML = '';
    nodes.innerHTML = '';
    svg.appendChild(makeDefs());
    empty.hidden = nextEls.length > 0;
    if (nextEls.length === 0) {
      const et = $('wbEmptyText');
      if (et) et.textContent = T('whiteboard.empty', "Kestrel's whiteboard — ask it to draw or explain something.");
      return;
    }
    nextEls.forEach((el, i) => {
      const isNew = wantAnimate && i >= animateFrom;
      const rel = isNew ? i - animateFrom : 0;
      renderElement(el, rel, W, H, isNew, nodes);
    });
  }

  let resizeTimer = null;
  function onResize() {
    clearTimeout(resizeTimer);
    resizeTimer = setTimeout(() => {
      if (current && current.elements.length) render(current, { animate: false });
    }, 140);
  }

  function init() {
    const closeBtn = $('wbClose');
    if (closeBtn) {
      closeBtn.addEventListener('click', async () => {
        try { await api.closeWhiteboard(); } catch { /* already closing */ }
      });
    }
    if (api) {
      if (api.onEvent) {
        api.onEvent((payload) => {
          const { type, event, data } = payload || {};
          if (type === 'whiteboard' && event === 'render') {
            const animate = data?.animate !== false;
            render(data || {}, { animate });
          }
        });
      }
      api.whiteboardState().then((st) => {
        if (!st || typeof st !== 'object') return;
        const stEls = Array.isArray(st.elements) ? st.elements : [];
        if (stEls.length === 0 && lastElements.length === 0) {
          titleEl.textContent = st.title || T('whiteboard.title', 'Whiteboard');
          document.title = `${titleEl.textContent} — Kestrel`;
          render({ title: titleEl.textContent, elements: [] }, { animate: false });
          return;
        }
        if (elementsEqual(lastElements, stEls)) return;
        render({ ...st, elements: stEls }, { animate: true });
      }).catch(() => {});
    }
    window.addEventListener('resize', onResize);
    if (window.ResizeObserver) {
      try { new ResizeObserver(onResize).observe(board); } catch { /* ignore */ }
    }
    if (document.fonts && document.fonts.ready) {
      document.fonts.ready.then(() => { if (current && current.elements.length) render(current, { animate: false }); }).catch(() => {});
    }
  }

  init();
})();
