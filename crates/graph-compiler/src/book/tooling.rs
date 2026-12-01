//! What a host of `tooling.graph` (the language server `graph_lsp`, the tests) is given to
//! hand the tools: a text's statements as data, and the outline of the library's files, which
//! every file is read against (DESIGN_TYPES §8). The tools themselves are written in the
//! language; this only writes their inputs as the language writes values.

use super::library::LIBRARY_FILES;
use crate::Error;
use graph_syntax::book::data::text_data;

/// A text's statements and the parser's errors, each as data written in the language
/// (`[SyntaxItem; _]` and `[SyntaxDiagnostic; _]`), read by the compiler's parser (when it
/// refuses the text: no statements, and its error).
pub fn statements_data(text: &str, path: &str) -> Result<(String, String), String> {
    let d = text_data(text, path)?;
    let get = |k: &str| d.get(k).map(|v| v.text()).ok_or_else(|| format!("no `{k}` in a file's data"));
    Ok((get("statements")?, get("errors")?))
}

/// The library's outline (`tool_outline` of each of its files, worked out in the language one
/// file at a time: the library's data at once is more than the evaluator's memory guard), as
/// the language writes it, a `[ToolEntry; _]`: what a program's names are looked for in after
/// its own. It takes some seconds; a host keeps it.
pub fn library_outline() -> Result<String, Error> {
    let mut all = Vec::new();
    for (path, text) in LIBRARY_FILES {
        all.push(format!("..{}", file_outline(path, text)?));
    }
    Ok(format!("[{}]", all.join(", ")))
}

/// The outline of one file (`tool_outline` of its statements, read against nothing around
/// it), as the language writes it, a list to read back narrowed to `[ToolEntry; _]`: what a
/// file that includes it sees of it.
pub fn file_outline(path: &str, text: &str) -> Result<String, Error> {
    let (statements, _) = statements_data(text, path).map_err(|e| Error::new("E-SYNTAX", proc_macro2::Span::call_site(), e))?;
    let src = format!("o_: (tool_outline: {{ path: {path:?}, statements: {statements}, around: [] }}).value;\n");
    let p = crate::Source::text(&src).evaluate()?;
    let shown = p.show("o_")?;
    // (an id is shown by its name, which reads back as another id: the forms' own ids are
    // given again where the outline is narrowed to `[ToolEntry; _]`)
    Ok(shown.replace("id: ToolDef, ", "").replace(", id: ToolEntry", ""))
}

/// A text written as the language writes a text in quotes.
pub fn quoted(text: &str) -> String {
    format!("{text:?}")
}
