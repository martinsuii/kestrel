# Browser skill (Kestrel's own Playwright Chromium)

Use these tools for ALL web/browser tasks. Kestrel controls its own managed
Chromium through Playwright DOM actions — no OCR, no grid, no OS mouse/keyboard.
System browsers (Chrome/Firefox/etc.) are not used.

Workflow:
1. `browser_navigate {url}` opens/navigates the active tab. It returns a fresh snapshot.
2. After every action you get a page snapshot: current URL/title, a numbered list
   of interactive elements with refs like `[k12] button "Add to cart"`, and visible text.
3. Click/fill/select by ref (never by coordinates). Refs are refreshed after every
   action, so always use the refs from the latest snapshot.
4. If a click changes the page, read the snapshot and continue. If nothing changes,
   do not repeat the same ref — take a fresh snapshot and pick a different target.
5. Never complete payments, place orders, choose delivery/payment options, enter
   passwords/card/identity details, or send messages without the human. Stop with
   `handoff` and use overlay annotations to show the user what to do.

Tools:
- `{"type":"browser_navigate","url":"https://example.com"}`
- `{"type":"browser_snapshot"}`
- `{"type":"browser_click","ref":"k12"}`
- `{"type":"browser_fill","ref":"k4","text":"hello"}` (fills an input/textarea)
- `{"type":"browser_select","ref":"k6","value":"express"}`
- `{"type":"browser_press","key":"Enter"}` (Enter, Escape, Tab, ArrowDown, etc.)
- `{"type":"browser_scroll","dy":600}` (positive scrolls down)
- `{"type":"browser_back"}` / `{"type":"browser_forward"}` / `{"type":"browser_reload"}`
- `{"type":"browser_tabs"}` lists open tabs; `{"type":"browser_new_tab","url":"..."}`;
  `{"type":"browser_close_tab","index":1}`
- `{"type":"browser_close"}` closes Kestrel's managed browser.

Safety remains enforced locally: checkout/payment/delivery-option screens and hard
buttons (Place Order, Pay now, etc.) and sensitive fields (password, card, CVV, SSN)
are blocked or handed off to the human. The managed Chromium window stays visible so
the user can take over at any time.
