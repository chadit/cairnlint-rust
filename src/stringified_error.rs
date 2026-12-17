//! `agent_stringified_error` flags a `map_err` closure that turns an error into
//! a `String`, written either `.map_err(|e| format!("read {path}: {e}"))` or
//! `.map_err(|e| e.to_string())`. The text keeps the message and drops the
//! error, so a caller can neither match on it nor walk its `source()` chain. A
//! typed error that keeps it in a `#[source]` or `#[from]` field keeps both.
//!
//! The error type must implement `std::error::Error` and hold no lifetime,
//! because `Error::source` hands out a `'static` error. Typeck erases
//! lifetimes, so a `'static` one cannot be told from a borrow, and any lifetime
//! in the type keeps the lint quiet.
//!
//! Not reported: an error type that does not implement `Error`, such as the
//! `Box<dyn Any + Send>` from `JoinHandle::join`, `OsString`, or `Vec<u8>`; an
//! error type with a lifetime in it, such as `PoisonError<MutexGuard<'_, T>>`;
//! a closure that ignores its parameter, or a `format!` that never reads it;
//! test code; and a trait impl method whose trait, declared in another crate,
//! writes `String` into the method's return type, as argh's
//! `FromArgValue::from_arg_value` does, since that trait leaves the impl no
//! other choice. An impl that picks `String` through an associated type, such
//! as `type Err = String;` for `FromStr`, made that choice itself and is still
//! reported.

use clippy_utils::diagnostics::span_lint_hir;
use clippy_utils::macros::root_macro_call;
use clippy_utils::peel_blocks;
use clippy_utils::res::{MaybeDef, MaybeResPath};
use clippy_utils::sym;
use clippy_utils::ty::implements_trait;
use clippy_utils::visitors::is_local_used;
use rustc_attr_ir::lang_items::LangItem;
use rustc_hir::{Expr, ExprKind, HirId, PatKind};
use rustc_lint::{LateContext, LateLintPass, declare_lint, declare_lint_pass};
use rustc_middle::ty::{self, Ty};

use crate::test_code::is_test_code;

declare_lint! {
    /// See the module documentation for the exemptions.
    pub(crate) AGENT_STRINGIFIED_ERROR,
    Warn,
    "`map_err` closure turns an error into a `String`, which drops it as a source"
}

declare_lint_pass!(StringifiedError => [AGENT_STRINGIFIED_ERROR]);

impl<'tcx> LateLintPass<'tcx> for StringifiedError {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        let ExprKind::MethodCall(segment, receiver, [closure_expr], _) = expr.kind else {
            return;
        };
        let ExprKind::Closure(closure) = closure_expr.kind else {
            return;
        };
        if segment.ident.name != sym::map_err {
            return;
        }
        let Some(error_ty) = keepable_error(cx, receiver) else {
            return;
        };
        let body = cx.tcx.hir_body(closure.body);
        let [param] = body.params else {
            return;
        };
        if !matches!(param.pat.kind, PatKind::Binding(..))
            || !stringifies(cx, body.value, param.pat.hir_id)
            || is_test_code(cx, expr.hir_id)
            || trait_requires_string(cx, expr.hir_id)
        {
            return;
        }
        // The closure starts on the `.map_err(` line, which is where a reader
        // looks, even when the receiver sits on the line above.
        span_lint_hir(
            cx,
            AGENT_STRINGIFIED_ERROR,
            closure_expr.hir_id,
            closure_expr.span,
            format!(
                "this `map_err` closure turns `{error_ty}` into a `String`, which drops it as the error's source; keep it in a field marked `#[source]` or `#[from]`"
            ),
        );
    }
}

/// Returns the error type of a `Result` receiver when a typed error could keep
/// it as a source. A type with a lifetime counts as borrowing, because typeck
/// erases a `'static` lifetime to the same region a borrow gets.
fn keepable_error<'tcx>(cx: &LateContext<'tcx>, receiver: &Expr<'_>) -> Option<Ty<'tcx>> {
    let ty::Adt(adt, args) = cx.typeck_results().expr_ty(receiver).kind() else {
        return None;
    };
    if !adt.is_diag_item(cx, sym::Result) {
        return None;
    }
    let error_ty = args.type_at(1);
    let error_trait = cx.tcx.get_diagnostic_item(sym::Error)?;
    let borrows = error_ty.walk().any(|arg| arg.as_region().is_some());
    (!borrows && implements_trait(cx, error_ty, error_trait, &[])).then_some(error_ty)
}

/// True for a `format!` that reads the parameter, or for `to_string` called on
/// the parameter itself. A closure that builds its text without the error was
/// not going to keep it anyway.
fn stringifies<'tcx>(cx: &LateContext<'tcx>, body: &'tcx Expr<'tcx>, param_id: HirId) -> bool {
    let body = peel_blocks(body);
    if let Some(call) = root_macro_call(body.span) {
        return cx.tcx.is_diagnostic_item(sym::format_macro, call.def_id)
            && is_local_used(cx, body, param_id);
    }
    let ExprKind::MethodCall(_, receiver, [], _) = body.kind else {
        return false;
    };
    receiver.res_local_id() == Some(param_id)
        && cx
            .typeck_results()
            .type_dependent_def_id(body.hir_id)
            .is_some_and(|method| cx.tcx.is_diagnostic_item(sym::to_string_method, method))
}

/// True inside an impl method whose trait, declared in another crate, writes
/// `String` into the method's return type. Closures are not HIR owners, so a
/// `map_err` nested in a closure still resolves to the method. A local trait
/// that does the same was the author's own choice.
fn trait_requires_string(cx: &LateContext<'_>, hir_id: HirId) -> bool {
    let owner = cx.tcx.hir_get_parent_item(hir_id);
    let Some(trait_method) = cx.tcx.trait_item_of(owner) else {
        return false;
    };
    if trait_method.is_local() {
        return false;
    }
    cx.tcx
        .fn_sig(trait_method)
        .instantiate_identity()
        .skip_norm_wip()
        .output()
        .skip_binder()
        .walk()
        .any(|arg| {
            arg.as_type()
                .is_some_and(|ty| ty.is_lang_item(cx, LangItem::String))
        })
}
