//! Answers what a type or an expression borrows. Type checking erases lifetimes,
//! so these checks see that a borrow is there but not where it comes from, and
//! a caller has to treat each one as the borrow it is worried about.

use std::ops::ControlFlow;

use clippy_utils::res::MaybeResPath;
use clippy_utils::visitors::for_each_expr;
use rustc_data_structures::fx::FxHashSet;
use rustc_hir::{Expr, HirId, Node};
use rustc_hir_typeck::expr_use_visitor::{Delegate, ExprUseVisitor, PlaceBase, PlaceWithHirId};
use rustc_lint::LateContext;
use rustc_middle::mir::FakeReadCause;
use rustc_middle::ty::{self, Ty, TyCtxt, TypeSuperVisitable, TypeVisitable, TypeVisitor};
use rustc_span::def_id::{DefId, LocalDefId};

/// True when a value of this type holds a borrow, a `'static` one included.
pub(crate) fn carries_borrow(ty: Ty<'_>) -> bool {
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
pub(crate) fn can_store_borrow(cx: &LateContext<'_>, closure: DefId) -> bool {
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
pub(crate) fn outer_locals<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'tcx>,
) -> FxHashSet<HirId> {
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
pub(crate) fn is_borrowing_let(cx: &LateContext<'_>, local: HirId) -> bool {
    let is_param = cx
        .tcx
        .hir_parent_iter(local)
        .find(|(_, node)| !matches!(node, Node::Pat(_) | Node::PatField(_)))
        .is_some_and(|(_, node)| matches!(node, Node::Param(_)));
    !is_param && carries_borrow(cx.typeck_results().node_type(local))
}

/// True when `expr` borrows something that `owner` drops on return: one of its
/// locals, a parameter it takes by value, or a temporary.
pub(crate) fn borrows_owned_place<'tcx>(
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
