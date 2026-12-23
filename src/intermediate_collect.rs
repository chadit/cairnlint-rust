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
//! a borrow from an item or take a second iterator of `&T`. If the chain still
//! yields `&T` at `sum` or `product`, the result type must also accept `T`.
//! Test code and macro output are skipped.
//!
//! Removing `collect::<Vec<u64>>()` can leave an earlier closure without enough
//! type information. The lint also misses `Send` and `Sync` bounds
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
use clippy_utils::res::MaybeResPath;
use clippy_utils::ty::{
    get_iterator_item_ty, implements_trait, is_recursively_primitive_type, needs_ordered_drop,
};
use clippy_utils::visitors::{for_each_expr, for_each_expr_without_closures};
use clippy_utils::{get_parent_expr, sym};
use rustc_attr_ir::lang_items::LangItem;
use rustc_data_structures::fx::FxHashSet;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{BorrowKind, Expr, ExprKind, HirId, Mutability, Node, UnOp};
use rustc_hir_typeck::expr_use_visitor::{Delegate, ExprUseVisitor, PlaceBase, PlaceWithHirId};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_infer::traits::{Obligation, ObligationCause};
use rustc_lint::{LateContext, LateLintPass, declare_lint, declare_lint_pass};
use rustc_middle::middle::resolve_bound_vars::ResolvedArg;
use rustc_middle::mir::FakeReadCause;
use rustc_middle::ty::adjustment::{Adjust, DerefAdjustKind};
use rustc_middle::ty::{
    self, BottomUpFolder, Ty, TyCtxt, TypeFoldable, TypeSuperVisitable, TypeVisitable,
    TypeVisitableExt, TypeVisitor, TypeckResults, Unnormalized,
};
use rustc_span::Span;
use rustc_span::def_id::{DefId, LocalDefId};
use rustc_trait_selection::infer::InferCtxtExt;
use rustc_trait_selection::traits::ObligationCtxt;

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
        let lazy_args = match iterator_method {
            Some("size_hint") => return false,
            // The lending stand-in would hide a missing `Sum<T>` or `Product<T>` impl.
            // Earlier stages already passed their checks. Rebuilding `filter` over
            // the lazy iterator would leave its predicate expecting `&&T` instead of `&T`.
            Some("sum" | "product")
                if self.lends_items
                    && get_iterator_item_ty(cx, vec_args.type_at(0))
                        == get_iterator_item_ty(cx, self.vec_iter) =>
            {
                cx.tcx.mk_args(&[self.lazy_iter.into(), vec_args[1]])
            }
            _ => self.without_vec(cx.tcx, vec_args),
        };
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

/// Type checking erases lifetimes, so even a `'static` borrow can look local.
fn carries_borrow(ty: Ty<'_>) -> bool {
    ty.visit_with(&mut BorrowFinder).is_break()
}

struct BorrowFinder;

impl<'tcx> TypeVisitor<TyCtxt<'tcx>> for BorrowFinder {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'tcx>) -> ControlFlow<()> {
        match *ty.kind() {
            // The type of a closure or function also spells out its signature,
            // and a lifetime there is not a borrow it holds.
            ty::Closure(_, args) => args.as_closure().upvar_tys().visit_with(self),
            ty::FnDef(..) => ControlFlow::Continue(()),
            _ => ty.super_visit_with(self),
        }
    }

    fn visit_region(&mut self, _: ty::Region<'tcx>) -> ControlFlow<()> {
        ControlFlow::Break(())
    }
}

/// True when a closure captures something that could store a borrow. A capture
/// it only reads, such as a `HashSet<&str>` behind `contains`, cannot.
fn can_store_borrow(cx: &LateContext<'_>, closure: DefId) -> bool {
    let Some(closure) = closure.as_local() else {
        return true;
    };
    cx.tcx.closure_captures(closure).iter().any(|capture| {
        let ty = capture.place.ty();
        let is_read_only = matches!(
            capture.info.capture_kind,
            ty::UpvarCapture::ByRef(ty::BorrowKind::Immutable)
        ) && ty.is_freeze(cx.tcx, cx.typing_env());
        !is_read_only && carries_borrow(ty)
    })
}

/// Returns the locals `expr` names that are bound outside it, so a closure's own
/// parameters and bindings are left out.
fn outer_locals<'tcx>(cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) -> FxHashSet<HirId> {
    let mut locals = FxHashSet::default();
    for_each_expr(cx.tcx, expr, |part| {
        locals.extend(part.res_local_id());
        ControlFlow::<()>::Continue(())
    });
    locals.retain(|&local| {
        !cx.tcx
            .hir_parent_id_iter(local)
            .any(|parent| parent == expr.hir_id)
    });
    locals
}

/// A parameter is left out because whatever it borrows from outlives the body.
fn is_borrowing_let(cx: &LateContext<'_>, local: HirId) -> bool {
    let is_param = cx
        .tcx
        .hir_parent_iter(local)
        .find(|(_, node)| !matches!(node, Node::Pat(_) | Node::PatField(_)))
        .is_some_and(|(_, node)| matches!(node, Node::Param(_)));
    !is_param && carries_borrow(cx.typeck_results().node_type(local))
}

/// A returned lazy iterator cannot borrow locals, owned parameters, or
/// temporaries because the function drops them before the caller can iterate.
fn borrows_owned_place<'tcx>(
    cx: &LateContext<'tcx>,
    owner: LocalDefId,
    expr: &'tcx Expr<'tcx>,
) -> bool {
    if outer_locals(cx, expr)
        .iter()
        .any(|&local| is_borrowing_let(cx, local))
    {
        return true;
    }
    let mut borrows = OwnedPlaceBorrows { found: false };
    let Ok(()) = ExprUseVisitor::for_clippy(cx, owner, &mut borrows).walk_expr(expr);
    borrows.found
}

struct OwnedPlaceBorrows {
    found: bool,
}

impl<'tcx> Delegate<'tcx> for OwnedPlaceBorrows {
    fn borrow(&mut self, place: &PlaceWithHirId<'tcx>, _: HirId, _: ty::BorrowKind) {
        let is_static = matches!(place.place.base, PlaceBase::StaticItem);
        // A place reached through a reference belongs to whoever lent it.
        let is_lent = place.place.deref_tys().any(Ty::is_ref);
        self.found |= !is_static && !is_lent;
    }

    // The default counts a copy as a borrow, but a copy leaves nothing borrowed.
    fn copy(&mut self, _: &PlaceWithHirId<'tcx>, _: HirId) {}

    fn consume(&mut self, _: &PlaceWithHirId<'tcx>, _: HirId) {}

    fn use_cloned(&mut self, _: &PlaceWithHirId<'tcx>, _: HirId) {}

    fn mutate(&mut self, _: &PlaceWithHirId<'tcx>, _: HirId) {}

    fn fake_read(&mut self, _: &PlaceWithHirId<'tcx>, _: FakeReadCause, _: HirId) {}
}

/// The iterator type includes adapters bound to locals, so it can reveal
/// side effects outside the expression that calls `collect`.
fn is_pure<'tcx>(cx: &LateContext<'tcx>, iterator: Ty<'tcx>) -> bool {
    iterator.visit_with(&mut EffectFinder { cx }).is_continue()
}

struct EffectFinder<'a, 'tcx> {
    cx: &'a LateContext<'tcx>,
}

impl<'tcx> TypeVisitor<TyCtxt<'tcx>> for EffectFinder<'_, 'tcx> {
    type Result = ControlFlow<()>;

    fn visit_ty(&mut self, ty: Ty<'tcx>) -> ControlFlow<()> {
        let pure = match *ty.kind() {
            // The arguments of these two name the types they work on, not
            // iterators they run.
            ty::Closure(id, _) => return keep_going(is_pure_closure(self.cx, id)),
            ty::FnDef(id, _) => return keep_going(is_pure_fn(self.cx, id)),
            ty::FnPtr(..) => false,
            ty::Param(_) | ty::Alias(..) | ty::Dynamic(..) => !is_callable(self.cx, ty),
            _ => true,
        };
        keep_going(pure && iterates_quietly(self.cx, ty))?;
        ty.super_visit_with(self)
    }
}

fn keep_going(pure: bool) -> ControlFlow<()> {
    if pure {
        ControlFlow::Continue(())
    } else {
        ControlFlow::Break(())
    }
}

fn is_callable<'tcx>(cx: &LateContext<'tcx>, ty: Ty<'tcx>) -> bool {
    let Some(fn_once) = cx.tcx.lang_items().fn_once_trait() else {
        return true;
    };
    let (infcx, param_env) = cx.tcx.infer_ctxt().build_with_typing_env(cx.typing_env());
    let arguments = infcx.next_ty_var(rustc_span::DUMMY_SP);
    infcx
        .type_implements_trait(fn_once, [ty, arguments], param_env)
        .may_apply()
}

/// True for a type that is not iterated at all, and for one whose iterator is a
/// standard in-memory one, other than `ExtractIf`, over items with no `Drop`
/// impl to run.
fn iterates_quietly<'tcx>(cx: &LateContext<'tcx>, ty: Ty<'tcx>) -> bool {
    let implements = |name| {
        cx.tcx
            .get_diagnostic_item(name)
            .filter(|&id| implements_trait(cx, ty, id, &[]))
    };
    let iterator = if implements(sym::Iterator).is_some() {
        Some(ty)
    } else if let Some(into_iterator) = implements(sym::IntoIterator) {
        // `flat_map` and `flatten` hold a collection and run the iterator it
        // turns into.
        cx.get_associated_type(ty, into_iterator, sym::IntoIter)
    } else {
        return true;
    };
    iterator.is_some_and(|iterator| {
        iterator
            .ty_adt_def()
            .is_some_and(|adt| is_in_memory_module(cx, adt.did()) && !is_extract_if(cx, adt.did()))
            && get_iterator_item_ty(cx, iterator).is_some_and(|item| !runs_drop_impl(cx, item))
    })
}

/// An adapter such as `map` or `filter` drops the items it consumes or rejects,
/// so a lazy chain would run their `Drop` impl between the later stages. A
/// generic item gets the benefit of the doubt.
fn runs_drop_impl<'tcx>(cx: &LateContext<'tcx>, item: Ty<'tcx>) -> bool {
    !item.has_param() && needs_ordered_drop(cx, item)
}

/// An iterator from `core`, `alloc`, or `std::collections` does no I/O of its
/// own. The rest of `std` has ones such as `io::Lines` and `mpsc::Iter`, where
/// `next` reads a file or takes a message.
fn is_in_memory_module(cx: &LateContext<'_>, id: DefId) -> bool {
    match cx.tcx.crate_name(id.krate) {
        sym::core | sym::alloc => true,
        sym::std => cx
            .tcx
            .def_path(id)
            .data
            .first()
            .and_then(|module| module.data.get_opt_name())
            .is_some_and(|module| module.as_str() == "collections"),
        _ => false,
    }
}

/// Every standard collection names its `extract_if` iterator `ExtractIf`. It
/// removes each match as it advances, so stopping early would leave the rest of
/// the matches in the collection.
fn is_extract_if(cx: &LateContext<'_>, id: DefId) -> bool {
    cx.tcx.item_name(id).as_str() == "ExtractIf"
}

fn is_pure_closure(cx: &LateContext<'_>, id: DefId) -> bool {
    let Some(local_id) = id.as_local() else {
        return false;
    };
    let typeck = cx.tcx.typeck(local_id);
    let body = cx.tcx.hir_body_owned_by(local_id);
    for_each_expr_without_closures(body.value, |expr| {
        keep_going(is_pure_step(cx, typeck, expr))
    })
    .is_none()
}

/// Judges one expression on its own, since the caller visits every expression
/// inside it too.
fn is_pure_step<'tcx>(
    cx: &LateContext<'tcx>,
    typeck: &TypeckResults<'tcx>,
    expr: &Expr<'tcx>,
) -> bool {
    let is_primitive =
        |operand: &Expr<'_>| is_recursively_primitive_type(typeck.expr_ty(operand).peel_refs());
    let runs_deref_impl = typeck
        .expr_adjustments(expr)
        .iter()
        .any(|step| matches!(step.kind, Adjust::Deref(DerefAdjustKind::Overloaded(_))));
    if runs_deref_impl {
        return false;
    }
    match expr.kind {
        ExprKind::Lit(_)
        | ExprKind::Field(..)
        | ExprKind::Tup(_)
        | ExprKind::Array(_)
        | ExprKind::Repeat(..)
        | ExprKind::Struct(..)
        | ExprKind::Cast(..)
        | ExprKind::DropTemps(_)
        | ExprKind::Block(..)
        | ExprKind::Let(_)
        | ExprKind::If(..)
        | ExprKind::Match(..)
        | ExprKind::AddrOf(BorrowKind::Ref, Mutability::Not, _) => true,
        ExprKind::Path(ref path) => !matches!(
            typeck.qpath_res(path, expr.hir_id),
            Res::Def(
                DefKind::Static {
                    mutability: Mutability::Mut,
                    ..
                },
                _
            )
        ),
        // A raw pointer can point at memory that something else changes.
        ExprKind::Unary(UnOp::Deref, pointer) => typeck.expr_ty(pointer).is_ref(),
        ExprKind::Unary(_, operand) => is_primitive(operand),
        ExprKind::Binary(_, left, right) => is_primitive(left) && is_primitive(right),
        ExprKind::Index(..) => !typeck.is_method_call(expr),
        ExprKind::Call(callee, _) => {
            matches!(*typeck.expr_ty(callee).kind(), ty::FnDef(id, _) if is_pure_fn(cx, id))
        }
        ExprKind::MethodCall(..) => typeck
            .type_dependent_def_id(expr.hir_id)
            .is_some_and(|id| is_pure_fn(cx, id)),
        _ => false,
    }
}

/// A tuple struct or variant constructor, or a conversion that builds one value
/// from another. `From` is here because the blanket `Into` impl only calls it.
fn is_pure_fn(cx: &LateContext<'_>, id: DefId) -> bool {
    if matches!(cx.tcx.def_kind(id), DefKind::Ctor(..)) {
        return true;
    }
    let Some(owner) = cx.tcx.trait_of_assoc(id) else {
        return false;
    };
    cx.tcx.is_lang_item(id, LangItem::CloneFn)
        || (cx.tcx.is_diagnostic_item(sym::ToOwned, owner)
            && cx.tcx.item_name(id).as_str() == "to_owned")
        || matches!(
            cx.tcx.get_diagnostic_name(owner),
            Some(sym::ToString | sym::Into | sym::From)
        )
}
