//! The language server on standard input and output (`graph_lsp::serve`).

fn main() {
    graph_compiler::guard::start();
    std::process::exit(graph_lsp::serve(std::io::stdin(), std::io::stdout()));
}
