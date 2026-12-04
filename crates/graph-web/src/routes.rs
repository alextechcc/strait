//! What each request is answered with (`App::handle`), and the page and the files it loads.

use super::*;

impl App {
    /// Answers one request.
    pub fn handle(&self, req: &Request) -> Response {
        let path = (req.method.as_str(), req.path.as_str());
        let page = |body: &str| Response {
            status: 200,
            content_type: "text/html; charset=utf-8",
            body: body.to_string(),
            set_session: None,
            download: None,
            cache: false,
        };
        match path {
            ("GET", "/") => return page(PAGE),
            // a page on events, clicked in a cell's output (`live.rs`)
            ("GET", "/live.js") => return Response { content_type: JS, ..Response::plain(200, crate::live::SCRIPT) },
            ("GET", path) if path.starts_with("/vendor/") => {
                return match VENDOR.iter().find(|(p, _, _)| *p == path) {
                    Some((_, content_type, body)) => Response {
                        content_type,
                        cache: true,
                        ..Response::plain(200, body)
                    },
                    None => Response::not_found(),
                };
            }
            // the vendored files a cell's page (in its sandboxed frame) and a plot load
            // (docs/notes/NOTEBOOK_OUTPUTS.md): no credentials needed, cached
            ("GET", path) if path.starts_with("/assets/") => {
                return match graph_html::assets::get(&path["/assets/".len()..]) {
                    Some(a) => Response {
                        content_type: a.content_type,
                        cache: true,
                        ..Response::plain(200, &String::from_utf8_lossy(a.bytes))
                    },
                    None => Response::not_found(),
                };
            }
            // the tabs a library opens when it is included: it and the files it includes
            ("GET", "/api/library_tabs") => {
                let q = form(&req.query);
                return match examples::library_tabs(get(&q, "name").unwrap_or("")) {
                    Some(tabs) => Response::json(json!({ "tabs": tabs.into_iter()
                        .map(|(name, cells)| json!({ "name": name, "cells": cells }))
                        .collect::<Vec<_>>() })),
                    None => Response::json(json!({ "error": "no such library" })),
                };
            }
            // the prelude: the library every program has, as its source (a read-only tab)
            ("GET", "/api/prelude") => {
                return Response::json(json!({
                    "name": "prelude.graph",
                    "text": graph_compiler::book::library::LIBRARY_SOURCE,
                }))
            }
            // the libraries a notebook can include, each with its one line
            ("GET", "/api/libraries") => return Response::json(docs::libraries()),
            // the book of the language (the Book panel): its contents, a page with its
            // includes resolved, a search (`book.rs`)
            ("GET", "/api/book/summary") => return Response::json(crate::book::summary()),
            ("GET", "/api/book/page") => {
                let q = form(&req.query);
                let path = get(&q, "path").unwrap_or("");
                return match crate::book::page_json(path) {
                    Some(v) => Response::json(v),
                    None => Response {
                        status: 404,
                        ..Response::json(json!({ "path": path, "error": "the book has no such page" }))
                    },
                };
            }
            ("GET", "/api/book/search") => {
                let q = form(&req.query);
                return Response::json(crate::book::search_json(get(&q, "q").unwrap_or("")));
            }
            // the book of a library, from its doc comments
            ("GET", "/api/docs") => {
                let q = form(&req.query);
                let file = get(&q, "file").unwrap_or(docs::BUILT_IN);
                return match docs::library_text(file) {
                    Some(t) => Response::json(docs::book_json(file, t)),
                    None => Response::json(json!({ "file": file, "error": "no such library" })),
                };
            }
            // the book of a tab, from its text as the page has it
            ("POST", "/api/docs") => {
                let f = form(&req.body);
                let file = get(&f, "file").unwrap_or("");
                let text = get(&f, "text").unwrap_or("");
                if text.len() > self.limits.max_program {
                    return Response::json(json!({ "file": file, "error": "the file is too long" }));
                }
                return Response::json(docs::book_json(file, text));
            }
            // the page before the notebook, kept while the new one settles
            ("GET", "/api/library") => {
                let groups: Vec<Value> = library::GROUPS
                    .iter()
                    .map(|(id, title)| json!({ "id": id, "title": title }))
                    .collect();
                let entries: Vec<Value> = library::ENTRIES
                    .iter()
                    .map(|e| json!({ "group": e.group, "name": e.name, "give": e.give, "read": e.read, "about": e.about, "example": e.example }))
                    .collect();
                return Response::json(json!({ "groups": groups, "entries": entries }));
            }
            ("GET", "/api/examples") => {
                return Response::json(
                    json!({ "examples": examples::EXAMPLES.iter().map(|e| json!({ "id": e.id, "title": e.title })).collect::<Vec<_>>() }),
                )
            }
            ("GET", "/api/example") => {
                let q = form(&req.query);
                let id = get(&q, "id").unwrap_or("");
                return match examples::example_notebook(id) {
                    // `cells`: each cell's text as the file has it (the prose as its `//!`
                    // lines, which a code cell reads as comments); `notebook`: the cells as
                    // the notebook writes them, `{ code }` or `{ code, type: "markdown" }`
                    Some(cells) => Response::json(json!({
                        "cells": cells.iter().map(|c| c.as_written()).collect::<Vec<_>>(),
                        "notebook": cells.iter().map(|c| if c.markdown {
                            json!({ "code": c.code, "type": "markdown" })
                        } else {
                            json!({ "code": c.code })
                        }).collect::<Vec<_>>(),
                        "tabs": examples::example_tabs(id).unwrap_or_default().into_iter()
                            .map(|(name, cells)| json!({ "name": name, "cells": cells }))
                            .collect::<Vec<_>>(),
                    })),
                    None => Response::json(json!({ "error": "no such example" })),
                };
            }
            // the notebooks folder (`files.rs`): its notebooks, and one opened as cells
            ("GET", "/api/files") => return self.list_files(),
            ("GET", "/api/files/open") => return self.open_file(get(&form(&req.query), "name").unwrap_or("")),
            // a save is the page's own: it names a session the server keeps (whose cookie a
            // page of another site does not send), and needs no compile, so no session's lock
            ("POST", "/api/files/save") => return self.save_file(req),
            _ => {}
        }
        // an event of a page on events takes only that page's lock (`live.rs`)
        if path == ("POST", "/api/page_event") {
            let live = req.session.as_ref().and_then(|id| lock(&self.sessions).get(id).map(|k| k.live.clone()));
            return match live {
                Some(live) => self.page_event(&live, &form(&req.body)),
                None => Response::json(json!({ "error": "no session: run the notebook" })),
            };
        }
        let changes = matches!(
            path,
            (
                "POST",
                "/api/line" | "/api/units" | "/api/reset" | "/api/run" | "/api/notebook" | "/api/runner"
            )
        );
        let (id, session, cancels) = match self.session(req, changes) {
            Ok(x) => x,
            Err(r) => return r,
        };
        // a newer edit or request makes an older one still running or waiting worthless: it
        // is cancelled, and answered "content modified" (`cancel.rs`)
        let lane = crate::cancel::Lane::of(path.0, path.1).filter(|_| self.limits.cancel);
        let ticket = lane.map(|l| (l, cancels.begin(l)));
        // one request of a session at a time
        let mut s = lock(&session);
        let wanted = || ticket.is_none_or(|(l, n)| cancels.wanted(l, n));
        let _asking = ticket.map(|(l, n)| crate::cancel::asking(cancels.clone(), l, n));
        let mut resp = if !wanted() { crate::cancel::content_modified() } else { match path {
            ("GET", "/api/session") => {
                Response::json(json!({ "typed": s.repl.typed(), "units": s.units }))
            }
            ("POST", "/api/line") => self.line(&mut s, &form(&req.body)),
            ("POST", "/api/units") => self.units(&mut s, get(&form(&req.body), "on") == Some("1")),
            ("GET", "/api/runner") => self.runner(id.as_deref(), &mut s, &[]),
            ("POST", "/api/runner") => self.runner(id.as_deref(), &mut s, &form(&req.body)),
            ("POST", "/api/reset") => {
                if let Some(id) = &id {
                    self.runners.forget(id);
                }
                // the pages on events stay the ones the session's clicks reach (the
                // sessions' table holds the same lock): emptied, not made anew
                let live = s.live.clone();
                *s = Session::new();
                lock(&live).pages.clear();
                s.live = live;
                Response::json(json!({ "ok": true }))
            }
            ("GET", "/api/runners") => self.runners(&s),
            ("GET", "/api/flow") => self.flow(&mut s, &form(&req.query)),
            ("POST", "/api/flow") => self.flow(&mut s, &form(&req.body)),
            ("POST", "/api/run") => self.run(&mut s, &form(&req.body)),
            ("GET", "/api/steps") => self.steps(&s, get(&form(&req.query), "name").unwrap_or("")),
            ("GET", "/api/rust") => self.rust(&mut s),
            ("GET", "/api/rust_for") => {
                let q = form(&req.query);
                let name = get(&q, "name").unwrap_or("").to_string();
                self.rust_for(&mut s, &name)
            }
            ("GET", "/api/notebook") => Response::json(json!({
                "cells": s.cells.iter().map(|c| match s.markdown.get(&c.id) {
                    Some(text) => json!({ "id": c.id, "code": text, "type": "markdown" }),
                    None if s.docs_shown.contains(&c.id) => json!({ "id": c.id, "code": c.code, "docs": true }),
                    None => json!({ "id": c.id, "code": c.code }),
                }).collect::<Vec<_>>(),
                // (a page on events as it is now)
                "results": s.cells.iter().filter_map(|c| {
                    let mut r = s.outputs.get(&c.id).cloned()?;
                    if let Some((html, log)) = lock(&s.live).pages.get(&c.id).map(|l| (l["html"].clone(), l["log"].clone())) {
                        r["state"] = json!(crate::live::state_text(&log));
                        r["html"] = html.clone();
                        r["bundle"]["text/html"] = html;
                    }
                    Some(r)
                }).collect::<Vec<_>>(),
                "tabs": tabs_json(&s.tabs),
            })),
            ("POST", "/api/notebook") => {
                let f = form(&req.body);
                if let Some(tabs) = get(&f, "tabs") {
                    match tabs_of(tabs) {
                        Ok(t) => s.tabs = t,
                        Err(e) => return Response::json(json!({ "error": e })),
                    }
                }
                self.notebook(&mut s, get(&f, "cells").unwrap_or("[]"), get(&f, "asks").unwrap_or("[]"), get(&f, "only_asks") == Some("1"))
            }
            // a cell's text laid out by the language's layout (book: Style), when the laid out
            // text means the same; else `error` says why it is left as it is
            ("POST", "/api/format") => {
                let f = form(&req.body);
                let code = get(&f, "code").unwrap_or("");
                if code.len() > self.limits.max_program {
                    return Response::json(json!({ "error": "the text is too long" }));
                }
                // (a cell is laid out as a notebook's: its last `;`, or its lack, and its
                // commands as they are)
                if !graph_syntax::notebook::reads(code) {
                    return Response::json(json!({ "error": "the cell does not read as code yet" }));
                }
                match graph_syntax::notebook::format(code) {
                    Ok(laid) => {
                        let laid = if code.ends_with('\n') { laid } else { laid.trim_end_matches('\n').to_string() };
                        Response::json(json!({ "code": laid }))
                    }
                    Err(why) => Response::json(json!({ "error": why })),
                }
            }
            ("GET", "/api/tree") => {
                let q = form(&req.query);
                self.tree(&mut s, get(&q, "given").unwrap_or("[]"), get(&q, "asks").unwrap_or("[]"), get(&q, "loaded_key").unwrap_or(""))
            }
            ("GET", "/api/export") => {
                let mut r = Response::plain(200, &s.repl.program_text());
                r.download = Some("session.graph".into());
                r
            }
            ("POST", "/api/definition") => self.definition(&s, &form(&req.body)),
            ("POST", "/api/inspect") => self.inspect(&s, &form(&req.body)),
            // every name the notebook sees, each in its group, with what uses it (the Docs pane)
            ("POST", "/api/outline") => self.outline(&s, &form(&req.body)),
            // the language's own tools (`tools.rs`)
            ("POST", "/api/diagnostics") => self.tool_job(&s, "diagnostics", &form(&req.body)),
            ("POST", "/api/symbols") => self.tool_job(&s, "symbols", &form(&req.body)),
            ("POST", "/api/complete_at") => self.tool_job(&s, "complete_at", &form(&req.body)),
            ("GET", "/api/defs") => self.defs(&s, get(&form(&req.query), "of").unwrap_or("")),
            ("GET", "/api/complete") => {
                let q = form(&req.query);
                let pos = get(&q, "pos")
                    .and_then(|p| p.parse().ok())
                    .unwrap_or(usize::MAX);
                self.complete(&s, get(&q, "line").unwrap_or(""), pos)
            }
            _ => Response::not_found(),
        } };
        // (one that a newer request made worthless while it ran, whatever its job gave)
        if !wanted() {
            resp = crate::cancel::content_modified();
        }
        if req.session.as_deref() != id.as_deref() {
            resp.set_session = id;
        }
        resp
    }

    /// The notebooks folder, or the answer that there is none.
    fn folder(&self) -> Result<&crate::files::Notebooks, Response> {
        self.notebooks.as_deref().ok_or_else(|| Response {
            status: 404,
            ..Response::json(json!({ "error": "this server has no notebooks folder", "code": "E-NO-FOLDER" }))
        })
    }

    /// `/api/files`: the folder's notebooks, the newest first (`name`, `modified`: the
    /// version a save names, `modified_ms`, `size`).
    pub(crate) fn list_files(&self) -> Response {
        let folder = match self.folder() {
            Ok(f) => f,
            Err(r) => return r,
        };
        match folder.list() {
            Ok(list) => Response::json(json!({
                "dir": folder.dir().to_string_lossy(),
                "files": list.iter().map(|e| json!({ "name": e.name, "modified": e.modified, "modified_ms": e.modified_ms, "size": e.size })).collect::<Vec<_>>(),
            })),
            Err(e) => file_error(&e),
        }
    }

    /// `/api/files/open?name=`: a notebook as `/api/example` gives an example (`cells` as
    /// written, `notebook`, and the `tabs` of the libraries it includes), with its
    /// `modified`, the version a save of it names.
    pub(crate) fn open_file(&self, name: &str) -> Response {
        let folder = match self.folder() {
            Ok(f) => f,
            Err(r) => return r,
        };
        match folder.read(name) {
            Ok((text, modified)) => {
                let cells = graph_syntax::notebook::cells(&text);
                Response::json(json!({
                    "name": name,
                    "modified": modified,
                    "cells": cells.iter().map(|c| examples::ExampleCell { code: c.text.clone(), markdown: c.markdown }.as_written()).collect::<Vec<_>>(),
                    "notebook": cells.iter().map(|c| if c.markdown {
                        json!({ "code": c.text, "type": "markdown" })
                    } else {
                        json!({ "code": c.text })
                    }).collect::<Vec<_>>(),
                    "tabs": examples::included_libraries(&text).into_iter()
                        .map(|(name, cells)| json!({ "name": name, "cells": cells }))
                        .collect::<Vec<_>>(),
                }))
            }
            Err(e) => file_error(&e),
        }
    }

    /// `/api/files/save`: the notebook's cells (`cells`: JSON `[{ code, type? }]`, else the
    /// session's) written as `.notebook` text (`graph_syntax::notebook::text`) to `name`.
    /// `modified`: the version the page opened (empty for a name it has not opened);
    /// `overwrite=1`: write whatever is there. `tabs`: the names of the page's tabs, to say
    /// which the file does not keep (a library's tab opens again from its `include`).
    pub(crate) fn save_file(&self, req: &Request) -> Response {
        let folder = match self.folder() {
            Ok(f) => f,
            Err(r) => return r,
        };
        let session = req.session.as_ref().and_then(|id| lock(&self.sessions).get(id).map(|k| k.session.clone()));
        let Some(session) = session else {
            return Response {
                status: 403,
                ..Response::json(json!({ "error": "no session: run the notebook, then save", "code": "E-NO-SESSION" }))
            };
        };
        let f = form(&req.body);
        let name = get(&f, "name").unwrap_or("");
        let cells: Vec<graph_syntax::notebook::Cell> = match get(&f, "cells") {
            Some(text) => match serde_json::from_str::<Value>(text) {
                Ok(Value::Array(a)) => a
                    .iter()
                    .map(|c| graph_syntax::notebook::Cell {
                        markdown: c["type"] == "markdown",
                        text: c["code"].as_str().unwrap_or("").to_string(),
                    })
                    .collect(),
                _ => return Response { status: 400, ..Response::json(json!({ "error": "cells is a JSON list of { code, type }" })) },
            },
            None => {
                let s = lock(&session);
                s.cells
                    .iter()
                    .map(|c| match s.markdown.get(&c.id) {
                        Some(md) => graph_syntax::notebook::Cell { markdown: true, text: md.clone() },
                        None => graph_syntax::notebook::Cell { markdown: false, text: c.code.clone() },
                    })
                    .collect()
            }
        };
        let text = notebook_text(&cells);
        let opened = get(&f, "modified").filter(|m| !m.is_empty());
        match folder.write(name, &text, opened, get(&f, "overwrite") == Some("1")) {
            Ok(modified) => {
                let tabs: Vec<String> = get(&f, "tabs").and_then(|t| serde_json::from_str(t).ok()).unwrap_or_default();
                let unsaved: Vec<&String> = tabs.iter().filter(|t| !examples::LIBRARIES.contains(&t.as_str())).collect();
                Response::json(json!({ "ok": true, "name": name, "modified": modified, "size": text.len(), "unsaved_tabs": unsaved }))
            }
            Err(e) => file_error(&e),
        }
    }

    /// Does a job with the session's tabs, the files its cells may include by name, and the
    /// folder the language's tools keep the library's outline in (`tools.rs`; made on a thread
    /// of its own the first time, meanwhile the questions take the Rust path).
    pub(crate) fn job_for(&self, s: &Session, mut job: Value) -> Result<Value, String> {
        job["tabs"] = json!(s.tabs.iter().map(|t| json!([t.name, t.text()])).collect::<Vec<_>>());
        if matches!(job["job"].as_str(), Some("definition" | "inspect" | "diagnostics" | "symbols" | "complete_at")) && self.tools_ready() {
            job["tools_dir"] = json!(self.tools.dir.to_string_lossy());
        }
        self.job_warm(s.warm, job)
    }

    /// A question only the language's tools answer (`tools.rs`): `diagnostics`, `symbols`, or
    /// `complete_at` (with `cell` and `offset`), about the cells (`cells`: JSON `[{ id, code }]`).
    pub(crate) fn tool_job(&self, s: &Session, kind: &str, f: &[(String, String)]) -> Response {
        let cells: Value = match get(f, "cells").map(serde_json::from_str) {
            Some(Ok(v @ Value::Array(_))) => v,
            _ => return Response::json(json!({ "error": "cells is a JSON list of { id, code }" })),
        };
        let size: usize = cells.as_array().map_or(0, |a| a.iter().map(|c| c["code"].as_str().map_or(0, str::len)).sum());
        if size + s.repl.base().len() > self.limits.max_program {
            return Response::json(json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }));
        }
        if !self.tools_ready() {
            return Response::json(json!({ "error": "the language's tools are being made ready", "code": "E-TOOLS" }));
        }
        let num = |k: &str| get(f, k).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        let job = json!({ "job": kind, "base": s.repl.base(), "cells": cells, "cell": num("cell"), "offset": num("offset") });
        match self.job_for(s, job) {
            Ok(v) => Response::json(v),
            Err(e) if e == graph_compiler::book::cancel::CONTENT_MODIFIED => crate::cancel::content_modified(),
            Err(e) => Response::json(json!({ "error": e })),
        }
    }

    pub(crate) fn too_big(&self, s: &Session, extra: usize) -> Option<Response> {
        if s.repl.program_text().len() + extra > self.limits.max_program {
            return Some(Response::json(
                json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }),
            ));
        }
        None
    }

    pub(crate) fn line(&self, s: &mut Session, f: &[(String, String)]) -> Response {
        let line = get(f, "line").unwrap_or("").to_string();
        if let Some(r) = self.too_big(s, line.len()) {
            return r;
        }
        let job =
            json!({ "job": "line", "base": s.repl.base(), "typed": s.repl.typed(), "line": line });
        match self.job_for(s, job) {
            Ok(v) => {
                s.repl = crate::repl_of(s.repl.base(), strs(&v["typed"]));
                Response::json(json!({ "output": v["output"], "typed": s.repl.typed() }))
            }
            Err(e) => {
                Response::json(json!({ "output": format!("error: {e}"), "typed": s.repl.typed() }))
            }
        }
    }

    pub(crate) fn units(&self, s: &mut Session, on: bool) -> Response {
        let base = if on { units() } else { "" };
        match self.job_for(s, json!({ "job": "units", "base": base, "typed": s.repl.typed() })) {
            Ok(_) => {
                s.repl = crate::repl_of(base, s.repl.typed().to_vec());
                s.units = on;
                Response::json(json!({ "ok": true, "units": on }))
            }
            Err(e) => Response::json(json!({ "ok": false, "error": e })),
        }
    }

    pub(crate) fn runners(&self, s: &Session) -> Response {
        match self.job_for(s, json!({ "job": "runners", "src": s.repl.program_text() })) {
            Ok(list) => Response::json(json!({ "runners": list })),
            Err(e) => Response::json(json!({ "runners": [], "error": e })),
        }
    }

    /// Runs a struct with the inputs given: the program compiled again with
    /// `__run: name: { inputs }` (section 13: running is giving more), each output read.
    pub(crate) fn run(&self, s: &mut Session, f: &[(String, String)]) -> Response {
        let name = get(f, "name").unwrap_or("").to_string();
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_') || name.is_empty() {
            return Response::json(json!({ "error": "no such struct" }));
        }
        // inputs: `in.<path>` = text, `kind.<path>` = kind; outputs to read: `out` (several)
        let mut values = Vec::new();
        for (k, v) in f {
            if let Some(path) = k.strip_prefix("in.") {
                if v.trim().is_empty() {
                    continue;
                }
                let kind = get(f, &format!("kind.{path}")).unwrap_or("value");
                values.push((
                    path.split('.').map(|x| x.to_string()).collect::<Vec<_>>(),
                    literal(kind, v),
                ));
            }
        }
        let pick = |key: &str| -> Vec<String> {
            f.iter()
                .filter(|(k, _)| k == key)
                .map(|(_, v)| v.clone())
                .collect()
        };
        let given = if values.is_empty() {
            name.clone()
        } else {
            format!("{name}: {}", nested(&values))
        };
        let src = format!("{}\n__run: {given};\n", s.repl.program_text());
        if src.len() > self.limits.max_program {
            return Response::json(json!({ "error": "the program is too big" }));
        }
        let pairs = |v: &Value| -> Vec<(String, String)> {
            v.as_array()
                .map(|a| {
                    a.iter()
                        .map(|p| {
                            (
                                p[0].as_str().unwrap_or("").to_string(),
                                p[1].as_str().unwrap_or("").to_string(),
                            )
                        })
                        .collect()
                })
                .unwrap_or_default()
        };
        match self
            .job_for(s, json!({ "job": "run", "src": src, "outs": pick("out") }))
        {
            Ok(v) => {
                let o = pairs(&v["o"]);
                let last = s.last.entry(name).or_default();
                let outputs: Vec<Value> = o
                    .iter()
                    .map(|(k, v)| {
                        let changed = last.get(k).is_some_and(|old| old != v);
                        json!({ "path": k, "value": v, "changed": changed })
                    })
                    .collect();
                for (k, v) in &o {
                    last.insert(k.clone(), v.clone());
                }
                Response::json(json!({ "outputs": outputs }))
            }
            Err(e) => Response::json(json!({ "error": e })),
        }
    }

    pub(crate) fn steps(&self, s: &Session, name: &str) -> Response {
        if !name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.')
            || name.is_empty()
        {
            return Response::json(json!({ "steps": [], "error": "name a struct or a value" }));
        }
        match self.job_for(s, json!({ "job": "steps", "src": s.repl.program_text(), "name": name })) {
            Ok(v) => Response::json(v),
            Err(e) => Response::json(json!({ "steps": [], "error": e })),
        }
    }

    /// What may stand at the cursor (`Repl::complete`), for Tab and the suggestion chips:
    /// where the word being written starts and the words it may become, in characters.
    pub(crate) fn complete(&self, s: &Session, line: &str, pos: usize) -> Response {
        if line.len() > 2000 {
            return Response::json(json!({ "start": 0, "candidates": [] }));
        }
        let pos = pos.min(line.chars().count());
        let job = json!({ "job": "complete", "base": s.repl.base(), "typed": s.repl.typed(), "line": line, "pos": pos });
        match self.job_for(s, job) {
            Ok(v) => Response::json(v),
            Err(e) => Response::json(json!({ "start": pos, "candidates": [], "error": e })),
        }
    }

    /// The names `:defs` lists (`of`: a prefix, or `library` and a prefix), for the drawer.
    pub(crate) fn defs(&self, s: &Session, of: &str) -> Response {
        if of.len() > 200 {
            return Response::json(json!({ "defs": [], "error": "name a prefix" }));
        }
        let job =
            json!({ "job": "defs", "base": s.repl.base(), "typed": s.repl.typed(), "of": of });
        match self.job_for(s, job) {
            Ok(list) => Response::json(json!({ "defs": list })),
            Err(e) => Response::json(json!({ "defs": [], "error": e })),
        }
    }

    /// Where the word at a place of a cell is defined (`cells`: JSON `[{ id, code }]`, as
    /// on the page now; `cell`: its index; `offset`: in characters), worked out in a worker
    /// like any compile. The cells the last run found in error are named to it, to leave
    /// out when the whole does not build.
    pub(crate) fn definition(&self, s: &Session, f: &[(String, String)]) -> Response {
        let cells: Value = match get(f, "cells").map(serde_json::from_str) {
            Some(Ok(v @ Value::Array(_))) => v,
            _ => return Response::json(json!({ "error": "cells is a JSON list of { id, code }" })),
        };
        let size: usize = cells.as_array().map_or(0, |a| {
            a.iter()
                .map(|c| c["code"].as_str().map_or(0, str::len))
                .sum()
        });
        if size + s.repl.base().len() > self.limits.max_program {
            return Response::json(
                json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }),
            );
        }
        let num = |k: &str| get(f, k).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        let bad: Vec<&String> = s
            .outputs
            .iter()
            .filter(|(_, r)| r["error"] == true)
            .map(|(id, _)| id)
            .collect();
        let job = json!({
            "job": "definition", "base": s.repl.base(), "cells": cells,
            "cell": num("cell"), "offset": num("offset"), "bad": bad,
        });
        match self.job_for(s, job) {
            Ok(v) => Response::json(v),
            Err(e) => Response::json(json!({ "found": false, "error": e })),
        }
    }

    /// The hover card (`inspect.rs`): the name at a place of a cell (`cells`, `cell`,
    /// `offset`, as `/api/definition` takes them) or a `path` from it, at a `level` (1–4),
    /// a `depth` (`fit` or a number), with the folds `open`ed (JSON list of paths), within a
    /// `budget` (JSON `{ lines, members, width }`), at a `time` (`now`, `compile` or JSON
    /// `{ "step": k }`), with its `history` when asked. "Now" is the program with the values
    /// the session's inputs were last given, and the events its page on events was handed
    /// (or, for a program the Events pane runs in Rust, the `events` sent, as the language
    /// writes them).
    pub(crate) fn inspect(&self, s: &Session, f: &[(String, String)]) -> Response {
        let cells: Value = match get(f, "cells").map(serde_json::from_str) {
            Some(Ok(v @ Value::Array(_))) => v,
            _ => return Response::json(json!({ "error": "cells is a JSON list of { id, code }" })),
        };
        let size: usize = cells.as_array().map_or(0, |a| a.iter().map(|c| c["code"].as_str().map_or(0, str::len)).sum());
        if size + s.repl.base().len() > self.limits.max_program {
            return Response::json(json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }));
        }
        let num = |k: &str| get(f, k).and_then(|x| x.parse::<usize>().ok()).unwrap_or(0);
        let parse = |k: &str| get(f, k).and_then(|x| serde_json::from_str::<Value>(x).ok()).unwrap_or(Value::Null);
        let bad: Vec<&String> = s.outputs.iter().filter(|(_, r)| r["error"] == true).map(|(id, _)| id).collect();
        // the events of the page on events the notebook shows (the session keeps them)
        let handed = lock(&s.live).pages.values().next().map(|l| l["handed"].clone()).unwrap_or(json!([]));
        let events: Vec<Value> = parse("events").as_array().cloned().unwrap_or_default().into_iter().filter(|e| e.is_string()).take(10_000).collect();
        let time = match get(f, "time") {
            Some("compile") => json!("compile"),
            Some(t) if t.starts_with('{') => parse("time"),
            _ => json!("now"),
        };
        let job = json!({
            "job": "inspect", "base": s.repl.base(), "cells": cells, "cell": num("cell"), "offset": num("offset"), "bad": bad,
            "path": get(f, "path").unwrap_or(""),
            "level": get(f, "level").and_then(|l| l.parse::<u64>().ok()).unwrap_or(3), "depth": get(f, "depth").and_then(|d| d.parse::<u64>().ok()),
            "open": parse("open"), "budget": parse("budget"), "time": time,
            "history": get(f, "history") == Some("true"), "copy": get(f, "copy") == Some("true"),
            "given": s.given_src, "handed": handed, "events": events,
        });
        match self.job_for(s, job) {
            Ok(v) => Response::json(v),
            Err(e) => Response::json(json!({ "found": false, "error": e })),
        }
    }

    /// The outline of the notebook's program (`docs::outline_json`): the statements of its
    /// cells after the session's files, with `include "file";` for a library the Docs pane
    /// shows (`file`) that the notebook does not include, so that its names are among them.
    pub(crate) fn outline(&self, s: &Session, f: &[(String, String)]) -> Response {
        let cells = match get(f, "cells").map(serde_json::from_str::<Value>) {
            Some(Ok(v @ Value::Array(_))) => crate::worker::cells_of(&v),
            None => vec![],
            _ => return Response::json(json!({ "error": "cells is a JSON list of { id, code }" })),
        };
        let size: usize = cells.iter().map(|c| c.code.len()).sum();
        if size + s.repl.base().len() > self.limits.max_program {
            return Response::json(json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }));
        }
        let mut base = s.repl.base().to_string();
        if let Some(file) = get(f, "file").filter(|n| crate::examples::LIBRARIES.contains(n)) {
            base = format!("include \"{file}\";\n{base}");
        }
        let bad: Vec<String> = s.outputs.iter().filter(|(_, r)| r["error"] == true).map(|(id, _)| id.clone()).collect();
        // the cells that do not build are left out; when the rest does not read either, the
        // statements of every cell, then the files alone
        for skip in [vec![], bad, cells.iter().map(|c| c.id.clone()).collect()] {
            let b = crate::definition::statements_program(&base, &cells, &skip);
            let cell_of = |l: usize| b.cell_line(l).map(|(ci, cl)| (cells[ci].id.clone(), cl));
            let v = docs::outline_json(&b.src, &cell_of);
            if v.get("error").is_none() {
                return Response::json(v);
            }
        }
        Response::json(docs::outline_json(&base, &|_| None))
    }

    /// Runs the notebook: every cell's statements make the program, and each cell's result
    /// is worked out again; `changed` says which differ from the last run.
    /// `/api/notebook`: the cells run (`cells`), with the Application tab's questions
    /// (`asks`); with `only_asks`, the cells are those of the run before and only the
    /// questions are answered (the cells' answers of that run stand).
    pub(crate) fn notebook(&self, s: &mut Session, cells: &str, asks: &str, only_asks: bool) -> Response {
        let mut cells: Value = match serde_json::from_str(cells) {
            Ok(v @ Value::Array(_)) => v,
            _ => return Response::json(json!({ "error": "cells is a JSON list of { id, code }" })),
        };
        // a Markdown cell (`type: "markdown"`) is kept here, and is empty to the program
        let mut markdown = HashMap::new();
        // a cell whose doc comments are shown rendered says so (`docs: true`); kept here
        s.docs_shown = cells
            .as_array()
            .into_iter()
            .flatten()
            .filter(|c| c["docs"] == true)
            .filter_map(|c| c["id"].as_str().map(str::to_string))
            .collect();
        for c in cells.as_array_mut().into_iter().flatten() {
            if c["type"] == "markdown" {
                let id = c["id"].as_str().unwrap_or("").to_string();
                markdown.insert(id, c["code"].as_str().unwrap_or("").to_string());
                c["code"] = json!("");
            }
        }
        s.markdown = markdown;
        // the questions the Application tab asks (each output of a struct Rust sees), answered as
        // cells of their own after the others and kept apart from them
        let asked = asks_of(asks);
        if let Some(a) = cells.as_array_mut() {
            a.extend(asked.iter().map(|c| json!({ "id": c.id, "code": c.code })));
        }
        let size: usize = cells.as_array().map_or(0, |a| {
            a.iter()
                .map(|c| c["code"].as_str().map_or(0, str::len))
                .sum()
        });
        let tabs: usize = s.tabs.iter().map(|t| t.text().len()).sum();
        if size + tabs + s.repl.base().len() > self.limits.max_program {
            return Response::json(
                json!({ "error": format!("the program would be over {} bytes", self.limits.max_program) }),
            );
        }
        // each page on events is started with the events handed in to it
        let pages: serde_json::Map<String, Value> =
            lock(&s.live).pages.iter().map(|(id, l)| (id.clone(), l["handed"].clone())).collect();
        // (only the questions: when the cells are those the session ran last)
        let same_cells = cells.as_array().is_some_and(|a| {
            let own: Vec<&Value> = a.iter().filter(|c| !c["id"].as_str().is_some_and(is_ask)).collect();
            own.len() == s.cells.len() && own.iter().zip(s.cells.iter()).all(|(c, o)| c["id"] == o.id.as_str() && c["code"] == o.code.as_str())
        });
        let only: Vec<String> = if only_asks && same_cells && !asked.is_empty() { asked.iter().map(|c| c.id.clone()).collect() } else { Vec::new() };
        let job = json!({ "job": "notebook", "base": s.repl.base(), "cells": cells, "pages": pages, "only": only });
        match self.job_for(s, job) {
            Ok(v) => {
                let asked_id = |c: &Value| c["id"].as_str().is_some_and(is_ask);
                s.cells = v["cells"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter(|c| !asked_id(c))
                            .map(|c| notebook::Cell {
                                id: c["id"].as_str().unwrap_or("").to_string(),
                                code: c["code"].as_str().unwrap_or("").to_string(),
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                s.repl = crate::repl_of(s.repl.base(), strs(&v["typed"]));
                let mut results = Vec::new();
                let live = s.live.clone();
                let mut live = lock(&live);
                // (the pages of the cells stay when only the questions were answered)
                if only.is_empty() {
                    live.pages.clear();
                }
                live.tabs = json!(s.tabs.iter().map(|t| json!([t.name, t.text()])).collect::<Vec<_>>());
                for mut r in v["results"].as_array().cloned().unwrap_or_default() {
                    let id = r["id"].as_str().unwrap_or("").to_string();
                    // a page on events: the server keeps what starts it again, the page is
                    // told only that it is one
                    if let Some(mut l) = r.get("live").filter(|l| l.is_object()).cloned() {
                        l["html"] = r["html"].clone();
                        r["state"] = json!(crate::live::state_text(&l["log"]));
                        live.pages.insert(id.clone(), l);
                        r["live"] = json!(true);
                    }
                    let changed = s
                        .outputs
                        .get(&id)
                        .is_some_and(|old| old["output"] != r["output"]);
                    let mut r = r.clone();
                    r["changed"] = json!(changed);
                    s.outputs.insert(id, r.clone());
                    results.push(r);
                }
                let keep: Vec<String> = s.cells.iter().map(|c| c.id.clone()).chain(asked.iter().map(|c| c.id.clone())).collect();
                s.outputs.retain(|k, _| keep.contains(k));
                let mut cells = v["cells"].clone();
                if let Some(a) = cells.as_array_mut() {
                    a.retain(|c| !asked_id(c));
                }
                for c in cells.as_array_mut().into_iter().flatten() {
                    if let Some(text) = c["id"].as_str().and_then(|id| s.markdown.get(id)) {
                        c["code"] = json!(text);
                        c["type"] = json!("markdown");
                    }
                    if c["id"].as_str().is_some_and(|id| s.docs_shown.contains(id)) {
                        c["docs"] = json!(true);
                    }
                }
                Response::json(json!({ "cells": cells, "results": results, "only_asks": !only.is_empty() }))
            }
            Err(e) => Response::json(json!({ "error": e })),
        }
    }

    /// The cells' previews: the tree of every name, with the values given (`given`: JSON
    /// `[[path, text, kind]]`).
    pub(crate) fn tree(&self, s: &mut Session, given: &str, asks: &str, loaded_key: &str) -> Response {
        let given: Value = serde_json::from_str(given).unwrap_or(json!([]));
        if given.to_string().len() > 64 << 10 {
            return Response::json(json!({ "error": "too much given" }));
        }
        let typed = s.repl.typed().join("\n");
        let valid_cells: Vec<notebook::Cell> = s
            .cells
            .iter()
            .filter(|c| s.outputs.get(&c.id).is_none_or(|r| r["error"] != true))
            .cloned()
            .collect();
        // (the Application tab's questions after the cells': each is named by its place)
        let mut valid_cells = valid_cells;
        valid_cells.extend(asks_of(asks));
        let questions = notebook::questions(&valid_cells);
        // what is loaded (the files loaded first, and what the program includes, from the
        // tabs too) is worked out in the worker, which has the tabs as files
        let job = json!({
            "job": "tree",
            "src": s.repl.program_text(),
            "base": s.repl.base(),
            "typed": typed,
            "names": defined_names(&typed),
            "given": given,
            "questions": questions,
            "loaded_key": loaded_key,
        });
        // the cell each name is defined in, and the line its value is shown at the end of
        // (the last line of its statement)
        let mut at: serde_json::Map<String, Value> = serde_json::Map::new();
        let mut lines: serde_json::Map<String, Value> = serde_json::Map::new();
        // (a name of a tab is shown in that tab's cell)
        for c in s.cells.iter().chain(s.tabs.iter().flat_map(|t| t.cells.iter())) {
            for n in defined_names(&c.code) {
                at.entry(n).or_insert_with(|| json!(c.id));
            }
            for (n, first, last) in crate::definition::statement_lines(&c.code) {
                lines.entry(n).or_insert_with(|| json!({ "cell": c.id, "first": first, "line": last }));
            }
            // where each value goes: after the expression written, and after each field's
            for p in crate::definition::name_places(&c.code) {
                if let Some(Value::Object(o)) = lines.get_mut(&p.name) {
                    if o["cell"] == json!(c.id) && o.get("end").is_none() {
                        o.insert("end".into(), json!([p.end.0, p.end.1]));
                        o.insert("text".into(), json!(p.text));
                        o.insert("fields".into(), json!(p.fields.iter().map(|(path, e, t)| json!({ "path": path, "end": [e.0, e.1], "text": t })).collect::<Vec<_>>()));
                    }
                }
            }
        }
        match self.job_for(s, job) {
            Ok(mut v) => {
                // Only what follows from values waits for them: a cell that shows a set (an
                // input, a definition, a set nothing reads) and has no value here keeps what
                // the notebook showed for it when it ran, its set as written.
                for r in v["results"].as_array_mut().into_iter().flatten() {
                    let no_value = r["error"] == true
                        && r["output"].as_str().is_some_and(|o| o.starts_with("error E-MANY-VALUES"));
                    let shown = r["id"].as_str().and_then(|id| s.outputs.get(id));
                    // a page on events shows what its events made it, not the values given
                    let page = r["id"].as_str().and_then(|id| lock(&s.live).pages.get(id).map(|l| (l["html"].clone(), l["log"].clone())));
                    if let (Some(old), Some((html, log))) = (shown, page) {
                        *r = old.clone();
                        r["state"] = json!(crate::live::state_text(&log));
                        r["html"] = html.clone();
                        r["bundle"]["text/html"] = html;
                        continue;
                    }
                    if let (true, false, Some(old)) = (no_value, r["follows"] == true, shown) {
                        if old["error"] != true {
                            *r = old.clone();
                        }
                    }
                }
                v["cells"] = Value::Object(at);
                v["lines"] = Value::Object(lines);
                s.given_src = v["given_src"].as_str().unwrap_or("").to_string();
                Response::json(v)
            }
            Err(e) => Response::json(json!({ "error": e, "names": [], "loaded": [] })),
        }
    }

    /// The Rust of one name, as if the program made it visible to Rust: the items about it and those
    /// they use (`focused`), the whole expansion (`whole`), and the Rust names of its own
    /// items (`items`); or `error`, the compiler's reason it has no Rust form. Made in a
    /// worker like any compile, and kept for the program it was made from.
    pub(crate) fn rust_for(&self, s: &mut Session, name: &str) -> Response {
        let ident = |c: char| c.is_alphanumeric() || c == '_';
        if name.is_empty() || !name.chars().all(ident) {
            return Response::json(json!({ "error": "a name of the program" }));
        }
        let src = s.repl.program_text();
        if let Some((p, kept)) = &s.rust_for {
            if *p == src {
                if let Some(v) = kept.get(name) {
                    return Response::json(v.clone());
                }
            }
        }
        let v = match self.job_for(s, json!({ "job": "rust_for", "src": src, "name": name })) {
            Ok(v) => v,
            Err(e) => json!({ "name": name, "error": e }),
        };
        match &mut s.rust_for {
            Some((p, kept)) if *p == src => {
                kept.insert(name.to_string(), v.clone());
            }
            _ => s.rust_for = Some((src, HashMap::from([(name.to_string(), v.clone())]))),
        }
        Response::json(v)
    }

    /// The Rust panes' whole expansion, worked out again only when the program or its tabs
    /// change (the panes ask after every run of the notebook).
    pub(crate) fn rust(&self, s: &mut Session) -> Response {
        let src = s.repl.program_text();
        let tabs: Vec<(String, String)> = s.tabs.iter().map(|t| (t.name.clone(), t.text())).collect();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        std::hash::Hash::hash(&(&src, &tabs), &mut h);
        let key = std::hash::Hasher::finish(&h);
        if let Some((k, v)) = &s.rust {
            if *k == key {
                return Response::json(v.clone());
            }
        }
        // (made with the runner's Rust, in the same job: the program is lowered once)
        let with_runner = self.runner_rust_of(s);
        if with_runner["panes"].is_object() {
            let v = with_runner["panes"].clone();
            s.rust = Some((key, v.clone()));
            return Response::json(v);
        }
        match self.job_for(s, json!({ "job": "rust", "src": src })) {
            Ok(v) => {
                s.rust = Some((key, v.clone()));
                Response::json(v)
            }
            // (a job given up is no answer about the program: asked again next time)
            Err(e) => Response::json(json!({ "rust": "", "error": e })),
        }
    }
}

/// The page: the notebook and its panels, with inline CSS and JavaScript (works offline on a
/// phone).
pub const PAGE: &str = include_str!("page.html");

pub(crate) const JS: &str = "text/javascript; charset=utf-8";
pub(crate) const TEXT: &str = "text/plain; charset=utf-8";
/// The libraries the page uses, compiled in and served from `/vendor/` (path, type, body),
/// so the page needs no network beyond this server. Each directory's `README.md` says
/// where its files come from and how to update them.
pub const VENDOR: &[(&str, &str, &str)] = &[
    // the editor of the cells
    (
        "/vendor/codemirror/codemirror.min.js",
        JS,
        include_str!("vendor/codemirror/codemirror.min.js"),
    ),
    (
        "/vendor/codemirror/LICENSE",
        TEXT,
        include_str!("vendor/codemirror/LICENSE"),
    ),
    // the docking panels
    (
        "/vendor/dockview/dockview-core.min.js",
        JS,
        include_str!("vendor/dockview/dockview-core.min.js"),
    ),
    (
        "/vendor/dockview/LICENSE.md",
        TEXT,
        include_str!("vendor/dockview/LICENSE.md"),
    ),
    // the Visualizer's graph: Cytoscape.js draws it, ELK's layered layout places it
    (
        "/vendor/cytoscape/cytoscape.min.js",
        JS,
        include_str!("vendor/cytoscape/cytoscape.min.js"),
    ),
    (
        "/vendor/cytoscape/LICENSE",
        TEXT,
        include_str!("vendor/cytoscape/LICENSE"),
    ),
    (
        "/vendor/elkjs/elk-api.js",
        JS,
        include_str!("vendor/elkjs/elk-api.js"),
    ),
    (
        "/vendor/elkjs/elk-worker.min.js",
        JS,
        include_str!("vendor/elkjs/elk-worker.min.js"),
    ),
    (
        "/vendor/elkjs/LICENSE.md",
        TEXT,
        include_str!("vendor/elkjs/LICENSE.md"),
    ),
];

/// The tabs as the page reads them.
pub(crate) fn tabs_json(tabs: &[notebook::Tab]) -> Value {
    json!(tabs
        .iter()
        .map(|t| json!({ "name": t.name, "cells": t.cells.iter().map(|c| json!({ "id": c.id, "code": c.code })).collect::<Vec<_>>() }))
        .collect::<Vec<_>>())
}

/// The tabs the page sends (`[{ name, cells: [{ id, code }] }]`): each named as a file is
/// (letters, digits, `_ - .`, ending `.graph`), each name once.
pub(crate) fn tabs_of(text: &str) -> Result<Vec<notebook::Tab>, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "tabs is a JSON list of { name, cells }")?;
    let mut out: Vec<notebook::Tab> = Vec::new();
    for t in v.as_array().ok_or("tabs is a JSON list of { name, cells }")? {
        let name = t["name"].as_str().unwrap_or("").to_string();
        let ok = name.ends_with(".graph")
            && name.len() > 6
            && name.len() <= 64
            && name.chars().all(|c| c.is_ascii_alphanumeric() || "_-.".contains(c));
        if !ok {
            return Err(format!("a tab is named as a file, such as units.graph: not {name:?}"));
        }
        if out.iter().any(|x| x.name == name) {
            return Err(format!("two tabs are named {name}"));
        }
        out.push(notebook::Tab { name, cells: crate::worker::cells_of(&t["cells"]) });
    }
    Ok(out)
}

/// A notebook's cells as its file has them (`graph_syntax::notebook::text`, the writer the
/// examples are read with): each cell without the empty lines at its ends, an empty cell
/// left out.
pub fn notebook_text(cells: &[graph_syntax::notebook::Cell]) -> String {
    let kept: Vec<graph_syntax::notebook::Cell> = cells
        .iter()
        .map(|c| {
            let lines: Vec<&str> = c.text.lines().map(str::trim_end).collect();
            let first = lines.iter().position(|l| !l.is_empty()).unwrap_or(lines.len());
            let last = lines.iter().rposition(|l| !l.is_empty()).map_or(first, |k| k + 1);
            graph_syntax::notebook::Cell { markdown: c.markdown, text: lines[first..last].join("\n") }
        })
        .filter(|c| !c.text.trim().is_empty())
        .collect();
    if kept.is_empty() {
        return String::new();
    }
    graph_syntax::notebook::text(&kept)
}

/// A file refused or not found, as the page reads it: `error`, a `code`, and for a conflict
/// which (`changed` or `exists`) and the file's version now.
fn file_error(e: &crate::files::FileError) -> Response {
    use crate::files::FileError::*;
    let mut v = json!({ "error": e.message() });
    v["code"] = json!(match e {
        Refused(_) => "E-FILE-REFUSED",
        NotFound(_) => "E-FILE-NOT-FOUND",
        TooLarge(_) => "E-FILE-TOO-LARGE",
        Changed(_) => "E-FILE-CHANGED",
        Exists(_) => "E-FILE-EXISTS",
        Io(_) => "E-FILE-IO",
    });
    if let Changed(m) | Exists(m) = e {
        v["conflict"] = json!(if matches!(e, Changed(_)) { "changed" } else { "exists" });
        v["modified"] = json!(m);
    }
    Response { status: e.status(), ..Response::json(v) }
}

/// Whether a cell's id is one of the Application tab's questions (`app:Name.field`).
pub(crate) fn is_ask(id: &str) -> bool {
    id.starts_with("app:")
}

/// The Application tab's questions (`[[id, question]]`, each id `app:…`), as cells of one
/// question each: at most 64, each a path of names (`Thermostat.fahrenheit`), nothing else.
pub(crate) fn asks_of(asks: &str) -> Vec<notebook::Cell> {
    let v: Value = serde_json::from_str(asks).unwrap_or(json!([]));
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|a| {
            let (id, q) = (a[0].as_str()?, a[1].as_str()?);
            let path = q.len() <= 200 && q.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_alphanumeric() || c == '_'));
            (is_ask(id) && id.len() <= 220 && path).then(|| notebook::Cell { id: id.to_string(), code: q.to_string() })
        })
        .take(64)
        .collect()
}
