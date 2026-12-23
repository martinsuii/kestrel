/*
 * Applies colours and copy from kestrel.yaml (delivered by the Rust side via
 * get_config) to CSS variables and any [data-copy] elements. Loaded before
 * the page scripts in console.html, overlay.html and demo.html.
 */
(() => {
  'use strict';
  const state = { colors: {}, copy: {}, ready: false, listeners: [] };

  const lookup = (root, path) => String(path || '').split('.').reduce((o, k) => (o == null ? undefined : o[k]), root);
  const fmt = (str, vars) => {
    if (!vars) return str;
    return String(str).replace(/\{(\w+)\}/g, (m, k) => (vars[k] !== undefined && vars[k] !== null ? String(vars[k]) : m));
  };

  function t(key, fallback, vars) {
    let v = lookup(state.copy, key);
    if (v === undefined || v === null) v = fallback !== undefined ? fallback : '';
    if (typeof v !== 'string') return v;
    return vars ? fmt(v, vars) : v;
  }

  function setVar(style, name, value) {
    if (value !== undefined && value !== null && value !== '') style.setProperty(name, String(value));
  }

  function applyColors(theme) {
    if (!theme) return;
    state.colors = theme;
    const app = theme.app || {};
    const ov = theme.overlay || {};
    const demo = theme.demo || {};
    const wb = theme.whiteboard || {};
    const st = document.documentElement.style;
    const scope = document.documentElement.dataset.themeScope || 'app';
    if (scope !== 'demo') {
    // Console window
    setVar(st, '--bg', app.background);
    setVar(st, '--surface', app.surface);
    setVar(st, '--surface-2', app.surface_raised);
    setVar(st, '--raised', app.surface_hover);
    setVar(st, '--ink', app.text);
    setVar(st, '--ink-2', app.text_secondary);
    setVar(st, '--muted', app.text_muted);
    setVar(st, '--faint', app.text_faint);
    setVar(st, '--line', app.border);
    setVar(st, '--line-2', app.border_strong);
    setVar(st, '--accent', app.accent);
    setVar(st, '--accent-ink', app.accent_text);
    setVar(st, '--danger', app.danger);
    setVar(st, '--radius', app.radius);
    // Keep legacy semantic aliases monochrome / tied to the accent.
    setVar(st, '--amber', app.accent);
    setVar(st, '--blue', app.accent);
    setVar(st, '--green', app.accent);

    // Overlay
    setVar(st, '--ov-ink', ov.ink);
    setVar(st, '--ov-ink-shadow', ov.ink_shadow);
    setVar(st, '--ov-label-bg', ov.label_background);
    setVar(st, '--ov-label-text', ov.label_text);
    setVar(st, '--ov-label-border', ov.label_border);
    setVar(st, '--ov-banner-bg', ov.banner_background);
    setVar(st, '--ov-banner-border', ov.banner_border);
    setVar(st, '--ov-banner-text', ov.banner_text);
    setVar(st, '--ov-banner-text-2', ov.banner_text_secondary);
    setVar(st, '--ov-caption-bg', ov.caption_background);
    setVar(st, '--ov-caption-border', ov.caption_border);
    setVar(st, '--ov-caption-text', ov.caption_text);
    setVar(st, '--ov-edge', ov.edge);
    setVar(st, '--ov-edge-handoff', ov.edge_handoff);
    setVar(st, '--ov-edge-paused', ov.edge_paused);
    }

    // Mock storefront in the demo
    setVar(st, '--demo-bg', demo.background);
    setVar(st, '--demo-card', demo.surface);
    setVar(st, '--demo-raised', demo.surface_raised);
    setVar(st, '--demo-ink', demo.text);
    setVar(st, '--demo-ink-2', demo.text_secondary);
    setVar(st, '--demo-muted', demo.text_muted);
    setVar(st, '--demo-line', demo.border);
    setVar(st, '--demo-accent', demo.accent);
    setVar(st, '--demo-accent-ink', demo.accent_text);
    setVar(st, '--demo-art-light', demo.art_light);
    setVar(st, '--demo-art-cream', demo.art_cream);
    setVar(st, '--demo-art-highlight', demo.art_highlight);
    setVar(st, '--demo-art-bread', demo.art_bread);
    setVar(st, '--demo-art-shadow', demo.art_bread_shadow);

    // Whiteboard window
    setVar(st, '--wb-bg', wb.background);
    setVar(st, '--wb-surface', wb.surface);
    setVar(st, '--wb-ink', wb.text);
    setVar(st, '--wb-ink-2', wb.text_secondary);
    setVar(st, '--wb-muted', wb.muted);
    setVar(st, '--wb-line', wb.line);
    setVar(st, '--wb-accent', wb.accent);
    setVar(st, '--wb-accent-ink', wb.accent_text);
  }

  function applyCopy(copy) {
    if (!copy) return;
    state.copy = copy;
    document.querySelectorAll('[data-copy]').forEach((el) => {
      const v = lookup(copy, el.dataset.copy);
      if (typeof v === 'string' || typeof v === 'number') el.textContent = String(v);
    });
    document.querySelectorAll('[data-copy-placeholder]').forEach((el) => {
      const v = lookup(copy, el.dataset.copyPlaceholder);
      if (typeof v === 'string') el.setAttribute('placeholder', v);
    });
    document.querySelectorAll('[data-copy-title]').forEach((el) => {
      const v = lookup(copy, el.dataset.copyTitle);
      if (typeof v === 'string') el.setAttribute('title', v);
    });
    document.querySelectorAll('[data-copy-aria]').forEach((el) => {
      const v = lookup(copy, el.dataset.copyAria);
      if (typeof v === 'string') el.setAttribute('aria-label', v);
    });
  }

  function translate(section, value) {
    const dict = state.copy && state.copy[section];
    if (dict && typeof dict === 'object' && Object.prototype.hasOwnProperty.call(dict, value)) return dict[value];
    return value;
  }

  function applyDictionary() {
    const dict = state.copy && state.copy.demo_store;
    if (!dict || typeof dict !== 'object') return;
    const scope = document.documentElement.dataset.themeScope || 'app';
    if (scope !== 'demo') return;
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT, {
      acceptNode(node) {
        const p = node.parentElement;
        if (!p) return NodeFilter.FILTER_REJECT;
        if (['SCRIPT', 'STYLE', 'NOSCRIPT'].includes(p.tagName)) return NodeFilter.FILTER_REJECT;
        return NodeFilter.FILTER_ACCEPT;
      }
    });
    let node;
    while ((node = walker.nextNode())) {
      const raw = node.nodeValue;
      const trimmed = raw.replace(/\s+/g, ' ').trim();
      if (!trimmed) continue;
      if (Object.prototype.hasOwnProperty.call(dict, trimmed)) {
        const lead = raw.match(/^\s*/)[0];
        const tail = raw.match(/\s*$/)[0];
        const next = String(dict[trimmed]);
        if (next !== trimmed) node.nodeValue = lead + next + tail;
      }
    }
    document.querySelectorAll('[placeholder], [title], [aria-label], [alt]').forEach((el) => {
      for (const attr of ['placeholder', 'title', 'aria-label', 'alt']) {
        const v = el.getAttribute(attr);
        if (v && Object.prototype.hasOwnProperty.call(dict, v)) {
          const next = String(dict[v]);
          if (next !== v) el.setAttribute(attr, next);
        }
      }
    });
  }

  function init(theme, copy) {
    applyColors(theme);
    applyCopy(copy);
    applyDictionary();
    state.ready = true;
    state.listeners.forEach((cb) => { try { cb(); } catch (err) { console.error(err); } });
  }

  function onChange(cb) {
    state.listeners.push(cb);
    if (state.ready) { try { cb(); } catch (err) { console.error(err); } }
  }

  window.KestrelTheme = {
    init,
    applyColors,
    applyCopy,
    translate,
    t,
    onChange,
    ready: () => state.ready,
    get colors() { return state.colors; },
    get copy() { return state.copy; }
  };

  // Pages other than the console (overlay, demo) apply the theme on their own
  // as soon as the Rust side answers. The console awaits the same config in
  // its init() before rendering, so it doesn't need this auto-fetch.
  if (window.__TAURI__ && !window.KESTREL_CONSOLE) {
    window.__TAURI__.core.invoke('get_config')
      .then((res) => { if (res && res.config) init(res.config.theme, res.config.copy); })
      .catch(() => {});
  }
})();
