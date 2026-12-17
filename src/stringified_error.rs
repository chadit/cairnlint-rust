//! `agent_stringified_error` flags a `map_err` closure that turns an error into
//! a `String`, written either `.map_err(|e| format!("read {path}: {e}"))` or
//! `.map_err(|e| e.to_string())`. The text keeps the message and drops the
//! error, so a caller can neither match on it nor walk its `source()` chain. A
//! typed error that keeps it in a `#[source]` or `#[from]` field keeps both.
//!
//! `Error::source` requires `std::error::Error + 'static`. A generic error
//! can borrow unless its bounds rule that out. When type checking erases a
//! lifetime, the lint looks for an explicit `'static` in the signature.
//!
//! The lint skips errors that can borrow, such as `PoisonError<MutexGuard<'_, T>>`,
//! and types that do not implement `Error`, such as `OsString`. It also skips
//! test code and closures that ignore the error.
//!
//! An external trait can require `String` as the error type, as argh's
//! `FromArgValue::from_arg_value` does. The lint skips those methods since
//! the impl has no choice. It still reports an impl that picks `String`
//! through an associated type, as in a `FromStr` impl.

use clippy_utils::diagnostics::span_lint_hir;
use clippy_utils::macros::root_macro_call;
use clippy_utils::res::{MaybeDef, MaybeResPath};
use clippy_utils::ty::{implements_trait, option_arg_ty};
use clippy_utils::visitors::is_local_used;
use clippy_utils::{fn_def_id_with_node_args, peel_blocks, sym};
use rustc_attr_ir::lang_items::LangItem;
use rustc_hir::def::DefKind;
use rustc_hir::{Expr, ExprKind, HirId, PatKind};
use rustc_lint::{LateContext, LateLintPass, declare_lint, declare_lint_pass};
use rustc_middle::ty::outlives::{
    Component, declared_bounds_from_definition, push_outlives_components,
};
use rustc_middle::ty::{self, CallerBoundsIterator, Ty, TypeVisitableExt};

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

fn result_error<'tcx>(cx: &LateContext<'tcx>, returned: Ty<'tcx>) -> Option<Ty<'tcx>> {
    let ty::Adt(adt, arguments) = returned.kind() else {
        return None;
    };
    adt.is_diag_item(cx, sym::Result)
        .then(|| arguments.type_at(1))
}

fn keepable_error<'tcx>(cx: &LateContext<'tcx>, receiver: &Expr<'_>) -> Option<Ty<'tcx>> {
    let error_ty = result_error(cx, cx.typeck_results().expr_ty(receiver))?;
    let error_trait = cx.tcx.get_diagnostic_item(sym::Error)?;
    if !implements_trait(cx, error_ty, error_trait, &[]) {
        return None;
    }
    if is_static_error(cx, error_ty) {
        return Some(error_ty);
    }
    if !error_ty.has_erased_regions() {
        return None;
    }
    let declared = result_error(cx, declared_receiver(cx, receiver)?)?;
    (cx.tcx.erase_and_anonymize_regions(declared) == error_ty && is_static_error(cx, declared))
        .then_some(declared)
}

// Type checking gives a borrowed reference and a static one the same region.
// The signature still distinguishes them for parameters and call results.
fn declared_receiver<'tcx>(cx: &LateContext<'tcx>, receiver: &Expr<'_>) -> Option<Ty<'tcx>> {
    if let Some((callee, arguments)) = fn_def_id_with_node_args(cx, receiver) {
        let signature = cx
            .tcx
            .fn_sig(callee)
            .instantiate(cx.tcx, arguments)
            .skip_norm_wip();
        return Some(signature.output().skip_binder());
    }
    let binding = receiver.res_local_id()?;
    let owner = cx.tcx.hir_get_parent_item(binding);
    if !matches!(cx.tcx.def_kind(owner), DefKind::Fn | DefKind::AssocFn) {
        return None;
    }
    let body = cx.tcx.hir_body_owned_by(owner.def_id);
    let index = body
        .params
        .iter()
        .position(|param| param.pat.hir_id == binding)?;
    let signature = cx.tcx.fn_sig(owner).instantiate_identity().skip_norm_wip();
    signature.skip_binder().inputs().get(index).copied()
}

fn is_static_error<'tcx>(cx: &LateContext<'tcx>, error: Ty<'tcx>) -> bool {
    let mut components = Default::default();
    push_outlives_components(cx.tcx, error, &mut components);
    components.into_iter().all(|component| {
        let required = match component {
            Component::Region(region) => return region.is_static(),
            Component::Param(parameter) => Ty::new_param(cx.tcx, parameter.index, parameter.name),
            Component::Alias(rigidity, alias) => {
                if declared_bounds_from_definition(cx.tcx, alias).any(|region| region.is_static()) {
                    return true;
                }
                Ty::new_alias(cx.tcx, rigidity, alias)
            }
            _ => return false,
        };
        cx.param_env
            .caller_bounds()
            .all_clauses(cx.tcx)
            .iter()
            .any(|clause| {
                matches!(clause.kind().skip_binder(), ty::ClauseKind::TypeOutlives(bound)
                if bound.0 == required && bound.1.is_static())
            })
    })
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

/// The trait signature keeps `Self::Err` intact even when the impl chooses
/// `String`. A `String` on the success side leaves that choice open too.
fn trait_requires_string(cx: &LateContext<'_>, hir_id: HirId) -> bool {
    let owner = cx.tcx.hir_get_parent_item(hir_id);
    let Some(trait_method) = cx.tcx.trait_item_of(owner) else {
        return false;
    };
    if trait_method.is_local() || !cx.tcx.associated_item(trait_method).is_fn() {
        return false;
    }
    let output = cx
        .tcx
        .fn_sig(trait_method)
        .instantiate_identity()
        .skip_norm_wip()
        .output()
        .skip_binder();
    let output = option_arg_ty(cx, output).unwrap_or(output);
    result_error(cx, output).is_some_and(|error| error.is_lang_item(cx, LangItem::String))
}
