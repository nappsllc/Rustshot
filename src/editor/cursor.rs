//! What is under the pointer, for its cursor, the hover outline and a
//! press: the chrome first (toolbar, its popovers, the mini-toolbar, the
//! color ring, the size label's menu button, the notice and the hint
//! card: the arrow),
//! then typing and Text mode (and the crop frame), the selected objects'
//! handles, the capture selection's handles (resize it with every tool;
//! only within [`HANDLE_HIT`] of the 8 handles, so drawing next to them
//! still draws), an object a press would pick up (the move cursor), then
//! the tool's own cursor (no tool: moving the selection inside it).
//!
//! The object picked up is the topmost one hit, except inside a region
//! (pixelate, blur, invert, hit on its whole area): a non-region object
//! hit beneath it is more specific and wins. The region keeps the pointer
//! where nothing else is under it and on its border ([`Edit::obj_at`]).
//! The Edit window has no capture selection; its crop frame takes every
//! press while it is up, whatever the tool.
//!
//! While the magnifier's crosshair is drawn under the pointer the system
//! pointer is hidden ([`Edit::pointer_at`]): the hardware cursor leads the
//! composited frame by a refresh, so the two would drift apart. It shows
//! again over everything that has a cursor of its own (the chrome, an
//! object to pick up, a handle, text), with the magnifier off, off the
//! capture and while the overlay does not have the keyboard focus.
//!
//! The pencil and the marker have no cross: a circle as wide as their
//! stroke is drawn at the pointer instead ([`Edit::tip_at`]), and the
//! system pointer hidden the same way.
//!
//! Objects are picked up with the select tool and with no tool; a drawing
//! tool draws, over an object too, unless Ctrl is held: then it picks up
//! the object as well (on empty canvas Ctrl is the tool's own).

use super::*;

/// What the pointer is over.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Under {
    /// A cursor, nothing to pick up.
    Cursor(Cursor),
    /// Object `i`: a press picks it up (a drag moves it, a click selects).
    Grab(usize),
}

impl Edit {
    /// The object a press at `p` picks up instead of drawing (the topmost
    /// one hit), see the module docs.
    pub(super) fn grab_at(&self, p: Pt, mods: Mods) -> Option<usize> {
        if self.tool.is_some_and(|t| t != Tool::Select) && !mods.ctrl {
            return None;
        }
        self.obj_at(p)
    }

    /// The capture selection's handle under `p` (the overlay only: the
    /// Edit window has none), whatever the tool: within
    /// [`HANDLE_HIT`] of one of its 8 handles, not along the edges between.
    pub(super) fn sel_handle_at(&self, p: Pt) -> Option<Handle> {
        let sr = self.sel.filter(|_| self.host.is_none())?;
        let reach = HANDLE_HIT * self.ui_scale();
        handle_points(sr).into_iter().find(|(_, q)| (q.x - p.x).hypot(q.y - p.y) <= reach).map(|(h, _)| h)
    }

    /// The overlay's chrome under `p` (the toolbar and its popovers, the
    /// mini-toolbar, the size label, the notice, the hint card, a tip).
    pub(super) fn on_chrome(&self, p: Pt) -> bool {
        if self.obj.mini.as_ref().is_some_and(|m| m.contains(p)) {
            return true;
        }
        if self.host.is_some() {
            return false;
        }
        if self.toolbar.as_ref().is_some_and(|t| t.contains(p)) {
            return true;
        }
        // The size label is a button (its menu) with no tool or the
        // select tool; with a drawing tool a press on it draws.
        if self.on_label(p) {
            return true;
        }
        let Some(sc) = &self.scene else { return false };
        let px = |r: &compose::PxRect| p.x >= r.x0 as f32 && p.x < r.x1 as f32 && p.y >= r.y0 as f32 && p.y < r.y1 as f32;
        [compose::El::Toast, compose::El::Hint, compose::El::Tip].iter().any(|&e| sc.rects(e).iter().any(px))
    }

    /// The cursor of an interaction in progress (`None`: none).
    fn drag_cursor(&self, p: Pt) -> Option<Cursor> {
        Some(match &self.interact {
            Interact::None => return None,
            Interact::MoveSel { .. } | Interact::ObjMove { .. } | Interact::ObjPoint { .. } => Cursor::Move,
            Interact::Resize { handle, .. } | Interact::ObjResize { handle, .. } => handle_cursor(*handle),
            Interact::Pick(_) => Cursor::Arrow,
            Interact::Marquee { .. } => Cursor::Arrow,
            Interact::Snip => return self.snip_cursor(p),
            Interact::Drawing { .. } | Interact::NewSel { .. } => Cursor::Cross,
        })
    }

    /// What is under `p` (image coordinates) with modifiers `mods`.
    pub(super) fn under(&self, p: Pt, mods: Mods) -> Under {
        use Under::Cursor as C;
        if let Some(c) = self.drag_cursor(p) {
            return C(c);
        }
        // The color ring takes the pointer while it is open.
        if self.assist.ring.is_some() {
            return C(Cursor::Arrow);
        }
        if self.on_chrome(p) {
            return C(Cursor::Arrow);
        }
        if self.pick.as_ref().is_some_and(|k| k.eyedrop) {
            return C(Cursor::Cross);
        }
        if self.text.is_some() || self.in_cedit(p) {
            return C(Cursor::IBeam);
        }
        if let Some(c) = self.snip_cursor(p) {
            return C(c);
        }
        if !self.obj.sel.is_empty()
            && let Some(h) = self.obj_handle_at(p)
        {
            return C(match h {
                select::OHandle::Box(h) => handle_cursor(h),
                select::OHandle::Point(..) => Cursor::Move,
            });
        }
        // The capture selection's handles, with every tool, come before
        // the objects (they sit on its edge) and the tool.
        if let Some(h) = self.sel_handle_at(p) {
            return C(handle_cursor(h));
        }
        if let Some(i) = self.grab_at(p, mods) {
            return Under::Grab(i);
        }
        match self.tool {
            Some(Tool::Select) => C(Cursor::Arrow),
            Some(_) => C(Cursor::Cross),
            None if self.sel.is_some_and(|sr| hit(sr, p)) && self.host.is_none() => C(Cursor::Move),
            None => C(Cursor::Cross),
        }
    }

    /// The pointer's cursor at `p`.
    pub(super) fn cursor_at(&self, p: Pt, mods: Mods) -> Cursor {
        match self.under(p, mods) {
            Under::Cursor(c) => c,
            Under::Grab(_) => Cursor::Move,
        }
    }

    /// The magnifier's crosshair is drawn through the pointer at `p` (see
    /// [`Edit::assist_scene`]).
    pub(super) fn crosshair_at(&self, p: Pt) -> bool {
        self.mag_on() && self.mouse_px(p).is_some()
    }

    /// The pointer to show at `p`, the overlay's one cursor resolver: the
    /// cursor of what is under it ([`Edit::cursor_at`]), or none where the
    /// crosshair stands in for it (the cross there, and the drags that
    /// draw it: a new region, a resize, the ruler), while the overlay
    /// has the keyboard focus (`focused`). The pencil's and the marker's
    /// tip stands in for it too.
    pub(super) fn pointer_at(&self, p: Pt, mods: Mods, focused: bool) -> Cursor {
        if focused && self.tip_at(p, mods).is_some() {
            return Cursor::Hidden;
        }
        let c = self.cursor_at(p, mods);
        let drag = !matches!(self.interact, Interact::None);
        if focused && (c == Cursor::Cross || drag) && self.crosshair_at(p) { Cursor::Hidden } else { c }
    }

    /// The object outlined under the pointer at `p`: one a press would
    /// pick up, not selected already, while nothing is dragged.
    pub(super) fn hover_obj(&self, p: Pt, mods: Mods) -> Option<usize> {
        match self.under(p, mods) {
            Under::Grab(i) if !self.obj.sel.contains(&i) => Some(i),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod cursor_tests;
