//! `agent_intermediate_collect` flags a `collect::<Vec<_>>()` that the same
//! chain turns straight back into an iterator with `.into_iter()` or `.iter()`.
//! The `Vec` is allocated, filled, and read once, and the chain does the same
//! work without it.
//!
//! The lint skips chains that may need the `Vec` for any of these reasons.
//!
//! - the chain before it can have a side effect, such as spawning a thread,
//!   because a lazy chain would interleave that effect with the later stages
//! - a later stage needs something only the `Vec`'s iterator has, such as
//!   `DoubleEndedIterator` for `rev()`
//! - a stage reads `size_hint()`, because collecting can narrow the bounds
//!   to the exact number of items
//! - a later stage names a local the chain before it also names, because the
//!   lazy iterator would still borrow it
//! - the iterator leaves the expression, other than as the final expression of a
//!   function whose `impl Trait` return type already allows the lazy iterator
//!
//! Removing `collect` and `.iter()` changes `&T` to `T`, so the lint skips stages that keep
//! a borrow from an item or take a second iterator of `&T`. Direct calls to
//! `sum` and `product` must accept `T`. Test code and macro output are skipped.
//!
//! Removing `collect::<Vec<u64>>()` can leave an earlier closure without enough
//! type information. An adapter between `.iter()` and a reduction can hide a
//! requirement such as `Sum<&T>`. The lint also misses `Send` and `Sync` bounds
//! callers need on a returned `impl Trait` or a future that holds the lazy
//! iterator across an `await`.
//!
//! The side effect check does not see a panic. It misses a `Drop` impl on a value
//! that a closure captures or builds, and on the half of each entry that
//! `into_keys` or `into_values` discards. It also misses state that items share
//! through `Rc` or `Cell`.
//!
//! In the other direction, a chain that only reads a local on both sides of the
//! collect stays quiet, even though two shared borrows can overlap.

use std::ops::ControlFlow;

use clippy_utils::diagnostics::span_lint_hir;
use clippy_utils::paths::{PathNS, lookup_path_str};
use clippy_utils::ty::get_iterator_item_ty;
use clippy_utils::visitors::for_each_expr_without_closures;
use clippy_utils::{get_parent_expr, sym};
use rustc_attr_ir::lang_items::LangItem;
use rustc_hir::def::DefKind;
use rustc_hir::{Expr, ExprKind};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_infer::traits::{Obligation, ObligationCause};
use rustc_lint::{LateContext, LateLintPass, declare_lint, declare_lint_pass};
use rustc_middle::middle::resolve_bound_vars::ResolvedArg;
use rustc_middle::ty::{
    self, BottomUpFolder, Ty, TyCtxt, TypeFoldable, TypeVisitableExt, Unnormalized,
};
use rustc_span::Span;
use rustc_span::def_id::{DefId, LocalDefId};
use rustc_trait_selection::traits::ObligationCtxt;

use crate::borrows::{
    borrows_owned_place, can_store_borrow, carries_borrow, is_borrowing_let, outer_locals,
};
use crate::pure_iterator::is_pure;
use crate::test_code::is_test_code;

declare_lint! {
    /// Exempts a chain that may need its `Vec`, because dropping the collect
    /// there could change what the chain does or stop it from compiling. The
    /// module documentation lists the cases.
    pub(crate) AGENT_INTERMEDIATE_COLLECT,
    Warn,
    "`collect` into a `Vec` that the same chain turns straight back into an iterator"
}

declare_lint_pass!(IntermediateCollect => [AGENT_INTERMEDIATE_COLLECT]);

impl<'tcx> LateLintPass<'tcx> for IntermediateCollect {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        let Some(detour) = Detour::at(cx, expr) else {
            return;
        };
        if expr.span.from_expansion()
            || detour.collect_span.from_expansion()
            || is_test_code(cx, expr.hir_id)
            || !is_pure(cx, detour.lazy_iter)
            || !detour.is_avoidable(cx, expr)
        {
            return;
        }
        let (method, by_value) = if detour.lends_items {
            ("iter", ", and let the later stages take each item by value")
        } else {
            ("into_iter", "")
        };
        // The finding starts at `collect` because the chain above it is fine,
        // and a multi-line chain puts that call on a line of its own.
        span_lint_hir(
            cx,
            AGENT_INTERMEDIATE_COLLECT,
            expr.hir_id,
            detour.collect_span.with_hi(expr.span.hi()),
            format!(
                "this chain collects into `{}` only for `{method}` to turn it back into an iterator; drop both calls{by_value}",
                detour.vec_ty
            ),
        );
    }
}

/// A trip through a `Vec` in the middle of a chain, and the iterator types on
/// each side of it.
struct Detour<'tcx> {
    /// The chain that `collect` consumes.
    source: &'tcx Expr<'tcx>,
    collect_span: Span,
    vec_ty: Ty<'tcx>,
    item_ty: Ty<'tcx>,
    /// Set for `.iter()`, where the later stages see `&T` instead of `T`.
    lends_items: bool,
    lazy_iter: Ty<'tcx>,
    vec_iter: Ty<'tcx>,
    /// What the later stages are checked against in place of `vec_iter`.
    stand_in: Ty<'tcx>,
}

impl<'tcx> Detour<'tcx> {
    fn at(cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) -> Option<Self> {
        let ExprKind::MethodCall(_, collected, [], _) = expr.kind else {
            return None;
        };
        let ExprKind::MethodCall(collect, source, [], _) = collected.kind else {
            return None;
        };
        let typeck = cx.typeck_results();
        let method_id = typeck.type_dependent_def_id(expr.hir_id)?;
        let lends_items = cx.tcx.is_diagnostic_item(sym::slice_iter, method_id);
        if !lends_items && !cx.tcx.is_lang_item(method_id, LangItem::IntoIterIntoIter) {
            return None;
        }
        let collect_id = typeck.type_dependent_def_id(collected.hir_id)?;
        if !cx
            .tcx
            .is_diagnostic_item(sym::iterator_collect_fn, collect_id)
        {
            return None;
        }
        let vec_ty = typeck.expr_ty(collected);
        let ty::Adt(adt, vec_args) = vec_ty.kind() else {
            return None;
        };
        let item_ty = vec_args.types().next()?;
        let lazy_iter = typeck.node_args(collected.hir_id).type_at(0);
        // A crate can write its own `FromIterator<Local> for Vec<Other>`, and
        // that conversion is work the chain needs.
        if !cx.tcx.is_diagnostic_item(sym::Vec, adt.did())
            || get_iterator_item_ty(cx, lazy_iter) != Some(item_ty)
        {
            return None;
        }
        let stand_in = if lends_items {
            lending(cx, lazy_iter, item_ty)?
        } else {
            lazy_iter
        };
        Some(Self {
            source,
            collect_span: collect.ident.span,
            vec_ty,
            item_ty,
            lends_items,
            lazy_iter,
            vec_iter: typeck.expr_ty(expr),
            stand_in,
        })
    }

    /// Follows the chain up from the `Vec`'s iterator until a stage uses the
    /// iterator up, and checks that each stage would take the lazy one.
    fn is_avoidable(&self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) -> bool {
        let mut current = expr;
        while let Some(stage) = get_parent_expr(cx, current)
            && let ExprKind::MethodCall(_, receiver, args, _) = stage.kind
            && receiver.hir_id == current.hir_id
        {
            if self.leaves_borrowing_temporary(cx, receiver)
                || !self.stage_takes_lazy_iter(cx, stage, args)
            {
                return false;
            }
            let result = cx.typeck_results().expr_ty(stage);
            if self.without_vec(cx.tcx, result) == result {
                return !self.lends_items || !carries_borrow(result);
            }
            current = stage;
        }
        self.fits_return_type(cx, current)
    }

    fn without_vec<T: TypeFoldable<TyCtxt<'tcx>>>(&self, tcx: TyCtxt<'tcx>, value: T) -> T {
        replace_ty(tcx, value, self.vec_iter, self.stand_in)
    }

    fn stage_takes_lazy_iter(
        &self,
        cx: &LateContext<'tcx>,
        stage: &Expr<'tcx>,
        args: &'tcx [Expr<'tcx>],
    ) -> bool {
        if self.stand_in == self.vec_iter {
            return true;
        }
        let typeck = cx.typeck_results();
        let Some(method_id) = typeck.type_dependent_def_id(stage.hir_id) else {
            return false;
        };
        let name = cx.tcx.item_name(method_id);
        let iterator_method = cx
            .tcx
            .trait_of_assoc(method_id)
            .is_some_and(|owner| cx.tcx.is_diagnostic_item(sym::Iterator, owner))
            .then_some(name.as_str());
        let vec_args = typeck.node_args(stage.hir_id);
        let replacement = match iterator_method {
            Some("size_hint") => return false,
            // A direct reduction has no closure to adjust. Its result type
            // must accept the items the lazy iterator actually yields.
            Some("sum" | "product") if self.lends_items && vec_args.type_at(0) == self.vec_iter => {
                self.lazy_iter
            }
            _ => self.stand_in,
        };
        let lazy_args = replace_ty(cx.tcx, vec_args, self.vec_iter, replacement);
        // A method that does not name the iterator among its type arguments
        // belongs to the iterator's own type, as `vec::IntoIter::as_slice` does.
        if lazy_args == vec_args {
            return false;
        }
        let clauses = cx.tcx.clauses_of(method_id).instantiate(cx.tcx, lazy_args);
        let Some(lifetimes) = self.required_lifetimes(cx, clauses.clauses) else {
            return false;
        };
        (lifetimes.is_empty() || (!carries_borrow(self.lazy_iter) && !self.lazy_iter.has_param()))
            && !self.reuses_borrowed_local(cx, args)
            && !(self.lends_items && self.needs_lent_items(cx, vec_args))
    }

    /// True for a stage such as `next()`, which borrows the iterator and leaves
    /// it in a temporary, when dropping that temporary uses the borrow. In
    /// `if let Some(id) = ids.drain(..).next()` it would lock `ids` for the
    /// whole `if let`.
    fn leaves_borrowing_temporary(&self, cx: &LateContext<'tcx>, receiver: &Expr<'tcx>) -> bool {
        cx.typeck_results().expr_ty_adjusted(receiver).is_ref()
            && carries_borrow(self.lazy_iter)
            && self.lazy_iter.needs_drop(cx.tcx, cx.typing_env())
    }

    /// Returns the lifetimes the clauses require the lazy iterator to outlive,
    /// or `None` when a clause does not hold. The trait solver answers the rest
    /// but leaves lifetimes to borrow checking, which a lint cannot rerun.
    fn required_lifetimes(
        &self,
        cx: &LateContext<'tcx>,
        clauses: impl IntoIterator<Item = Unnormalized<'tcx, ty::Clause<'tcx>>>,
    ) -> Option<Vec<ty::Region<'tcx>>> {
        let (infcx, param_env) = cx.tcx.infer_ctxt().build_with_typing_env(cx.typing_env());
        let solver = ObligationCtxt::new(&infcx);
        let cause = ObligationCause::dummy();
        for clause in clauses {
            let clause = solver.normalize(&cause, param_env, clause);
            solver.register_obligation(Obligation::new(cx.tcx, cause.clone(), param_env, clause));
        }
        if !solver.evaluate_obligations_error_on_ambiguity().no_errors() {
            return None;
        }
        // A demand on an item, such as the `T: 'a` that `cloned` makes, holds
        // with or without the `Vec`.
        let demands = infcx.take_registered_region_obligations();
        let on_iterator = demands
            .iter()
            .filter(|demand| demand.sup_type.contains(self.stand_in));
        Some(on_iterator.map(|demand| demand.sub_region).collect())
    }

    /// True when a later stage names a local that the lazy iterator may still
    /// borrow. A `let` such as `let keys = map.keys();` hides which local it
    /// borrows, so after one of those any outer local counts.
    fn reuses_borrowed_local(&self, cx: &LateContext<'tcx>, args: &'tcx [Expr<'tcx>]) -> bool {
        if !carries_borrow(self.lazy_iter) {
            return false;
        }
        let earlier = outer_locals(cx, self.source);
        let hidden_lender = earlier.iter().any(|&local| is_borrowing_let(cx, local));
        args.iter()
            .flat_map(|arg| outer_locals(cx, arg))
            .any(|local| hidden_lender || earlier.contains(&local))
    }

    /// True when a stage after `.iter()` keeps a borrow from an item, which
    /// cannot outlive the item once the stage owns it, or takes a second iterator,
    /// as `chain` and `eq` do, which would still yield `&T` beside this one's `T`.
    fn needs_lent_items(&self, cx: &LateContext<'tcx>, stage_args: ty::GenericArgs<'tcx>) -> bool {
        // The first type argument is the iterator the stage is called on.
        stage_args.types().skip(1).any(|arg| match *arg.kind() {
            ty::Closure(id, _) => can_store_borrow(cx, id),
            ty::Ref(_, lent, _) if lent == self.item_ty => false,
            _ => arg != self.item_ty && carries_borrow(arg),
        })
    }

    /// True when `tail` is what the enclosing function returns, and its
    /// `impl Trait` return type would accept the lazy iterator with no change
    /// to the signature.
    fn fits_return_type(&self, cx: &LateContext<'tcx>, tail: &'tcx Expr<'tcx>) -> bool {
        let Some(owner) = sole_return_owner(cx, tail) else {
            return false;
        };
        let signature = cx.tcx.fn_sig(owner).instantiate_identity().skip_norm_wip();
        let output = cx
            .tcx
            .liberate_late_bound_regions(owner.to_def_id(), signature.output());
        let ty::Alias(_, alias) = *output.kind() else {
            return false;
        };
        let ty::Opaque { def_id: opaque_id } = alias.kind else {
            return false;
        };
        let lazy_tail = self.without_vec(cx.tcx, cx.typeck_results().expr_ty(tail));
        let bounds = cx
            .tcx
            .explicit_item_bounds(opaque_id)
            .iter_instantiated_copied(cx.tcx, alias.args)
            .map(|bound| bound.map(|(clause, _)| replace_ty(cx.tcx, clause, output, lazy_tail)));
        let Some(lifetimes) = self.required_lifetimes(cx, bounds) else {
            return false;
        };
        let has_param = self.lazy_iter.has_param();
        if !carries_borrow(self.lazy_iter) {
            return lifetimes.is_empty() || !has_param;
        }
        let in_scope = lifetimes_in_scope(cx.tcx, owner);
        let captured = captured_lifetimes(cx.tcx, opaque_id);
        // With one lifetime in scope, a `+ '_` bound and the borrow can only
        // mean that one. With two, only borrow checking could compare them.
        let outlives = lifetimes.is_empty()
            || (!has_param
                && in_scope.len() == 1
                && lifetimes.iter().all(|lifetime| !lifetime.is_static()));
        outlives
            && in_scope.iter().all(|lifetime| captured.contains(lifetime))
            && !borrows_owned_place(cx, owner, self.source)
    }
}

/// `Map<I, fn(T) -> &T>`, which has the same iterator traits as `I` and lends
/// its items the way `.iter()` on the `Vec` does, so the closures of the later
/// stages still type-check against it.
fn lending<'tcx>(cx: &LateContext<'tcx>, iterator: Ty<'tcx>, item: Ty<'tcx>) -> Option<Ty<'tcx>> {
    let tcx = cx.tcx;
    let map_id = *lookup_path_str(tcx, PathNS::Type, "core::iter::Map").first()?;
    let lent = Ty::new_imm_ref(tcx, tcx.lifetimes.re_erased, item);
    let lend = tcx.mk_fn_sig_safe_rust_abi([item], lent);
    let lend = Ty::new_fn_ptr(tcx, ty::Binder::dummy(lend));
    Some(Ty::new_adt(
        tcx,
        tcx.adt_def(map_id),
        tcx.mk_args(&[iterator.into(), lend.into()]),
    ))
}

fn replace_ty<'tcx, T: TypeFoldable<TyCtxt<'tcx>>>(
    tcx: TyCtxt<'tcx>,
    value: T,
    from: Ty<'tcx>,
    to: Ty<'tcx>,
) -> T {
    value.fold_with(&mut BottomUpFolder {
        tcx,
        ty_op: |ty| if ty == from { to } else { ty },
        lt_op: |region| region,
        ct_op: |constant| constant,
    })
}

/// Returns the function whose only return value is `tail`. Every return of one
/// `impl Trait` has the same type, so a second one ties `tail` to its own.
fn sole_return_owner<'tcx>(cx: &LateContext<'tcx>, tail: &'tcx Expr<'tcx>) -> Option<LocalDefId> {
    let body_id = cx.enclosing_body?;
    let owner = cx.tcx.hir_body_owner_def_id(body_id);
    let ExprKind::Block(block, _) = cx.tcx.hir_body(body_id).value.kind else {
        return None;
    };
    if !matches!(cx.tcx.def_kind(owner), DefKind::Fn | DefKind::AssocFn)
        || block.expr?.hir_id != tail.hir_id
    {
        return None;
    }
    let early_return = for_each_expr_without_closures(block, |expr| match expr.kind {
        ExprKind::Ret(_) => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    });
    early_return.is_none().then_some(owner)
}

fn lifetimes_in_scope(tcx: TyCtxt<'_>, owner: LocalDefId) -> Vec<DefId> {
    let mut lifetimes = Vec::new();
    let mut scope = Some(owner.to_def_id());
    while let Some(id) = scope {
        let generics = tcx.generics_of(id);
        lifetimes.extend(
            generics
                .own_params
                .iter()
                .filter(|param| matches!(param.kind, ty::GenericParamDefKind::Lifetime))
                .map(|param| param.def_id),
        );
        scope = generics.parent;
    }
    let signature = tcx.fn_sig(owner).instantiate_identity().skip_norm_wip();
    lifetimes.extend(signature.bound_vars().iter().filter_map(|var| match var {
        ty::BoundVariableKind::Region(ty::BoundRegionKind::Named(id)) => Some(id),
        _ => None,
    }));
    lifetimes
}

fn captured_lifetimes(tcx: TyCtxt<'_>, opaque: DefId) -> Vec<DefId> {
    let Some(opaque) = opaque.as_local() else {
        return Vec::new();
    };
    tcx.opaque_captured_lifetimes(opaque)
        .iter()
        .filter_map(|(lifetime, _)| match *lifetime {
            ResolvedArg::EarlyBound(id) | ResolvedArg::LateBound(_, _, id) => Some(id.to_def_id()),
            _ => None,
        })
        .collect()
}
