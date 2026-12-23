// Kestrel's Playwright helper. One short-lived process per browser action;
// connects over CDP to Kestrel's own Chromium instance.
import fs from 'node:fs';
import { chromium } from 'playwright';

const raw = fs.readFileSync(0, 'utf8');
let cmd = {};
try { cmd = JSON.parse(raw || '{}'); } catch (e) { console.log(JSON.stringify({ ok: false, error: 'Bad helper command JSON' })); process.exit(0); }

function out(obj) { console.log(JSON.stringify(obj)); }
function clean(s, n = 90) { return String(s ?? '').replace(/\s+/g, ' ').trim().slice(0, n); }

const HARD_CLICK = [
  'place order', 'place your order', 'place my order', 'submit order', 'complete purchase', 'complete order',
  'confirm and pay', 'confirm payment', 'pay now', 'buy now', 'purchase now', 'order now', 'subscribe now',
  'confirm purchase', 'make payment', 'delete forever', 'permanently delete', 'delete account', 'close account',
];
const SENSITIVE_FIELD = /(password|passcode|one[- ]time|verification code|2fa|two[- ]factor|cvv|cvc|security code|card number|credit card|debit card|name on card|expiry|expiration|routing number|account number|iban|ssn|social security|seed phrase|recovery code|private key)/i;
const CARD_RE = /\b(?:\d[ -]*?){13,19}\b/;

if (cmd.action === 'check') {
  out({ ok: true, executable: chromium.executablePath() });
  process.exit(0);
}

async function snapshot(page) {
  const url = page.url();
  const title = await page.title().catch(() => '');
  let data = { elements: [], text: '' };
  try {
    data = await page.evaluate(() => {
      const sel = 'a,button,input,textarea,select,[role="button"],[role="link"],[role="checkbox"],[role="radio"],[role="tab"],[contenteditable="true"]';
      const nodes = Array.from(document.querySelectorAll(sel));
      const elements = [];
      let n = 0;
      for (const el of nodes) {
        const r = el.getBoundingClientRect();
        if (r.width < 2 || r.height < 2) continue;
        if (r.bottom < 0 || r.top > window.innerHeight * 2.5) continue;
        const st = getComputedStyle(el);
        if (st.visibility === 'hidden' || st.display === 'none' || Number(st.opacity) === 0) continue;
        const tag = el.tagName.toLowerCase();
        let role = el.getAttribute('role') || '';
        if (!role) {
          if (tag === 'a') role = 'link';
          else if (tag === 'button') role = 'button';
          else if (tag === 'select') role = 'combobox';
          else if (tag === 'textarea') role = 'textbox';
          else if (tag === 'input') {
            const t = (el.getAttribute('type') || 'text').toLowerCase();
            role = ['checkbox', 'radio', 'submit', 'button'].includes(t) ? t : 'textbox';
          } else role = 'control';
        }
        const name = String(el.getAttribute('aria-label') || el.getAttribute('title') || el.getAttribute('placeholder') || el.innerText || el.value || '').replace(/\s+/g, ' ').trim().slice(0, 90);
        if (!name && role === 'textbox') {
          const lbl = el.id ? document.querySelector(`label[for="${CSS.escape(el.id)}"]`) : null;
          if (lbl) name = lbl.innerText.trim().slice(0, 90);
        }
        const value = (tag === 'input' || tag === 'textarea' || tag === 'select') && typeof el.value === 'string' ? el.value.slice(0, 60) : '';
        const ref = 'k' + (++n);
        el.setAttribute('data-kestrel-ref', ref);
        const href = tag === 'a' ? String(el.href || '').slice(0, 140) : '';
        elements.push({ ref, role, name, value, href });
        if (n >= 70) break;
      }
      const text = String(document.body?.innerText || '').replace(/\s+/g, ' ').trim().slice(0, 1600);
      return { elements, text };
    });
  } catch (e) { data = { elements: [], text: '' }; }
  return { summary: `${title || 'Page'} — ${url}`, url, title, elements: data.elements, text: data.text };
}

async function main() {
  if (cmd.action === 'launch-check') { out({ ok: true }); return; }
  const port = Number(cmd.port || 0);
  if (!port) { out({ ok: false, error: 'No browser debugging port' }); return; }
  const browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`);
  const contexts = browser.contexts();
  const context = contexts[0] || await browser.newContext();
  const pages = context.pages();
  let page = pages[pages.length - 1] || await context.newPage();

  const act = String(cmd.action || '');
  const settle = async (ms = 280) => { try { await page.waitForTimeout(ms); } catch {} };
  const checkPageSafety = async () => {
    const raw = await page.locator('body').innerText().catch(() => '');
    const t = String(raw || '').toLowerCase().replace(/\s+/g, ' ');
    const sens = ['place order', 'place your order', 'submit order', 'complete purchase', 'confirm and pay', 'confirm payment', 'pay now',
      'payment method', 'payment option', 'delivery option', 'delivery options', 'delivery method', 'shipping option', 'shipping options',
      'choose delivery', 'select payment', 'choose payment', 'card number', 'cvv', 'security code'];
    const hit = sens.find((x) => t.includes(x));
    if (hit) throw new Error(`Blocked by Kestrel safety: the page looks like a checkout/delivery/payment step (“${hit}”). Hand off to the human instead of choosing options or entering details.`);
  };
  const refLoc = (ref) => {
    const r = String(ref || '');
    if (!/^k\d+$/.test(r)) throw new Error('Invalid element ref (use the latest snapshot ref like k12)');
    return page.locator(`[data-kestrel-ref="${r}"]`).first();
  };

  try {
    if (act === 'navigate') {
      let url = String(cmd.url || '').trim();
      if (!url) throw new Error('Missing url');
      if (!/^[a-z]+:\/\//i.test(url)) url = 'https://' + url;
      await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 25000 });
      await settle(450);
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'snapshot') {
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'click') {
      await checkPageSafety();
      const loc = refLoc(cmd.ref);
      const targetText = clean(await loc.evaluate((el) => `${el.innerText || ''} ${el.getAttribute('aria-label') || ''} ${el.getAttribute('title') || ''} ${el.value || ''}`).catch(() => '')).toLowerCase();
      if (HARD_CLICK.some((p) => targetText.includes(p))) {
        out({ ok: false, error: `Blocked by Kestrel safety: “${targetText.slice(0, 60)}” completes a payment/order/irreversible action. Hand off to the human.` });
        return;
      }
      await loc.click({ timeout: 8000 });
      await settle(350);
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'fill') {
      await checkPageSafety();
      const text = String(cmd.text ?? '');
      const info = await refLoc(cmd.ref).evaluate((el) => ({
        type: String(el.getAttribute('type') || '').toLowerCase(),
        ac: String(el.getAttribute('autocomplete') || '').toLowerCase(),
        label: `${el.getAttribute('name') || ''} ${el.getAttribute('placeholder') || ''} ${el.getAttribute('aria-label') || ''} ${el.id || ''}`,
      })).catch(() => ({ type: '', ac: '', label: '' }));
      if (info.type === 'password' || info.ac.startsWith('cc-') || SENSITIVE_FIELD.test(info.label) || SENSITIVE_FIELD.test(text)) {
        out({ ok: false, error: 'Blocked by Kestrel safety: that looks like a password/payment/identity field or secret; the human must handle it.' });
        return;
      }
      if (CARD_RE.test(text)) {
        out({ ok: false, error: 'Blocked by Kestrel safety: card-like numbers are not entered by the agent.' });
        return;
      }
      await refLoc(cmd.ref).fill(text, { timeout: 8000 });
      await settle(180);
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'select') {
      await checkPageSafety();
      await refLoc(cmd.ref).selectOption(String(cmd.value ?? ''), { timeout: 8000 });
      await settle(250);
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'press') {
      await page.keyboard.press(String(cmd.key || 'Enter'));
      await settle(300);
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'scroll') {
      const dy = Number(cmd.dy || 600);
      await page.evaluate((d) => window.scrollBy(0, d), dy);
      await settle(250);
      out({ ok: true, result: await snapshot(page) });
      return;
    }
    if (act === 'back') { await page.goBack({ waitUntil: 'domcontentloaded', timeout: 15000 }).catch(() => {}); await settle(350); out({ ok: true, result: await snapshot(page) }); return; }
    if (act === 'forward') { await page.goForward({ waitUntil: 'domcontentloaded', timeout: 15000 }).catch(() => {}); await settle(350); out({ ok: true, result: await snapshot(page) }); return; }
    if (act === 'reload') { await page.reload({ waitUntil: 'domcontentloaded', timeout: 20000 }).catch(() => {}); await settle(450); out({ ok: true, result: await snapshot(page) }); return; }
    if (act === 'tabs') {
      const list = pages.map((p, i) => ({ index: i, url: p.url(), title: '' }));
      for (const t of list) { try { t.title = await pages[t.index].title(); } catch {} }
      out({ ok: true, result: { summary: 'Tabs: ' + list.map((t) => `[${t.index}] ${t.title || t.url}`).join(' | '), url: page.url(), title: await page.title().catch(() => ''), elements: [], text: list.map((t) => `[${t.index}] ${t.title || t.url}`).join('\n') } });
      return;
    }
    if (act === 'new_tab') {
      const np = await context.newPage();
      if (cmd.url) {
        let url = String(cmd.url).trim();
        if (!/^[a-z]+:\/\//i.test(url)) url = 'https://' + url;
        await np.goto(url, { waitUntil: 'domcontentloaded', timeout: 25000 }).catch(() => {});
      } else {
        await np.goto('about:blank').catch(() => {});
      }
      await np.waitForTimeout(300);
      out({ ok: true, result: await snapshot(np) });
      return;
    }
    if (act === 'close_tab') {
      const idx = Number(cmd.index ?? pages.length - 1);
      if (pages[idx] && pages.length > 1) await pages[idx].close();
      const p2 = pages.filter((p, i) => i !== idx)[0] || page;
      out({ ok: true, result: await snapshot(p2) });
      return;
    }
    if (act === 'close') {
      try { await browser.close(); } catch {}
      out({ ok: true, result: { summary: 'Closed Kestrel browser', elements: [], text: '' } });
      return;
    }
    out({ ok: false, error: `Unknown browser action: ${act}` });
  } catch (e) {
    out({ ok: false, error: String(e && e.message ? e.message : e).slice(0, 500) });
  }
}

main().catch((e) => { out({ ok: false, error: String(e && e.message ? e.message : e).slice(0, 500) }); process.exit(0); });
