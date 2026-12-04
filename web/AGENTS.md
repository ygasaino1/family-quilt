# web

The user interface: plain JS modules, HTML and CSS. No framework, no bundler, no build step, nothing loaded from the
network. Read the root `AGENTS.md` first.

- **It is compiled into the binary** (`crates/server/src/ui/web.rs`). After editing, rebuild `family-app` (or set
  `FAMILY_WEB_DIR` to serve from disk while you work).
- **Every visible string goes through `t(key)`** and the English table `locales/en.json` is the source. Add the key
  there. `node web/tests/keys.mjs` fails on a missing key, and the `qps` pseudo-language makes untranslated or
  truncated text easy to spot.
- **Data goes into the page through `textContent` (the `h()` helper in `dom.js`), never `innerHTML`.**
- **The server's JSON is a contract.** The UI reads search cards (`id`, `name`) and a person's links (`id`, `role`,
  `other_id`, `other_name`, `kind`, `subtype`, `status`). `crates/server/tests/agent_door.rs`
  (`links_have_one_shape_and_the_ui_reads_fields_that_exist`) pins those fields and fails if a rename leaves this code
  reading something that is gone. Change both sides together.
- **Users are elderly and non-technical:** plain-language labels and errors (no jargon, no HTTP codes), click targets of
  at least 44 px, keyboard navigation, a confirmation before anything destructive, undo where feasible. Keep working when
  browser storage is unavailable (`prefs.js` does).
- **The quilt follows the original GeneaQuilts** (`geometry.js`, `quilt.js`, `view.js`). Ask the owner before adding
  symbols or colours or changing how a row or column is drawn.
- **Tests:** `node web/tests/keys.mjs` and the browser suite `web/tests/e2e.mjs` (needs a built `family-app` and
  Playwright; see the root file). Add a check for any new screen or panel, and keep the console free of errors: the suite
  fails on any.
