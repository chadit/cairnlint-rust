//! Lints for Rust: heuristics that catch the code an AI model tends to write.
//! They trade precision for recall on purpose, because an LLM triages the
//! output.
//!
//! As in the Go cairnlint, each lint belongs to one of two tiers. An always-on
//! lint reports for every caller. It is declared at `Deny` level, so its
//! finding is an error and `cargo dylint` exits non-zero for every caller, as
//! the Go tool exits 3. An agent-only lint reports only in agent mode, which
//! is on when any variable in `AGENT_VARS` (`src/agent_vars.rs`) is non-empty,
//! such as `CLAUDECODE` from Claude Code or `CAIRNLINT_AGENT=1` set by hand. It
//! is declared at `Warn` level, so it never fails the run, and its name starts
//! with `agent_`, so a caller can keep its findings apart from rustc and clippy
//! warnings by name alone. A person's plain `cargo dylint` run prints no
//! agent-only finding. All six lints here are agent-only.
//!
//! A lint takes its tier where `register_lints` registers its pass: above the
//! `agent_mode` check it is always-on, below it agent-only. Its declaration
//! goes in the `register_lints` list either way.
// rustc's `declare_lint!` expands to a struct literal that leaves fields to
// their defaults, so every crate calling it needs `default_field_values`.
#![feature(default_field_values, rustc_private)]

extern crate rustc_ast;
extern crate rustc_attr_ir;
extern crate rustc_data_structures;
extern crate rustc_hir;
extern crate rustc_hir_typeck;
extern crate rustc_infer;
extern crate rustc_lint;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_trait_selection;

mod block;
mod borrows;
mod intermediate_collect;
mod lone_impl;
mod lone_param;
mod passthrough;
mod pure_iterator;
mod stringified_error;
mod stub_body;
mod test_code;

dylint_linting::dylint_library!();

// The eval in tests/eval.rs reads the same list, and a test cannot link this
// cdylib, so the file is included in both rather than imported.
include!("agent_vars.rs");

/// Entry point Dylint calls after loading the library. A pass registered above
/// the `agent_mode` check runs for every caller, and one below it only in agent
/// mode.
// SAFETY: Dylint finds this symbol by name, this cdylib defines it once, and
// Dylint loads the library with the toolchain pinned in rust-toolchain.toml, so
// the Rust-ABI signature matches.
#[unsafe(no_mangle)]
pub fn register_lints(sess: &rustc_session::Session, lint_store: &mut rustc_lint::LintStore) {
    // Declared for every caller, because `cargo dylint list` and the
    // `#[allow]` attributes in checked code read declarations, not passes.
    lint_store.register_lints(&[
        stub_body::AGENT_STUB_BODY,
        lone_impl::AGENT_LONE_IMPL,
        passthrough::AGENT_PASSTHROUGH,
        lone_param::AGENT_LONE_PARAM,
        stringified_error::AGENT_STRINGIFIED_ERROR,
        intermediate_collect::AGENT_INTERMEDIATE_COLLECT,
    ]);
    if !agent_mode(sess) {
        return;
    }
    lint_store.register_late_lint_pass(Box::new(|_| Box::new(stub_body::StubBody)));
    lint_store.register_late_lint_pass(Box::new(|_| Box::new(lone_impl::LoneImpl)));
    lint_store.register_late_lint_pass(Box::new(|_| Box::<passthrough::Passthrough>::default()));
    lint_store.register_late_lint_pass(Box::new(|_| Box::<lone_param::LoneParam>::default()));
    lint_store.register_late_lint_pass(Box::new(|_| Box::new(stringified_error::StringifiedError)));
    lint_store.register_late_lint_pass(Box::new(|_| {
        Box::new(intermediate_collect::IntermediateCollect)
    }));
}

/// Reports whether any `AGENT_VARS` entry is non-empty. Each entry and its
/// value go into the dep-info file, because cargo replays a cached check result
/// until a tracked input changes, and an untracked variable would let a run in
/// one mode print the other mode's findings.
fn agent_mode(sess: &rustc_session::Session) -> bool {
    let mut tracked = sess.env_depinfo.borrow_mut();
    let mut on = false;
    for name in AGENT_VARS {
        let value = std::env::var(name).ok();
        on |= value.as_deref().is_some_and(|value| !value.is_empty());
        tracked.insert((
            rustc_span::Symbol::intern(name),
            value.as_deref().map(rustc_span::Symbol::intern),
        ));
    }
    on
}

/// `#[cfg(test)]` items exist only in a `--test` build, and rustc takes one
/// `--edition` flag, so test code and edition 2021 each need their own suite.
/// All three run in one test because `dylint_testing` holds a shared lock, and
/// a panic in one test would surface in the next as a `PoisonError`.
#[test]
fn ui_fixtures_emit_expected_diagnostics() {
    // The fixtures expect the agent-only lints, which report only in agent mode.
    // SAFETY: this is the crate's only test, so no other thread reads or writes
    // the environment while it changes.
    unsafe { std::env::set_var("CAIRNLINT_AGENT", "1") };
    dylint_testing::ui::Test::src_base(env!("CARGO_PKG_NAME"), "ui")
        .rustc_flags(["--edition=2024"])
        .run();
    dylint_testing::ui::Test::src_base(env!("CARGO_PKG_NAME"), "ui_test_build")
        .rustc_flags(["--edition=2024", "--test"])
        .run();
    dylint_testing::ui::Test::src_base(env!("CARGO_PKG_NAME"), "ui_edition_2021")
        .rustc_flags(["--edition=2021"])
        .run();
}
