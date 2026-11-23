//! The Rust a notebook's runner is built on: the program's expansion with `Interface`
//! derived for what crosses the door, what it exports, and the runner cell a notebook
//! starts with.
//!
//! A runner names what the program exports. A program that exports nothing gets an
//! `export` line for each of its names that is a struct Rust runs (one with inputs to
//! give): the names a notebook's inputs are given to. Those lines are part of the answer
//! (`exports`), so the notebook can show them.

use graph_compiler::book::include::Files;

/// A struct Rust runs, as the expansion writes it.
#[derive(Clone, Debug, PartialEq)]
pub struct Runs {
    /// The exported name (`thermostat`), which is also its module's.
    pub name: String,
    /// Its Rust types: the struct, its inputs, its outputs.
    pub ty: String,
    pub inputs_ty: String,
    pub outputs_ty: String,
    /// Each input: its field, and its Rust type as written.
    pub inputs: Vec<(String, String)>,
}

#[derive(Clone, Debug)]
pub struct RunnerRust {
    /// The expansion, laid out: the module `notebook` of the runner's crate.
    pub rust: String,
    /// The `export` lines added because the program has none (the names).
    pub exports: Vec<String>,
    pub runs: Vec<Runs>,
    /// The names tried for an `export` line that have no Rust form, each with the
    /// compiler's reason.
    pub skipped: Vec<(String, String)>,
    /// The types `Interface` was derived for.
    pub interfaces: Vec<String>,
    /// The runner cell a notebook starts with: one parameter for each input.
    pub default_cell: String,
}

fn expansion(program: &str, files: Files) -> Result<syn::File, String> {
    let ts: proc_macro2::TokenStream = program
        .parse()
        .map_err(|e| format!("the program is not Rust tokens: {e}"))?;
    let out = graph_codegen::expand(
        graph_compiler::Source::tokens(ts).files(files),
        graph_codegen::Tooling::Without,
    );
    let text = out.to_string();
    // an error the expansion carries (`compile_error!`) is the answer
    if let Some(at) = text.find("compile_error") {
        return Err(text[at..]
            .split('"')
            .nth(1)
            .unwrap_or("it has no Rust form")
            .replace("\\\"", "\"")
            .replace("\\n", "\n"));
    }
    let (with, _) = graph_codegen::interface::with_interface(out);
    syn::parse2::<syn::File>(with).map_err(|e| format!("the expansion is not Rust: {e}"))
}

/// The structs Rust runs in an expansion: each `impl_graph!(G, GInputs, GOutputs, …)`, in
/// the module named for the export.
fn runs_of(file: &syn::File) -> Vec<Runs> {
    fn fields_of(items: &[syn::Item], name: &str) -> Vec<(String, String)> {
        for it in items {
            if let syn::Item::Struct(s) = it {
                if s.ident == name {
                    return s
                        .fields
                        .iter()
                        .filter_map(|f| {
                            let ty = &f.ty;
                            Some((
                                f.ident.as_ref()?.to_string(),
                                quote::quote!(#ty).to_string().replace(" :: ", "::").replace(" < ", "<").replace(" >", ">").replace("< ", "<"),
                            ))
                        })
                        .collect();
                }
            }
        }
        Vec::new()
    }
    let mut out = Vec::new();
    for it in &file.items {
        let syn::Item::Mod(m) = it else { continue };
        let Some((_, items)) = &m.content else { continue };
        for inner in items {
            let syn::Item::Macro(mac) = inner else { continue };
            if mac.mac.path.segments.last().map(|s| s.ident.to_string()).as_deref() != Some("impl_graph") {
                continue;
            }
            let args: Vec<String> = mac
                .mac
                .tokens
                .to_string()
                .split(',')
                .map(|a| a.trim().to_string())
                .collect();
            if args.len() < 3 {
                continue;
            }
            out.push(Runs {
                name: m.ident.to_string().trim_start_matches("r#").to_string(),
                ty: args[0].clone(),
                inputs_ty: args[1].clone(),
                outputs_ty: args[2].clone(),
                inputs: fields_of(items, &args[1]),
            });
        }
    }
    out
}

fn interfaces_of(file: &syn::File) -> Vec<String> {
    fn walk(items: &[syn::Item], out: &mut Vec<String>) {
        for it in items {
            let (attrs, name) = match it {
                syn::Item::Struct(s) => (&s.attrs, s.ident.to_string()),
                syn::Item::Enum(e) => (&e.attrs, e.ident.to_string()),
                syn::Item::Mod(m) => {
                    if let Some((_, inner)) = &m.content {
                        walk(inner, out);
                    }
                    continue;
                }
                _ => continue,
            };
            if quote::quote!(#(#attrs)*).to_string().contains("graph_ui :: Interface") {
                out.push(name);
            }
        }
    }
    let mut out = Vec::new();
    walk(&file.items, &mut out);
    out
}

/// The most names tried for an `export` line of their own.
const MAX_TRIED: usize = 40;

/// An input of the program the generated cell takes although no struct Rust runs takes it:
/// its name, its Rust type, and whether that type has a `Default`.
#[derive(Clone, Debug, PartialEq)]
pub struct Extra {
    pub name: String,
    pub ty: String,
}

/// The Rust a runner of this program is built on.
pub fn runner_rust(src: &str, files: Files) -> Result<RunnerRust, String> {
    runner_rust_with(src, files, &[], "")
}

/// The same, with the generated cell also taking `extras` (the program's inputs that no
/// exported struct takes), whose types `decls` declares.
pub fn runner_rust_with(src: &str, files: Files, extras: &[Extra], decls: &str) -> Result<RunnerRust, String> {
    let parsed = graph_syntax::book::parse_program_str(src).map_err(|e| format!("{}: {}", e.code, e.one_line()))?;
    let exported = parsed
        .items
        .iter()
        .any(|i| matches!(i, graph_syntax::book::Item::Export(_)));
    let mut exports = Vec::new();
    let mut skipped = Vec::new();
    let mut program = src.to_string();
    if !exported {
        // each name that is a struct Rust runs, with something to give it
        let mut names: Vec<String> = Vec::new();
        for i in &parsed.items {
            if let graph_syntax::book::Item::Statement(s) = i {
                if let Some(n) = s.left.as_name() {
                    if !names.contains(&n.name) {
                        names.push(n.name.clone());
                    }
                }
            }
        }
        for name in names.into_iter().take(MAX_TRIED) {
            match expansion(&format!("{src}\nexport {name};\n"), files) {
                Ok(file) => {
                    if runs_of(&file).iter().any(|r| r.name == name && !r.inputs.is_empty()) {
                        exports.push(name);
                    }
                }
                // (a set of many values, a tag: nothing that would run)
                Err(why) if why.contains("not built yet") || why.contains("no Rust form yet") => skipped.push((name, why)),
                Err(_) => {}
            }
        }
        for name in &exports {
            program.push_str(&format!("\nexport {name};"));
        }
        program.push('\n');
    }
    let (file, runs) = if exported || !exports.is_empty() {
        let file = expansion(&program, files)?;
        let runs = runs_of(&file);
        (file, runs)
    } else {
        (syn::File { shebang: None, attrs: Vec::new(), items: Vec::new() }, Vec::new())
    };
    Ok(RunnerRust {
        rust: prettyplease::unparse(&file),
        default_cell: default_cell_with(&runs, extras, decls),
        interfaces: interfaces_of(&file),
        exports,
        skipped,
        runs,
    })
}

/// The runner cell a notebook starts with: `run` takes one parameter for each input of
/// the structs Rust runs (an input two of them share by name and type is one parameter),
/// works each struct out for them, and gives their outputs.
pub fn default_cell(runs: &[Runs]) -> String {
    default_cell_with(runs, &[], "")
}

/// The same; `run` also takes `extras`, inputs of the program that no struct Rust runs
/// takes: they are given to the program's names by the notebook, and `run` has them to use.
pub fn default_cell_with(runs: &[Runs], extras: &[Extra], decls: &str) -> String {
    // the parameters: each input once; one whose name another struct uses for another
    // type is named for its struct
    let mut params: Vec<(String, String)> = Vec::new();
    let mut given: Vec<Vec<String>> = Vec::new();
    for r in runs {
        let mut names = Vec::new();
        for (f, ty) in &r.inputs {
            let name = match params.iter().find(|(n, _)| n == f) {
                Some((_, t)) if t == ty => f.clone(),
                Some(_) => format!("{}_{f}", r.name),
                None => f.clone(),
            };
            if !params.iter().any(|(n, _)| *n == name) {
                params.push((name.clone(), ty.clone()));
            }
            names.push(name);
        }
        given.push(names);
    }
    let own = params.len();
    for e in extras {
        if !params.iter().any(|(n, _)| *n == e.name) {
            params.push((e.name.clone(), e.ty.clone()));
        }
    }
    let passed: Vec<String> = params[own..].iter().map(|(n, _)| n.clone()).collect();
    let mut s = String::new();
    if runs.is_empty() {
        s.push_str("use graph_ui::{runner, Interface};\n\n");
    } else {
        s.push_str("use graph_runtime::Graph;\nuse graph_ui::{runner, Interface};\nuse notebook::*;\n\n");
    }
    if !decls.trim().is_empty() {
        s.push_str("// The types of the program's inputs that no exported struct takes.\n");
        s.push_str(decls.trim_end());
        s.push_str("\n\n");
    }
    s.push_str("/// The state: what is kept from one run to the next. Add fields, and write\n/// `impl Default` yourself when they need a start of their own.\n#[derive(Default)]\npub struct App {\n    runs: u32,\n}\n\n");
    s.push_str("/// What a run gives: shown under this cell.\n#[derive(Interface)]\npub struct Out {\n");
    for r in runs {
        s.push_str(&format!("    pub {}: {},\n", r.name, r.outputs_ty));
    }
    s.push_str("    pub runs: u32,\n}\n\n#[runner]\nimpl App {\n    /// Each parameter is a run-time input: it is what the Inputs pane shows.\n");
    let list: Vec<String> = params.iter().map(|(n, t)| format!("{n}: {t}")).collect();
    let sig = format!("    pub fn run(&mut self, {}) -> Result<Out, String> {{\n", list.join(", "));
    if sig.len() <= 100 || list.is_empty() {
        s.push_str(&sig.replace("&mut self, )", "&mut self)"));
    } else {
        s.push_str("    pub fn run(\n        &mut self,\n");
        for p in &list {
            s.push_str(&format!("        {p},\n"));
        }
        s.push_str("    ) -> Result<Out, String> {\n");
    }
    s.push_str("        self.runs += 1;\n");
    if runs.is_empty() {
        s.push_str("        // No struct of the program has a Rust form to run yet (write `export name;` in a\n        // cell to see why). The inputs are given to the program's names all the same.\n");
    }
    if !passed.is_empty() {
        s.push_str(&format!("        let _ = ({});\n", passed.iter().map(|n| format!("&{n}")).collect::<Vec<_>>().join(", ")));
    }
    for (r, names) in runs.iter().zip(&given) {
        let fields: Vec<String> = r
            .inputs
            .iter()
            .zip(names)
            .map(|((f, _), n)| if f == n { format!("{f}: {n}.clone()") } else { format!("{f}: {n}.clone()") })
            .collect();
        s.push_str(&format!(
            "        let {} = {}::eval({} {{ {} }}).map_err(|e| format!(\"{}: {{e:?}}\"))?;\n",
            r.name,
            r.ty,
            r.inputs_ty,
            fields.join(", "),
            r.name
        ));
    }
    let outs: Vec<String> = runs.iter().map(|r| format!("{}, ", r.name)).collect();
    s.push_str(&format!("        Ok(Out {{ {}runs: self.runs }})\n    }}\n}}\n", outs.concat()));
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROGRAM: &str = "tag Red; tag Green;\nn: Int32 & > 0;\nname: Str;\ncolor: Red | Green;\ntags: [Str; <= 3];\np: { n, name, color, tags, twice: n * 2, greeting: f\"hi {name}\", count: tags.len };\nq: { n, shade: color, warm: shade is Red };\nItem: { name: Str };\n";

    #[test]
    fn a_program_with_no_export_exports_the_structs_rust_runs() {
        let r = runner_rust(PROGRAM, Files::Refused).unwrap();
        assert_eq!(r.exports, ["p", "q"]);
        let p = &r.runs[0];
        assert_eq!((p.name.as_str(), p.ty.as_str(), p.inputs_ty.as_str(), p.outputs_ty.as_str()), ("p", "P", "PInputs", "POutputs"));
        assert!(p.inputs.contains(&("n".to_string(), "i32".to_string())), "{:?}", p.inputs);
        assert!(p.inputs.contains(&("tags".to_string(), "graph_std::VecList<String>".to_string())), "{:?}", p.inputs);
        assert!(r.interfaces.contains(&"PInputs".to_string()) && r.interfaces.contains(&"POutputs".to_string()));
        assert!(r.rust.contains("#[derive(::graph_ui::Interface)]"), "{}", r.rust);
        // one parameter for `n`, which both structs take
        let cell = &r.default_cell;
        assert_eq!(cell.matches("n: i32").count(), 1, "{cell}");
        assert!(cell.contains("let p = P::eval(PInputs {"), "{cell}");
        assert!(cell.contains("pub q: QOutputs,"), "{cell}");
        syn::parse_file(cell).expect("the default cell is Rust");
    }

    #[test]
    fn a_program_that_exports_is_taken_as_written() {
        let r = runner_rust(&format!("{PROGRAM}export q;\n"), Files::Refused).unwrap();
        assert!(r.exports.is_empty());
        assert_eq!(r.runs.len(), 1);
        assert_eq!(r.runs[0].name, "q");
        // an export that has no Rust form is the compiler's error
        let e = runner_rust("x: Int;\ny: { x, z: x + 1 };\nexport y;\n", Files::Refused).unwrap_err();
        assert!(e.contains("no Rust form") || e.contains("`x`"), "{e}");
    }

    #[test]
    fn nothing_to_run_is_a_cell_that_says_so() {
        let r = runner_rust("a: 1;\nb: a + 1;\n", Files::Refused).unwrap();
        assert!(r.runs.is_empty() && r.exports.is_empty());
        assert!(r.default_cell.contains("pub fn run(&mut self) -> Result<Out, String>"), "{}", r.default_cell);
        syn::parse_file(&r.default_cell).unwrap();
    }
}

#[cfg(test)]
mod extras {
    use super::*;

    #[test]
    fn inputs_no_struct_takes_are_parameters_too() {
        let extras = [Extra { name: "size".into(), ty: "Size".into() }, Extra { name: "n".into(), ty: "i64".into() }];
        let decls = "#[derive(Interface, Clone, Debug, Default)]\npub enum Size {\n    #[default]\n    Small,\n    Large,\n}\n";
        let cell = default_cell_with(&[], &extras, decls);
        assert!(cell.contains("pub fn run(&mut self, size: Size, n: i64) -> Result<Out, String>"), "{cell}");
        assert!(cell.contains("let _ = (&size, &n);"), "{cell}");
        assert!(cell.contains("pub enum Size"), "{cell}");
        assert!(!cell.contains("use notebook"), "{cell}");
        syn::parse_file(&cell).unwrap();
        // one a struct takes already is not taken twice
        let runs = [Runs { name: "p".into(), ty: "P".into(), inputs_ty: "PInputs".into(), outputs_ty: "POutputs".into(), inputs: vec![("n".into(), "i32".into())] }];
        let cell = default_cell_with(&runs, &extras, decls);
        assert!(cell.contains("pub fn run(&mut self, n: i32, size: Size)"), "{cell}");
    }
}
