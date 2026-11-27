// The parts of CodeMirror 6 the web REPL uses, as one global `CM` (built with esbuild:
// see README.md beside the bundle).
export { EditorState, EditorSelection, StateField, StateEffect, Compartment, Prec, Transaction, RangeSetBuilder } from "@codemirror/state";
export { EditorView, keymap, Decoration, ViewPlugin, WidgetType, placeholder, drawSelection } from "@codemirror/view";
export { history, historyKeymap, defaultKeymap, indentWithTab, indentMore, indentLess, insertNewlineAndIndent, undo, redo, selectAll } from "@codemirror/commands";
export { indentUnit, indentService, indentOnInput, bracketMatching, getIndentUnit } from "@codemirror/language";
export { closeBrackets, closeBracketsKeymap } from "@codemirror/autocomplete";
export { searchKeymap, search } from "@codemirror/search";
