# REPL changes handoff

Source: `/home/alex/src/newlang`.
`/home/alex/.claude/jobs/8d19ff31/tmp/web` contains copied server binaries, not source.
Work has stopped; no test server is running. The old `graph-web-v10` server was stopped.

## Changes

- Replaced custom panel dragging/splitters with locally bundled Golden Layout 2.6.0.
  Includes docking, tabs, resizing, maximising, saved layouts, a Panels menu to reopen
  closed panels, reset layout, and a mobile tab stack.
- Partial `match` expressions now produce `never` when no arm matches. Residual matches
  retain the domain guard; overlapping arms remain errors. An operator's `never` result
  does not fall back to the other operand. Explicit `NotMine` remains supported, but is
  no longer required. Removed its fallback arms from the units example and web Vec2 example.
- Behaviour fields no longer make their owning value empty merely because the behaviour
  is partial over its own arguments. Fixed dependency detection for nested shorthand
  references so computed template outputs are not mistaken for editable inputs.
- Added library types:
  ```graph
  Template: { text: Str, with: [_ for _ in Finite],
      value: (format & { text, with }).value };
  Html: Template & { content_type: "text/html" };
  ```
- Notebook previews follow these types: `page` shows data; `page.html` renders when it
  is an `Html` value. Plain `Template` renders text. Strings and structs merely containing
  an `html` field do not qualify. Runtime displays the value tree without previews.
- The plain page example now includes `page.html` as a notebook expression, HTML inputs
  named `page.name` / `page.count`, and derived outputs. Host event handlers connect form
  controls to Graph inputs; preview scripts remain disabled. Runtime edits also update
  notebook results. Bad questions do not break Runtime or other previews.
- Cell edits rerun after a short pause; requests are serialized. Previews patch existing
  DOM, preserve focus, and keep stable frame heights. Deleted cell results are released.

## Main files

- `crates/graph-web/src/{page2.html,lib.rs,notebook.rs,examples.rs}`
- `crates/graph-web/src/vendor/golden-layout/` (assets, license, rebuild notes)
- `crates/graph-web/examples/plain_page.graph`
- `crates/graph-compiler/src/book/{matching.rs,opfields.rs,strict.rs,library.rs,library.graph,view.rs,mod.rs}`
- `crates/graph/examples/units_book/units.graph`, `Language.md`, `README.md`
- Updated regression tests in compiler, graph, and graph-web; added Rust boundary coverage
  in `crates/graph/tests/total_door.rs`.

## Verification and running

Full workspace: **796 passed, 0 failed, 53 ignored**. Subsequent web example verification
also passed. The plain page passed repeated updates with a 512 MiB worker address-space
limit. Browser checks covered desktop/mobile interaction, typed previews, escaping,
focus/node preservation, stable frame height, docking, and panel reopening.

Tested copied build: `/home/alex/.claude/jobs/8d19ff31/tmp/web/graph-web-v11`.

```bash
cd /home/alex/.claude/jobs/8d19ff31/tmp/web
./graph-web-v11 0.0.0.0:8790
```

Or rebuild from source: `cargo run -p graph-web -- 0.0.0.0:8790`.
Open `http://192.168.0.136:8790` and select **Plain reactive HTML (inputs and outputs)**.

The repository already had extensive modified/untracked files before this work. No commits
were made; preserve that existing work. Optional next steps are review and exercising the
build in the user's normal browser; no known failing checks remain.
