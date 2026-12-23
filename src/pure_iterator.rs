//! Decides whether an iterator can run later, or for fewer items, without
//! moving a side effect. The answer comes from the iterator's type, which names
//! every adapter, closure, and function in the chain, including one bound to a
//! variable on an earlier line.
//!
//! An iterator, call, or expression the check does not recognize counts as a
//! side effect. One it does recognize can still panic, drop a value, or read
//! shared state, and the known problems in `intermediate_collect.rs` list those
//! cases.

use std::ops::ControlFlow;

use clippy_utils::sym;
use clippy_utils::ty::{
    get_iterator_item_ty, implements_trait, is_recursively_primitive_type, needs_ordered_drop,
};
use clippy_utils::visitors::for_each_expr_without_closures;
use rustc_attr_ir::lang_items::LangItem;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{BorrowKind, Expr, ExprKind, Mutability, UnOp};
use rustc_infer::infer::TyCtxtInferExt;
use rustc_lint::LateContext;
use rustc_middle::ty::adjustment::{Adjust, DerefAdjustKind};
use rustc_middle::ty::{
    self, Ty, TyCtxt, TypeSuperVisitable, TypeVisitable, TypeVisitableExt, TypeVisitor,
    TypeckResults,
};
use rustc_span::def_id::DefId;
use rustc_trait_selection::infer::InferCtxtExt;

pub(crate) fn is_pure<'tcx>(cx: &LateContext<'tcx>, iterator: Ty<'tcx>) -> bool {
    iterator.visit_with(&mut EffectFinder { cx }).is_continue()
}

/// Breaks at the first part of a type that can have a side effect.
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
