//! The web REPL (`App::handle`, without a socket; each compile in a child process), as one
//! test binary with a module per part of the page. The slow checks (every example through
//! every pane, speed budgets) are in `slow` modules (the full tier: README, "Tests").
mod assistant;
mod book;
mod cancel;
mod codex;
mod definition;
mod docs;
mod examples;
mod files;
mod flow;
mod flow_speed;
mod inline;
mod inspect;
mod inputs;
mod jupyter;
mod library;
mod no_internals;
mod notebook;
mod page_example;
mod page_speed;
mod runner;
mod rust_for;
mod shown;
mod tabs;
mod template_inputs;
mod todomvc;
mod tools;
mod tool_speed;
mod waiting;
mod web;
