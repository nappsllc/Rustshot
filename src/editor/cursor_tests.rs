//! The cursor per region (chrome, objects, handles, the tool) and picking
//! objects up with the select tool or none: hover outline, drag moves
//! (snapping, one undo step), click selects. A drawing tool draws over
//! them, and picks them up while Ctrl is held.

use super::super::tests::{edit_of, preview_app};
use super::super::*;
use super::Under;

const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };
const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };
const VK_CONTROL: u32 = 0x11;
const SEL: FRect = FRect { x: 100.0, y: 80.0, w: 1200.0, h: 760.0 };
const RED: C4 = C4::rgb(240, 68, 56);

fn ed(a: &mut App) -> &mut Edit {
    edit_of(a)
}
fn down(a: &mut App, x: i32, y: i32) {
    a.on_event(Ev::Down { x, y });
}
fn mv(a: &mut App, x: i32, y: i32) {
    a.on_event(Ev::Move { x, y });
}
fn up(a: &mut App, x: i32, y: i32) {
    a.on_event(Ev::Up { x, y });
}
fn drag(a: &mut App, from: (i32, i32), to: (i32, i32)) {
    down(a, from.0, from.1);
    mv(a, (from.0 + to.0) / 2, (from.1 + to.1) / 2);
    mv(a, to.0, to.1);
    up(a, to.0, to.1);
}
fn click(a: &mut App, x: i32, y: i32) {
    down(a, x, y);
    up(a, x, y);
}

struct Held;
fn hold(m: Mods) -> Held {
    FAKE_MODS.with(|c| c.set(Some(m)));
    Held
}
impl Drop for Held {
    fn drop(&mut self) {
        FAKE_MODS.with(|c| c.set(Some(Mods::default())));
    }
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Obj {
    Obj::Rect { r: FRect { x, y, w, h }, color: RED, width: 4.0 }
}

/// An editor over `SEL` (or nothing selected) with `objs` committed and
/// tool `tool`, a frame prepared (the chrome laid out).
fn with(sel: Option<FRect>, objs: Vec<Obj>, tool: Option<Tool>) -> App {
    let mut a = preview_app(theme::DARK, sel);
    a.focus_tries = u8::MAX;
    for o in objs {
        ed(&mut a).commit_object(o);
    }
    ed(&mut a).tool = tool;
    ed(&mut a).prepare(None, (0, 0), Instant::now());
    a
}

fn at(e: &Edit, x: f32, y: f32) -> Cursor {
    e.cursor_at(Pt::new(x, y), NONE)
}

fn mid(r: FRect) -> Pt {
    Pt::new(r.x + r.w / 2.0, r.y + r.h / 2.0)
}

/// The outline of the rect at (300, 300, 200, 100) (its top edge).
const ON: (i32, i32) = (350, 301);

#[test]
fn cursor_per_region_with_a_drawing_tool() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Rect));
    let e = ed(&mut a);
    // An object or empty canvas: the tool's cross.
    assert_eq!(at(e, 350.0, 301.0), Cursor::Cross);
    assert_eq!(e.under(Pt::new(350.0, 301.0), NONE), Under::Cursor(Cursor::Cross));
    assert_eq!(e.hover_obj(Pt::new(350.0, 301.0), NONE), None);
    assert_eq!(at(e, 1000.0, 600.0), Cursor::Cross);
    assert_eq!(at(e, 400.0, 350.0), Cursor::Cross, "inside a hollow rect: no hit");
    // The chrome: the toolbar (every button) is the arrow.
    let tb = e.toolbar.clone().expect("toolbar");
    assert_eq!(e.cursor_at(mid(tb.bar), NONE), Cursor::Arrow);
    for it in &tb.items {
        assert_eq!(e.cursor_at(mid(it.r), NONE), Cursor::Arrow, "{:?}", it.kind);
    }
    // The size label draws with a drawing tool, is a button (its menu)
    // with none.
    // (Its left end: without a Record button (macOS tests) the label
    // follows the freeform toggle and its right part is under the bar.)
    let label = e.label_at.expect("size label");
    let end = Pt::new(label.x + 4.0, label.y + label.h / 2.0);
    assert!(!tb.contains(end), "{label:?} {:?}", tb.bar);
    assert_eq!(e.cursor_at(end, NONE), Cursor::Cross);
    e.tool = None;
    assert_eq!(e.cursor_at(end, NONE), Cursor::Arrow);
}

#[test]
fn drawing_tools_pick_up_only_with_ctrl() {
    let all = [
        Tool::Path, Tool::Line, Tool::Arrow, Tool::Rect, Tool::Ellipse, Tool::Marker, Tool::Text, Tool::Counter,
        Tool::Pixelate, Tool::Invert, Tool::Callout, Tool::Spotlight, Tool::Magnify, Tool::Blur, Tool::Ruler,
    ];
    for t in all {
        let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(t));
        let e = ed(&mut a);
        assert_eq!(e.grab_at(Pt::new(350.0, 301.0), NONE), None, "{t:?}");
        assert_ne!(at(e, 350.0, 301.0), Cursor::Move, "{t:?}");
        assert_eq!(e.hover_obj(Pt::new(350.0, 301.0), NONE), None, "{t:?}");
        assert_eq!(e.cursor_at(Pt::new(350.0, 301.0), CTRL), Cursor::Move, "{t:?} with Ctrl");
        assert_eq!(e.hover_obj(Pt::new(350.0, 301.0), CTRL), Some(0), "{t:?} with Ctrl");
        assert_eq!(e.grab_at(Pt::new(1000.0, 600.0), CTRL), None, "{t:?}: empty canvas");
    }
}

#[test]
fn cursor_with_no_tool_and_the_select_tool() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], None);
    let e = ed(&mut a);
    assert_eq!(at(e, 350.0, 301.0), Cursor::Move);
    assert_eq!(e.hover_obj(Pt::new(350.0, 301.0), NONE), Some(0));
    // The capture selection: its handles resize, inside moves it, outside draws a new one.
    assert_eq!(at(e, SEL.x, SEL.y), Cursor::SizeNWSE);
    assert_eq!(at(e, SEL.x1(), SEL.y + SEL.h / 2.0), Cursor::SizeWE);
    assert_eq!(at(e, 1000.0, 600.0), Cursor::Move);
    assert_eq!(at(e, 1500.0, 900.0), Cursor::Cross);
    e.tool = Some(Tool::Select);
    assert_eq!(at(e, 350.0, 301.0), Cursor::Move);
    assert_eq!(at(e, 1000.0, 600.0), Cursor::Arrow);
}

#[test]
fn chrome_with_nothing_selected_and_the_color_ring() {
    // The hint card is up while nothing is selected.
    let mut a = with(None, Vec::new(), None);
    let e = ed(&mut a);
    // Faded in.
    e.prepare(None, (0, 0), Instant::now() + std::time::Duration::from_millis(300));
    let hint = e.scene.as_ref().unwrap().rects(compose::El::Hint).to_vec();
    assert!(!hint.is_empty(), "hint card shown");
    let h = hint[0];
    let c = Pt::new((h.x0 + h.x1) as f32 / 2.0, (h.y0 + h.y1) as f32 / 2.0);
    assert_eq!(e.cursor_at(c, NONE), Cursor::Arrow);
    assert_eq!(at(e, 50.0, 50.0), Cursor::Cross);
    // The color ring takes the pointer.
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Rect));
    a.on_event(Ev::Right { down: true, x: 700, y: 400 });
    assert!(ed(&mut a).assist.ring.is_some());
    assert_eq!(at(ed(&mut a), 1000.0, 600.0), Cursor::Arrow);
}

#[test]
fn selected_object_handles_and_mini_toolbar() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Select));
    click(&mut a, ON.0, ON.1);
    assert_eq!(ed(&mut a).obj.sel, vec![0], "a click selects it");
    // (Selected with a drawing tool on, as a callout just placed is.)
    ed(&mut a).tool = Some(Tool::Arrow);
    ed(&mut a).prepare(None, ON, Instant::now());
    let e = ed(&mut a);
    // The SE handle: on the frame 6 px out.
    assert_eq!(at(e, 506.0, 406.0), Cursor::SizeNWSE);
    assert_eq!(at(e, 506.0, 350.0), Cursor::SizeWE);
    let m = e.obj.mini.clone().expect("mini-toolbar");
    assert_eq!(e.cursor_at(mid(m.r), NONE), Cursor::Arrow);
    // No hover outline for the selected one.
    assert_eq!(e.hover_obj(Pt::new(350.0, 301.0), NONE), None);
    // The handle resizes, with the drawing tool still on.
    drag(&mut a, (506, 406), (566, 456));
    assert_eq!(crate::objects::edit::sel_box(&ed(&mut a).objects[0], None).unwrap(), FRect { x: 300.0, y: 300.0, w: 260.0, h: 150.0 });
    assert_eq!(ed(&mut a).objects.len(), 1);
}

#[test]
fn a_drag_moves_an_object_in_one_undo_step() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Select));
    let hi = ed(&mut a).hi;
    {
        let _m = hold(ALT); // no snapping
        drag(&mut a, ON, (ON.0 + 37, ON.1 + 20));
    }
    let e = ed(&mut a);
    assert_eq!(e.objects.len(), 1, "moved, nothing drawn");
    assert_eq!(crate::objects::edit::sel_box(&e.objects[0], None).unwrap(), FRect { x: 337.0, y: 320.0, w: 200.0, h: 100.0 });
    assert_eq!(e.hi, hi + 1, "one undo step");
    assert_eq!(e.obj.sel, vec![0]);
    assert_eq!(e.tool, Some(Tool::Select));
    a.on_event(Ev::Key { vk: 'Z' as u32, up: false, repeat: false, mods: CTRL });
    assert_eq!(crate::objects::edit::sel_box(&ed(&mut a).objects[0], None).unwrap(), FRect { x: 300.0, y: 300.0, w: 200.0, h: 100.0 });
}

#[test]
fn moves_snap_to_other_objects() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0), rect(700.0, 520.0, 100.0, 100.0)], Some(Tool::Select));
    down(&mut a, 720, 521);
    mv(&mut a, 730, 400);
    mv(&mut a, 740, 305);
    let b = crate::objects::edit::sel_box(&ed(&mut a).objects[1], None).unwrap();
    assert_eq!(b.y, 300.0, "snapped to the other's top: {b:?}");
    assert!(!ed(&mut a).obj.guides.is_empty());
    up(&mut a, 740, 305);
    assert_eq!(ed(&mut a).objects.len(), 2);
}

#[test]
fn drawing_tools_draw_over_an_object() {
    for t in [Tool::Path, Tool::Marker, Tool::Rect, Tool::Arrow, Tool::Pixelate, Tool::Blur, Tool::Spotlight] {
        let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(t));
        // Drawn twice: over the rect, then from the new object's own edge.
        for n in [2, 3] {
            drag(&mut a, ON, (450, 380));
            assert_eq!(ed(&mut a).objects.len(), n, "{t:?}");
        }
        let e = ed(&mut a);
        assert_eq!(crate::objects::edit::sel_box(&e.objects[0], None).unwrap(), FRect { x: 300.0, y: 300.0, w: 200.0, h: 100.0 }, "not moved");
        assert!(e.obj.sel.is_empty());
    }
}

/// Ctrl held with a drawing tool: a drag moves the object (one undo step),
/// a click selects it, the tool stays; on empty canvas it still draws.
#[test]
fn ctrl_picks_up_without_switching_tools() {
    for t in [Tool::Path, Tool::Marker, Tool::Rect, Tool::Arrow, Tool::Text, Tool::Callout, Tool::Blur, Tool::Ruler] {
        let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(t));
        let hi = ed(&mut a).hi;
        {
            let _m = hold(Mods { alt: true, ..CTRL }); // no snapping
            drag(&mut a, ON, (ON.0 + 37, ON.1 + 20));
        }
        let e = ed(&mut a);
        assert_eq!(e.objects.len(), 1, "{t:?}: moved, nothing drawn");
        assert_eq!(crate::objects::edit::sel_box(&e.objects[0], None).unwrap(), FRect { x: 337.0, y: 320.0, w: 200.0, h: 100.0 });
        assert_eq!((e.hi, e.tool), (hi + 1, Some(t)));
        e.obj.sel.clear();
        {
            let _m = hold(CTRL);
            click(&mut a, ON.0 + 37, ON.1 + 20);
        }
        let e = ed(&mut a);
        assert_eq!((e.obj.sel.clone(), e.objects.len(), e.tool), (vec![0], 1, Some(t)), "{t:?}: selected");
    }
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Path));
    {
        let _m = hold(CTRL);
        drag(&mut a, (800, 500), (900, 600));
    }
    assert_eq!(ed(&mut a).objects.len(), 2, "empty canvas: drawn");
}

#[test]
fn no_tool_moves_objects_before_the_selection() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], None);
    {
        let _m = hold(ALT);
        drag(&mut a, ON, (ON.0 + 10, ON.1 + 10));
    }
    let e = ed(&mut a);
    assert_eq!(e.sel, Some(SEL), "the capture selection stays");
    assert_eq!(crate::objects::edit::sel_box(&e.objects[0], None).unwrap().x, 310.0);
    // Elsewhere inside, the selection moves.
    drag(&mut a, (1000, 600), (1010, 600));
    assert_eq!(ed(&mut a).sel.map(|s| s.x), Some(SEL.x + 10.0));
}

#[test]
fn hover_outline_follows_the_pointer() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Select));
    mv(&mut a, ON.0, ON.1);
    assert_eq!(ed(&mut a).obj.hover, Some(0));
    ed(&mut a).prepare(None, ON, Instant::now());
    let u = ed(&mut a).scene.as_ref().unwrap().osel.clone().expect("hover outline");
    assert_eq!(u.hover.len(), 1);
    assert!(u.boxes.is_empty() && u.square.is_empty(), "no selection chrome");
    let f = u.hover[0];
    assert!(f.x < 300.0 && f.y < 300.0 && f.x1() > 500.0, "{f:?}");
    // A drawing tool: none, but while Ctrl is down.
    ed(&mut a).tool = Some(Tool::Ellipse);
    mv(&mut a, ON.0 + 1, ON.1);
    assert_eq!(ed(&mut a).obj.hover, None);
    a.on_event(Ev::Key { vk: VK_CONTROL, up: false, repeat: false, mods: CTRL });
    assert_eq!(ed(&mut a).obj.hover, Some(0));
    a.on_event(Ev::Key { vk: VK_CONTROL, up: true, repeat: false, mods: NONE });
    assert_eq!(ed(&mut a).obj.hover, None);
    ed(&mut a).tool = Some(Tool::Select);
    mv(&mut a, ON.0, ON.1);
    assert_eq!(ed(&mut a).obj.hover, Some(0));
    // Off it: gone.
    mv(&mut a, 1000, 600);
    assert_eq!(ed(&mut a).obj.hover, None);
    ed(&mut a).prepare(None, (1000, 600), Instant::now());
    assert!(ed(&mut a).scene.as_ref().unwrap().osel.is_none());
}

#[test]
fn callout_tool_click_types_and_drag_draws() {
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Callout));
    drag(&mut a, (400, 300), (600, 400));
    a.on_event(Ev::Char('h' as u16));
    a.on_event(Ev::Key { vk: crate::wind::key::ESCAPE, up: false, repeat: false, mods: NONE });
    assert!(ed(&mut a).obj.cedit.is_none());
    assert_eq!(ed(&mut a).objects.len(), 1);
    let b = crate::objects::edit::sel_box(&ed(&mut a).objects[0], None).unwrap();
    let c = (b.x as i32 + 20, b.y as i32 + 20);
    let key = |a: &mut App| a.on_event(Ev::Key { vk: crate::wind::key::ESCAPE, up: false, repeat: false, mods: NONE });
    click(&mut a, c.0, c.1);
    assert_eq!(ed(&mut a).obj.cedit.as_ref().map(|c| c.idx), Some(0), "a click types in it");
    assert_eq!(ed(&mut a).objects.len(), 1);
    key(&mut a);
    ed(&mut a).obj.sel.clear();
    // A drag from it draws another, the first stays put.
    drag(&mut a, c, (c.0 + 200, c.1 + 150));
    assert_eq!(ed(&mut a).objects.len(), 2, "drawn");
    assert_eq!(crate::objects::edit::sel_box(&ed(&mut a).objects[0], None).unwrap(), b, "not moved");
}

fn pix(x: f32, y: f32, w: f32, h: f32) -> Obj {
    Obj::Pixelate { r: FRect { x, y, w, h }, cell: 12.0 }
}

/// Pixelate regions just drawn: the select tool picks another object up,
/// beside a region and under it alike.
#[test]
fn select_tool_picks_up_an_object_under_a_region() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Pixelate));
    // A region beside the rect, then one over it (both drawn on empty space).
    drag(&mut a, (800, 300), (1000, 500));
    drag(&mut a, (260, 250), (560, 460));
    assert_eq!(ed(&mut a).objects.len(), 3, "two regions drawn");
    ed(&mut a).tool = Some(Tool::Select);
    let e = ed(&mut a);
    // The rect's outline, under the second region: the rect.
    assert_eq!(e.under(Pt::new(ON.0 as f32, ON.1 as f32), NONE), Under::Grab(0));
    assert_eq!(e.hover_obj(Pt::new(ON.0 as f32, ON.1 as f32), NONE), Some(0));
    // The region where nothing else is: the region; its border too.
    assert_eq!(e.under(Pt::new(400.0, 350.0), NONE), Under::Grab(2), "inside the hollow rect");
    assert_eq!(e.under(Pt::new(900.0, 400.0), NONE), Under::Grab(1));
    assert_eq!(e.under(Pt::new(261.0, 300.0), NONE), Under::Grab(2), "its edge");
    // A drag on the outline moves the rect, a click selects it.
    {
        let _m = hold(ALT);
        drag(&mut a, ON, (ON.0 + 20, ON.1 + 10));
    }
    let e = ed(&mut a);
    assert_eq!(crate::objects::edit::sel_box(&e.objects[0], None).unwrap(), FRect { x: 320.0, y: 310.0, w: 200.0, h: 100.0 });
    assert_eq!(e.objects.len(), 3, "nothing drawn");
    assert_eq!(e.obj.sel, vec![0]);
    click(&mut a, ON.0 + 20, ON.1 + 10);
    assert_eq!(ed(&mut a).obj.sel, vec![0]);
}

/// The rule under a region (Pixelate, Blur, Invert) for every tool and
/// the select tool: the more specific object beneath wins inside it; a
/// region over a region, the top one; selected, its handles first.
#[test]
fn region_prefers_the_object_beneath() {
    let regions = [
        pix(250.0, 250.0, 300.0, 200.0),
        Obj::Blur { r: FRect { x: 250.0, y: 250.0, w: 300.0, h: 200.0 }, sigma: 10.0 },
        Obj::Invert { r: FRect { x: 250.0, y: 250.0, w: 300.0, h: 200.0 } },
    ];
    for reg in regions {
        for t in [None, Some(Tool::Select), Some(Tool::Pixelate), Some(Tool::Arrow)] {
            let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0), reg.clone()], t);
            let e = ed(&mut a);
            assert_eq!(e.obj_at(Pt::new(350.0, 301.0)), Some(0), "{reg:?} {t:?}");
            assert_eq!(e.obj_at(Pt::new(400.0, 350.0)), Some(1), "{reg:?} {t:?}");
            assert_eq!(e.obj_at(Pt::new(252.0, 350.0)), Some(1), "{reg:?} {t:?}: its edge");
        }
    }
    // A region over a region: the top one (neither is more specific).
    let mut a = with(Some(SEL), vec![pix(200.0, 200.0, 400.0, 400.0), pix(300.0, 300.0, 100.0, 100.0)], Some(Tool::Pixelate));
    assert_eq!(ed(&mut a).obj_at(Pt::new(350.0, 350.0)), Some(1));
    // An object over the region: still the topmost.
    let mut a = with(Some(SEL), vec![pix(250.0, 250.0, 300.0, 200.0), rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Pixelate));
    assert_eq!(ed(&mut a).obj_at(Pt::new(350.0, 301.0)), Some(1));
}

/// The capture selection's handles resize it with every tool: the resize
/// cursor on them, a drag resizes; next to them the tool draws; a
/// selected object's handle there still wins.
#[test]
fn selection_handles_resize_with_every_tool() {
    let all = [
        Tool::Select, Tool::Path, Tool::Line, Tool::Arrow, Tool::Rect, Tool::Ellipse, Tool::Marker, Tool::Text, Tool::Counter,
        Tool::Pixelate, Tool::Invert, Tool::Callout, Tool::Spotlight, Tool::Magnify, Tool::Blur, Tool::Ruler,
    ];
    let se = (SEL.x1() as i32, SEL.y1() as i32);
    let e_mid = (SEL.x1() as i32, (SEL.y + SEL.h / 2.0) as i32);
    for t in all {
        let mut a = with(Some(SEL), Vec::new(), Some(t));
        let e = ed(&mut a);
        assert_eq!(at(e, se.0 as f32, se.1 as f32), Cursor::SizeNWSE, "{t:?}");
        assert_eq!(at(e, e_mid.0 as f32 - 3.0, e_mid.1 as f32), Cursor::SizeWE, "{t:?}");
        drag(&mut a, se, (se.0 + 40, se.1 + 20));
        let e = ed(&mut a);
        assert_eq!(e.sel, Some(FRect { w: SEL.w + 40.0, h: SEL.h + 20.0, ..SEL }), "{t:?}");
        assert!(e.objects.is_empty() && e.text.is_none() && e.ruler.is_none(), "{t:?}: nothing drawn");
        // Away from the handles (on the edge, inside): the tool.
        let mut a = with(Some(SEL), Vec::new(), Some(t));
        let e = ed(&mut a);
        let near = Pt::new(SEL.x1() - 30.0, SEL.y1() - 30.0);
        assert_ne!(at(e, near.x, near.y), Cursor::SizeNWSE, "{t:?}");
        assert_ne!(at(e, SEL.x + SEL.w / 4.0, SEL.y + 1.0), Cursor::SizeNS, "{t:?}: the edge between handles");
    }
    // Drawing that starts next to a handle still draws.
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Rect));
    drag(&mut a, (se.0 - 30, se.1 - 30), (se.0 - 200, se.1 - 150));
    assert_eq!(ed(&mut a).objects.len(), 1);
    assert_eq!(ed(&mut a).sel, Some(SEL));
    // A selected object's handle on the selection's corner beats it.
    let mut a = with(Some(SEL), vec![rect(SEL.x1() - 200.0, SEL.y1() - 100.0, 200.0, 100.0)], Some(Tool::Arrow));
    ed(&mut a).obj.sel = vec![0];
    ed(&mut a).prepare(None, se, Instant::now());
    {
        let _m = hold(ALT);
        drag(&mut a, (se.0 + 6, se.1 + 6), (se.0 - 40, se.1 - 20));
    }
    let e = ed(&mut a);
    assert_eq!(e.sel, Some(SEL), "the selection did not resize");
    assert_eq!(crate::objects::edit::sel_box(&e.objects[0], None).unwrap().w, 154.0);
}

/// The Edit window: no capture selection; its canvas is resized by the
/// crop frame, which takes presses whatever tool was on.
#[test]
fn edit_window_crop_frame_with_a_drawing_tool() {
    let img = PixBuf::from_pixel(400, 300, [200, 210, 220, 255]);
    let mut c = host::Canvas::new(img, Vec::new(), Config::default(), theme::DARK);
    let area = FRect { x: 0.0, y: 40.0, w: 1200.0, h: 720.0 };
    c.set_rects(area, FRect { x: 0.0, y: 0.0, w: 1200.0, h: 40.0 }, FRect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 }, 1.0);
    c.key('R' as u32, false, false, NONE);
    let corner = c.view.to_win(Pt::new(400.0, 300.0));
    assert_eq!(c.cursor(corner), Cursor::Cross, "the rect tool, no frame");
    c.key('C' as u32, false, false, NONE);
    assert_eq!(c.cursor(corner), Cursor::SizeNWSE, "the crop frame's corner");
    c.press(corner);
    c.moved(c.view.to_win(Pt::new(350.0, 260.0)), true);
    c.release(c.view.to_win(Pt::new(350.0, 260.0)));
    c.key(crate::wind::key::RETURN, false, false, NONE);
    assert_eq!(c.crop(), Some(FRect { x: 0.0, y: 0.0, w: 350.0, h: 260.0 }), "cropped");
}

/// The Edit window: the same rule through its canvas (window points):
/// outside the canvas (the status bar, the side list) the arrow, an
/// object with a drawing tool the cross, the select tool the move cursor.
#[test]
fn edit_window_cursor_per_region() {
    let img = PixBuf::from_pixel(400, 300, [200, 210, 220, 255]);
    let mut c = host::Canvas::new(img, vec![rect(100.0, 100.0, 150.0, 80.0)], Config::default(), theme::DARK);
    let area = FRect { x: 0.0, y: 40.0, w: 1200.0, h: 720.0 };
    c.set_rects(area, FRect { x: 0.0, y: 0.0, w: 1200.0, h: 40.0 }, FRect { x: 0.0, y: 0.0, w: 1200.0, h: 800.0 }, 1.0);
    c.key('R' as u32, false, false, NONE);
    let on = c.view.to_win(Pt::new(150.0, 101.0));
    assert_eq!(c.cursor(on), Cursor::Cross);
    assert_eq!(c.cursor(c.view.to_win(Pt::new(175.0, 140.0))), Cursor::Cross, "inside the hollow rect");
    assert_eq!(c.cursor(Pt::new(600.0, 790.0)), Cursor::Arrow, "below the canvas");
    c.key('B' as u32, false, false, NONE);
    assert_eq!(c.cursor(on), Cursor::Cross, "the blur tool draws too");
    {
        let _m = hold(CTRL);
        assert_eq!(c.cursor(on), Cursor::Move, "Ctrl picks up");
    }
    c.key('V' as u32, false, false, NONE);
    assert_eq!(c.cursor(on), Cursor::Move);
}

// ---- the pointer hidden under the crosshair ---------------------------------

fn ptr(e: &Edit, x: f32, y: f32) -> Cursor {
    e.pointer_at(Pt::new(x, y), NONE, true)
}

/// The system pointer is hidden exactly where the magnifier's crosshair
/// is drawn through it, and nowhere else.
#[test]
fn pointer_hidden_only_where_the_crosshair_is() {
    // Nothing selected, no tool: the crosshair, no pointer.
    let mut a = with(None, Vec::new(), None);
    let e = ed(&mut a);
    e.assist.dismiss_hint(Instant::now());
    e.prepare(None, (700, 500), Instant::now());
    assert!(e.crosshair_at(Pt::new(700.0, 500.0)));
    assert!(e.scene.as_ref().unwrap().cross.is_some(), "the crosshair is drawn");
    assert_eq!(ptr(e, 700.0, 500.0), Cursor::Hidden);
    // Not focused: the pointer stays.
    assert_eq!(e.pointer_at(Pt::new(700.0, 500.0), NONE, false), Cursor::Cross);
    // Off the capture: no crosshair, the pointer.
    assert!(!e.crosshair_at(Pt::new(-1.0, 500.0)));
    assert_eq!(ptr(e, -1.0, 500.0), Cursor::Cross);
    let (w, h) = (e.shot.size.0 as f32, e.shot.size.1 as f32);
    assert_eq!(ptr(e, w, h - 1.0), Cursor::Cross);
    // The magnifier off: the pointer.
    e.cfg.magnifier = false;
    assert!(!e.crosshair_at(Pt::new(700.0, 500.0)));
    assert_eq!(ptr(e, 700.0, 500.0), Cursor::Cross);
    // The hint card is chrome: the arrow over it, even with the crosshair.
    let mut a = with(None, Vec::new(), None);
    let e = ed(&mut a);
    e.prepare(None, (0, 0), Instant::now() + std::time::Duration::from_millis(300));
    let h = e.scene.as_ref().unwrap().rects(compose::El::Hint)[0];
    let c = Pt::new((h.x0 + h.x1) as f32 / 2.0, (h.y0 + h.y1) as f32 / 2.0);
    assert!(e.crosshair_at(c));
    assert_eq!(e.pointer_at(c, NONE, true), Cursor::Arrow);
    // A selection made, no tool: no crosshair (the toolbar instead).
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], None);
    let e = ed(&mut a);
    for (x, y, want) in [(1000.0, 600.0, Cursor::Move), (1500.0, 900.0, Cursor::Cross), (SEL.x, SEL.y, Cursor::SizeNWSE), (350.0, 301.0, Cursor::Move)] {
        assert_eq!(ptr(e, x, y), want, "({x}, {y})");
    }
    // Drawing tools: no crosshair either.
    e.tool = Some(Tool::Rect);
    assert_eq!(ptr(e, 1000.0, 600.0), Cursor::Cross);
}

/// The Ruler keeps the crosshair over the canvas: hidden there (an object
/// shows the move cursor), the arrow over the toolbar, a selected
/// object's handles their own cursor.
#[test]
fn pointer_with_the_ruler() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Ruler));
    let e = ed(&mut a);
    assert_eq!(ptr(e, 1000.0, 600.0), Cursor::Hidden);
    assert_eq!(ptr(e, 350.0, 301.0), Cursor::Hidden, "over an object too");
    let tb = e.toolbar.clone().expect("toolbar");
    assert!(e.crosshair_at(mid(tb.bar)));
    assert_eq!(e.pointer_at(mid(tb.bar), NONE, true), Cursor::Arrow);
    for it in &tb.items {
        assert_eq!(e.pointer_at(mid(it.r), NONE, true), Cursor::Arrow, "{:?}", it.kind);
    }
    // A selected object's handle: the resize cursor.
    e.obj.sel = vec![0];
    e.prepare(None, (506, 406), Instant::now());
    assert_eq!(ptr(e, 506.0, 406.0), Cursor::SizeNWSE);
    assert_eq!(ptr(e, 1000.0, 600.0), Cursor::Hidden);
    // A drag with the ruler: hidden while it draws.
    e.obj.sel.clear();
    down(&mut a, 900, 500);
    mv(&mut a, 1000, 560);
    assert!(matches!(ed(&mut a).interact, Interact::Drawing { .. }));
    assert_eq!(ptr(ed(&mut a), 1000.0, 560.0), Cursor::Hidden);
    up(&mut a, 1000, 560);
}

/// Drawing a new region and resizing it keep the crosshair (and no
/// pointer) through the drag; the region drawn: the pointer is back.
#[test]
fn pointer_while_a_region_is_drawn_and_resized() {
    let mut a = with(None, Vec::new(), None);
    down(&mut a, 200, 150);
    mv(&mut a, 600, 400);
    assert!(matches!(ed(&mut a).interact, Interact::NewSel { .. }));
    assert_eq!(ptr(ed(&mut a), 600.0, 400.0), Cursor::Hidden);
    up(&mut a, 600, 400);
    ed(&mut a).prepare(None, (600, 400), Instant::now());
    assert!(!ed(&mut a).crosshair_at(Pt::new(600.0, 400.0)), "a region: the toolbar, no crosshair");
    assert_eq!(ptr(ed(&mut a), 600.0, 400.0), Cursor::SizeNWSE, "its corner handle, at once");
    // Hovering a handle: its cursor; dragging it: the crosshair stands in.
    assert_eq!(ptr(ed(&mut a), 200.0, 150.0), Cursor::SizeNWSE);
    down(&mut a, 200, 150);
    mv(&mut a, 180, 130);
    assert!(matches!(ed(&mut a).interact, Interact::Resize { .. }));
    assert_eq!(ptr(ed(&mut a), 180.0, 130.0), Cursor::Hidden);
    up(&mut a, 180, 130);
    assert_eq!(ptr(ed(&mut a), 180.0, 130.0), Cursor::SizeNWSE);
}

/// The color ring and text suppress the crosshair: the pointer is theirs.
#[test]
fn pointer_where_the_crosshair_is_suppressed() {
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Ruler));
    a.on_event(Ev::Right { down: true, x: 700, y: 400 });
    assert!(ed(&mut a).assist.ring.is_some());
    assert!(!ed(&mut a).crosshair_at(Pt::new(1000.0, 600.0)));
    assert_eq!(ptr(ed(&mut a), 1000.0, 600.0), Cursor::Arrow);
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Text));
    click(&mut a, 600, 400);
    assert!(ed(&mut a).text.is_some());
    ed(&mut a).tool = Some(Tool::Ruler);
    assert!(!ed(&mut a).crosshair_at(Pt::new(600.0, 400.0)));
    assert_eq!(ptr(ed(&mut a), 600.0, 400.0), Cursor::IBeam);
}

/// The overlay's one resolver through the driver: hidden over the
/// crosshair while focused; focus lost, then Esc, bring the pointer back.
#[test]
fn pointer_restored_on_focus_loss_and_close() {
    use crate::wind::Driver;
    let mut a = with(None, Vec::new(), None);
    ed(&mut a).assist.dismiss_hint(Instant::now());
    mv(&mut a, 700, 500);
    assert_eq!(a.cursor(), Cursor::Hidden);
    a.on_event(Ev::Focus(false));
    assert_eq!(a.cursor(), Cursor::Cross, "another window has the focus");
    a.on_event(Ev::Focus(true));
    assert_eq!(a.cursor(), Cursor::Hidden);
    // The magnifier turned off: the pointer.
    ed(&mut a).cfg.magnifier = false;
    assert_eq!(a.cursor(), Cursor::Cross);
    ed(&mut a).cfg.magnifier = true;
    a.on_event(Ev::Key { vk: crate::wind::key::ESCAPE, up: false, repeat: false, mods: NONE });
    assert!(!matches!(a.st, State::Edit(_)), "Esc closes the overlay");
    assert_eq!(a.cursor(), Cursor::Arrow, "closed: the pointer");
}

/// The pencil and the marker: a circle as wide as the stroke stands in
/// for the pointer where a press draws, and nowhere else.
#[test]
fn pen_tip_replaces_the_pointer_where_a_press_draws() {
    let mut a = with(Some(SEL), vec![rect(300.0, 300.0, 200.0, 100.0)], Some(Tool::Path));
    let e = ed(&mut a);
    let tip = |e: &Edit, x: f32, y: f32| e.tip_at(Pt::new(x, y), NONE);
    for t in [Tool::Path, Tool::Marker] {
        e.tool = Some(t);
        assert_eq!(tip(e, 1000.0, 600.0).map(|t| (t.c, t.d)), Some((Pt::new(1000.0, 600.0), e.mem.size(t))), "{t:?}");
        assert_eq!(ptr(e, 1000.0, 600.0), Cursor::Hidden);
        assert_eq!(e.pointer_at(Pt::new(1000.0, 600.0), NONE, false), Cursor::Cross, "no focus: the pointer");
        // Over an object too, unless Ctrl picks it up: then its cursor.
        let on = Pt::new(350.0, 301.0);
        assert!(e.tip_at(on, NONE).is_some());
        assert_eq!((e.tip_at(on, CTRL), e.pointer_at(on, CTRL, true)), (None, Cursor::Move));
        // The region's handles.
        assert_eq!((tip(e, SEL.x, SEL.y), ptr(e, SEL.x, SEL.y)), (None, Cursor::SizeNWSE));
        // The toolbar, and off the capture.
        let bar = mid(e.toolbar.as_ref().expect("toolbar").bar);
        assert_eq!((e.tip_at(bar, NONE), e.pointer_at(bar, NONE, true)), (None, Cursor::Arrow));
        assert_eq!(tip(e, -5.0, 300.0), None);
    }
    // A selected object's handle.
    e.obj.sel = vec![0];
    e.prepare(None, (506, 406), Instant::now());
    assert_eq!((tip(e, 506.0, 406.0), ptr(e, 506.0, 406.0)), (None, Cursor::SizeNWSE));
    e.obj.sel.clear();
    for t in [None, Some(Tool::Select), Some(Tool::Rect), Some(Tool::Line), Some(Tool::Text)] {
        e.tool = t;
        assert_eq!(tip(e, 1000.0, 600.0), None, "{t:?}");
    }
}

/// The circle follows a plain move (each asks for a frame), a stroke and
/// the wheel's size, and goes with the pointer onto the toolbar; the
/// frames painted piecewise match a full one.
#[test]
fn pen_tip_follows_the_pointer() {
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Path));
    let shown = |a: &mut App| ed(a).scene.as_ref().unwrap().pen_tip.map(|t| (t.c.x as i32, t.c.y as i32, t.d));
    a.frame();
    for (x, y) in [(700, 500), (704, 500), (900, 620)] {
        mv(&mut a, x, y);
        let e = ed(&mut a);
        assert!(e.track_tip(Pt::new(x as f32, y as f32)), "a frame is due");
        let before = e.scene.clone();
        e.prepare(None, (x, y), Instant::now());
        let r = e.dirty_rects(before.as_ref());
        assert!(r.iter().any(|r| x >= r.x0 && x < r.x1 && y >= r.y0 && y < r.y1), "({x}, {y}) is repainted: {r:?}");
        let d = e.mem.size(Tool::Path);
        assert_eq!(shown(&mut a), Some((x, y, d)));
    }
    a.on_event(Ev::Wheel { delta: 120, x: 900, y: 620 });
    a.frame();
    assert_eq!(shown(&mut a), Some((900, 620, ed(&mut a).mem.size(Tool::Path))), "the new size at once");
    down(&mut a, 900, 620);
    mv(&mut a, 950, 640);
    a.frame();
    assert!(matches!(ed(&mut a).interact, Interact::Drawing { .. }));
    assert_eq!(shown(&mut a).map(|t| (t.0, t.1)), Some((950, 640)), "while it draws");
    up(&mut a, 950, 640);
    // Off the canvas: one more frame takes it away, then none is due.
    let bar = mid(ed(&mut a).toolbar.as_ref().expect("toolbar").bar);
    assert!(ed(&mut a).track_tip(bar));
    mv(&mut a, bar.x as i32, bar.y as i32);
    a.frame();
    assert_eq!(shown(&mut a), None);
    assert!(!ed(&mut a).track_tip(bar));
}

/// On white, on black and on the pen's own color, 1 px and 50 px wide.
#[test]
fn pen_tip_shows_on_any_picture() {
    let mut a = with(Some(SEL), Vec::new(), Some(Tool::Path));
    let e = ed(&mut a);
    let ui = chrome::Ui { th: &e.th, s: 1.0, font: e.ui_font };
    for bg in [C4::rgb(255, 255, 255), C4::rgb(0, 0, 0), RED] {
        for d in [1.0, 3.0, 50.0] {
            let mut img = PixBuf::from_pixel(80, 80, [bg.r, bg.g, bg.b, 255]);
            let t = assist::PenUi { c: Pt::new(40.0, 40.0), d, color: RED };
            assist::pen_tip(&mut crate::uifb::Fb::new(img.as_raw_mut(), 80), &ui, &t);
            let b = assist::pen_tip_bounds(&ui, &t);
            let mut far = 0;
            for (i, p) in img.as_raw().chunks(4).enumerate() {
                let diff = p.iter().zip([bg.r, bg.g, bg.b]).map(|(a, b)| a.abs_diff(b) as i32).max().unwrap();
                let (x, y) = ((i % 80) as f32, (i / 80) as f32);
                assert!(diff == 0 || (x >= b.x.floor() && x < b.x1().ceil() && y >= b.y.floor() && y < b.y1().ceil()), "in its bounds");
                far += (diff > 80) as i32;
            }
            assert!(far >= 8, "{bg:?} {d}: {far} px stand out");
        }
    }
}
