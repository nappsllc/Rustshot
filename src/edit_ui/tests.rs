//! The Edit window without a window: the save flow's state machine, the
//! files it writes (the original never), the window driven with events
//! (tools, drawing at a zoom, zoom and pan, the list), preview PNGs of the
//! board's states dark and light (`RUSTSHOT_PREVIEW_DIR`), and the frame
//! time on a 4K capture.

use super::window::Window;
use super::*;
use crate::history::tests::TempRoot;
use crate::history::Meta;
use crate::objects::{CalloutStyle, FRect, Obj, Pt};
use crate::pixbuf::PixBuf;
use crate::theme::{DARK, LIGHT, Theme};
use crate::uifb::C4;
use crate::wind::{Ev, Mods};

#[test]
fn the_save_flow() {
    let mut f = Flow::default();
    // Save asks; the answer writes (and may be remembered).
    assert!(f.save(None, false).is_empty());
    assert_eq!(f.dialog, Some(Dialog::Choose { choice: Choice::Overwrite, dont_ask: false, close: false }));
    assert!(f.press(Btn::Pick(Choice::New), None).is_empty());
    assert!(f.press(Btn::DontAsk, None).is_empty());
    assert_eq!(f.press(Btn::Save, None), [Do::Write { choice: Choice::New, close: false, remember: true }]);
    assert_eq!(f.dialog, None);
    // Remembered: no question.
    assert_eq!(f.save(Some(Choice::Overwrite), false), [Do::Write { choice: Choice::Overwrite, close: false, remember: false }]);
    // Closing: nothing unsaved closes; unsaved asks.
    assert_eq!(f.close(false), [Do::Close]);
    assert!(f.close(true).is_empty());
    assert_eq!(f.dialog, Some(Dialog::Unsaved));
    assert!(f.close(true).is_empty(), "asked once");
    // Cancel stays, Discard closes, Save as copy writes a new file and closes.
    assert!(f.escape().is_empty() && f.dialog.is_none());
    f.close(true);
    assert_eq!(f.press(Btn::Discard, None), [Do::Close]);
    f.close(true);
    assert_eq!(f.press(Btn::SaveCopy, None), [Do::Write { choice: Choice::New, close: true, remember: false }]);
    // Save from the close question: asks which, then writes and closes.
    f.close(true);
    assert!(f.press(Btn::Save, None).is_empty());
    assert_eq!(f.dialog, Some(Dialog::Choose { choice: Choice::Overwrite, dont_ask: false, close: true }));
    assert_eq!(f.enter(None), [Do::Write { choice: Choice::Overwrite, close: true, remember: false }]);
    f.close(true);
    assert_eq!(f.press(Btn::Save, Some(Choice::New)), [Do::Write { choice: Choice::New, close: true, remember: false }]);
    // Buttons of the other question do nothing.
    f.close(true);
    assert!(f.press(Btn::DontAsk, None).is_empty() && f.dialog == Some(Dialog::Unsaved));
    assert_eq!(Choice::from_config("new"), Some(Choice::New));
    assert_eq!(Choice::from_config(""), None);
}

#[test]
fn edited_names() {
    let r = TempRoot::new("names");
    std::fs::create_dir_all(&r.0).unwrap();
    let p = r.0.join("2026-10-05_14-32.png");
    assert_eq!(edited_path(&p), r.0.join("2026-10-05_14-32-edited.png"));
    std::fs::write(r.0.join("2026-10-05_14-32-edited.png"), b"x").unwrap();
    assert_eq!(edited_path(&p), r.0.join("2026-10-05_14-32-edited_1.png"));
    let cfg = Config::default();
    assert_eq!(target(Choice::Overwrite, Some(&p), &cfg), p);
    // Never saved: a new file either way.
    let auto = target(Choice::Overwrite, None, &cfg);
    assert!(!auto.exists() && auto.extension().is_some());
}

/// Overwrite replaces the saved file's bytes under its own name (no
/// `_1` copy next to it) and the entry keeps pointing at it; Save as new
/// file writes `-edited` and the entry points there.
#[test]
fn overwrite_replaces_the_saved_file_in_place() {
    let (r, mut w) = window("over", page(400, 300), Vec::new(), DARK, 1.0);
    let saved = r.0.join("2026-10-05_14-32.png");
    let before = std::fs::read(&saved).unwrap();
    w.e.canvas.edit_mut_for_tests().push(Obj::Rect { r: FRect { x: 10.0, y: 10.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 });
    w.e.perform(Do::Write { choice: Choice::Overwrite, close: false, remember: false });
    let after = std::fs::read(&saved).unwrap();
    assert_ne!(after, before, "the bytes are replaced");
    let pic = PixBuf::from_png(&after).unwrap();
    assert_eq!(&pic.as_raw()[(10 * 400 + 30) * 4..][..3], &[0xF0, 0x44, 0x38], "the rectangle is in it");
    let names: Vec<String> = std::fs::read_dir(&r.0).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.ends_with(".png") || n.ends_with(".tmp")).collect();
    assert_eq!(names, ["2026-10-05_14-32.png"], "no copy, no temporary file");
    let e = w.e.store.get(&w.e.entry.id).unwrap();
    assert_eq!(e.meta.saved.as_deref(), Some(saved.as_path()), "the entry is the same file");
    assert_eq!(e.meta.bytes, after.len() as u64);
    assert!(e.meta.edited && !w.e.canvas.unsaved());
    // Again: still the same file.
    w.e.canvas.edit_mut_for_tests().push(Obj::Rect { r: FRect { x: 100.0, y: 100.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 });
    w.e.perform(Do::Write { choice: Choice::Overwrite, close: false, remember: false });
    assert!(!r.0.join("2026-10-05_14-32_1.png").exists());
    assert_eq!(w.e.entry.meta.saved.as_deref(), Some(saved.as_path()));
    // Save as new file: next to it, and the entry follows.
    w.e.canvas.edit_mut_for_tests().pop();
    w.e.perform(Do::Write { choice: Choice::New, close: false, remember: false });
    let edited = r.0.join("2026-10-05_14-32-edited.png");
    assert!(edited.is_file());
    assert_eq!(std::fs::read(&saved).unwrap().len() as u64, std::fs::metadata(&saved).unwrap().len());
    assert_eq!(w.e.store.get(&w.e.entry.id).unwrap().meta.saved.as_deref(), Some(edited.as_path()));
    assert_eq!(w.e.entry.meta.saved.as_deref(), Some(edited.as_path()), "the window's entry is refreshed");
}

/// A Save As that was cancelled (or failed) saves nothing: the edits stay
/// unsaved, so closing still asks. One that wrote a file saves the
/// objects it wrote, not the ones added since.
#[test]
fn a_cancelled_save_as_keeps_the_edits_unsaved() {
    let (r, mut w) = window("saveas", page(400, 300), Vec::new(), DARK, 1.0);
    let rect = Obj::Rect { r: FRect { x: 10.0, y: 10.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 };
    w.e.canvas.edit_mut_for_tests().push(rect.clone());
    let objs = w.e.canvas.objects().to_vec();
    let cancelled = crate::export::ExportResult { messages: vec![], error: true, done: vec![], upload: None };
    w.apply_done_for_tests(cancelled, true, objs.clone());
    assert!(w.e.canvas.unsaved(), "cancelled: still unsaved");
    let failed = crate::export::ExportResult { messages: vec![], error: true, done: vec![crate::export::Done::Failed("Save", "disk full".into())], upload: None };
    w.apply_done_for_tests(failed, true, objs.clone());
    assert!(w.e.canvas.unsaved(), "failed: still unsaved");
    at(&mut w, Ev::Close);
    assert_eq!(w.e.flow.dialog, Some(Dialog::Unsaved), "closing asks");
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    // Written: saved as of when it started (a later edit stays unsaved).
    let out = r.0.join("elsewhere.png");
    std::fs::write(&out, b"png").unwrap();
    let ok = crate::export::ExportResult { messages: vec![], error: false, done: vec![crate::export::Done::Saved(out.clone())], upload: None };
    w.apply_done_for_tests(ok, true, objs.clone());
    assert!(!w.e.canvas.unsaved());
    assert_eq!(w.e.entry.meta.saved.as_deref(), Some(out.as_path()), "the entry is refreshed");
    w.e.canvas.edit_mut_for_tests().push(rect);
    w.apply_done_for_tests(crate::export::ExportResult { messages: vec![], error: false, done: vec![crate::export::Done::Saved(out)], upload: None }, true, objs);
    assert!(w.e.canvas.unsaved(), "the objects added after it are not saved");
}

/// The entry was pruned or deleted while the window had it open: Save
/// still writes the user's file, says so, and the edits are saved.
#[test]
fn saving_after_the_entry_is_gone() {
    let (r, mut w) = window("gone", page(200, 100), Vec::new(), DARK, 1.0);
    w.e.canvas.edit_mut_for_tests().push(Obj::Rect { r: FRect { x: 10.0, y: 10.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 });
    w.e.store.delete(&w.e.entry.id, false).unwrap();
    w.e.perform(Do::Write { choice: Choice::New, close: false, remember: false });
    assert!(r.0.join("2026-10-05_14-32-edited.png").is_file());
    assert!(!w.e.canvas.unsaved());
    let (text, kind, _) = w.e.toast.clone().unwrap();
    assert_eq!(text, "Saved 2026-10-05_14-32-edited.png (History entry gone)");
    assert_eq!(kind, crate::editor::style::ToastKind::Info);
}

/// The daemon quitting: unsaved edits ask "Save changes?" (Cancel calls
/// the quit off); none close at once.
#[test]
fn quitting_asks_about_unsaved_edits() {
    let (_r, mut w) = window("quit", page(200, 100), Vec::new(), DARK, 1.0);
    w.e.quit();
    assert!(w.e.closing, "nothing unsaved: closes");
    let (_r2, mut w) = window("quit2", page(200, 100), Vec::new(), DARK, 1.0);
    w.e.canvas.edit_mut_for_tests().push(Obj::Rect { r: FRect { x: 10.0, y: 10.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 });
    w.e.quit();
    assert_eq!(w.e.flow.dialog, Some(Dialog::Unsaved));
    let _ = OPEN.take_cancelled();
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    assert!(!w.e.closing && !w.e.quitting);
    assert!(OPEN.take_cancelled(), "Cancel calls the quit off");
}

/// Text being typed counts as unsaved, and Save writes it.
#[test]
fn typed_text_is_unsaved_and_saved() {
    let (_r, mut w) = window("text", page(400, 300), Vec::new(), DARK, 1.0);
    let c = w.e.canvas.button("text").expect("the Text tool");
    click(&mut w, Pt::new(c.x + c.w / 2.0, c.y + c.h / 2.0));
    let p = w.e.canvas.view.to_win(Pt::new(100.0, 100.0));
    click(&mut w, p);
    for ch in "hi".encode_utf16() {
        at(&mut w, Ev::Char(ch));
    }
    assert!(w.e.canvas.unsaved(), "typing");
    w.e.perform(Do::Write { choice: Choice::New, close: false, remember: false });
    assert!(!w.e.canvas.unsaved());
    assert!(w.e.canvas.objects().iter().any(|o| matches!(o, Obj::Text { text, .. } if text == "hi")));
}

/// The pencil's circle in the Edit window: the stroke's width at the zoom,
/// in place of the pointer; it follows a plain move, and is not there over
/// the toolbar, with another tool, while panning or under a dialog.
#[test]
fn the_pen_tip_follows_the_pointer_at_any_zoom() {
    use crate::wind::{Cursor, Driver};
    let (_r, mut w) = window("pentip", page(400, 300), Vec::new(), DARK, 1.0);
    let pen = w.e.canvas.button("pencil").expect("the Pencil tool");
    let on_bar = Pt::new(pen.x + pen.w / 2.0, pen.y + pen.h / 2.0);
    click(&mut w, on_bar);
    assert_eq!(w.cursor(), Cursor::Arrow, "on its button");
    for _ in 0..2 {
        let v = w.e.canvas.view;
        let p = v.to_win(Pt::new(200.0, 150.0));
        let (x, y) = (p.x as i32, p.y as i32);
        at(&mut w, Ev::Move { x, y });
        let still = w.pixels().clone();
        assert!(w.event(Ev::Move { x: x + 30, y }), "a plain move draws it again");
        w.render();
        assert_ne!(w.pixels().as_raw(), still.as_raw());
        assert_eq!(w.cursor(), Cursor::Hidden);
        let t = w.e.canvas.pen_tip(Pt::new((x + 30) as f32, y as f32)).expect("the circle");
        assert_eq!(t.d, 3.0 * v.z, "the pencil is 3 px wide");
        w.e.canvas.zoom_by(2.0, p);
    }
    w.e.canvas.space = true;
    assert_eq!(w.cursor(), Cursor::Move, "panning");
    w.e.canvas.space = false;
    w.e.flow.dialog = Some(Dialog::Unsaved);
    assert_eq!(w.cursor(), Cursor::Arrow);
    w.e.flow.dialog = None;
    assert!(w.event(Ev::Move { x: on_bar.x as i32, y: on_bar.y as i32 }), "it goes");
    w.render();
    assert_eq!(w.cursor(), Cursor::Arrow);
}

/// A middle-button release does not end a left-button drag.
#[test]
fn a_middle_release_leaves_a_left_drag_alone() {
    let (_r, mut w) = window("middle", page(400, 300), Vec::new(), DARK, 1.0);
    let c = w.e.canvas.button("rect").expect("the Rectangle tool");
    click(&mut w, Pt::new(c.x + c.w / 2.0, c.y + c.h / 2.0));
    let v = w.e.canvas.view;
    let [a, m, b] = [(50.0, 50.0), (80.0, 70.0), (150.0, 120.0)].map(|(x, y)| v.to_win(Pt::new(x, y)));
    at(&mut w, Ev::Move { x: a.x as i32, y: a.y as i32 });
    at(&mut w, Ev::Down { x: a.x as i32, y: a.y as i32 });
    at(&mut w, Ev::Move { x: m.x as i32, y: m.y as i32 });
    at(&mut w, Ev::Middle { down: false, x: m.x as i32, y: m.y as i32 });
    assert!(w.e.canvas.objects().is_empty(), "the drag goes on");
    at(&mut w, Ev::Move { x: b.x as i32, y: b.y as i32 });
    at(&mut w, Ev::Up { x: b.x as i32, y: b.y as i32 });
    assert_eq!(w.e.canvas.objects().len(), 1);
    let Obj::Rect { r, .. } = &w.e.canvas.objects()[0] else { panic!("a rectangle") };
    assert!((r.w - 100.0).abs() < 3.0, "drawn to the last point: {r:?}");
}

/// A mock page like the board's (a side bar, cards).
fn page(w: u32, h: u32) -> PixBuf {
    let mut img = PixBuf::from_pixel(w, h, [0xF6, 0xF7, 0xF9, 255]);
    let mut rect = |x0: u32, y0: u32, x1: u32, y1: u32, c: [u8; 3]| {
        for y in y0..y1.min(h) {
            for x in x0..x1.min(w) {
                let i = ((y * w + x) * 4) as usize;
                img.as_raw_mut()[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
            }
        }
    };
    let k = w as f32 / 1180.0;
    let s = |v: f32| (v * k) as u32;
    rect(0, 0, s(208.0), h, [0xEE, 0xF0, 0xF4]);
    for (i, top) in [60.0f32, 250.0, 400.0].iter().enumerate() {
        rect(s(236.0), s(*top), s(1150.0), s(top + if i == 2 { 320.0 } else { 160.0 }), [0xFF, 0xFF, 0xFF]);
        rect(s(258.0), s(top + 22.0), s(296.0), s(top + 60.0), [[0x8E, 0x96, 0xE8], [0xF0, 0x84, 0x6B], [0x7D, 0xD3, 0xA8]][i]);
        rect(s(312.0), s(top + 26.0), s(1090.0), s(top + 38.0), [0xE6, 0xE8, 0xEE]);
    }
    rect(s(312.0), s(480.0), s(840.0), s(690.0), [0xDC, 0xE6, 0xF5]);
    img
}

fn red() -> C4 {
    C4::rgb(0xF0, 0x44, 0x38)
}

/// The board's objects: an arrow, numbers 1 and 2, the callout (front).
fn objects() -> Vec<Obj> {
    vec![
        Obj::Arrow { a: Pt::new(417.0, 653.0), b: Pt::new(615.0, 530.0), color: red(), width: 4.0 },
        Obj::Counter { c: Pt::new(275.0, 103.0), n: 1, color: red(), d: 32.0, tail: None },
        Obj::Counter { c: Pt::new(275.0, 292.0), n: 2, color: red(), d: 32.0, tail: None },
        Obj::Callout {
            fmt: Default::default(),
            r: FRect { x: 724.0, y: 120.0, w: 320.0, h: 92.0 },
            tail: Pt::new(780.0, 250.0),
            text: "Move this to the top, above the summary".into(),
            color: red(),
            size: 18.0,
            style: CalloutStyle::Rounded,
            fill: true,
        },
    ]
}

/// An Edit window over a History entry of `img` with `objs`, saved to a
/// file in the temp folder.
fn window(tag: &str, img: PixBuf, objs: Vec<Obj>, th: Theme, k: f32) -> (TempRoot, Window) {
    let root = TempRoot::new(tag);
    let st = Store::new(&root.0);
    let t = (2026, 10, 5, 14, 32, 0);
    let (id, dir) = st.reserve(t).unwrap();
    let saved = root.0.join("2026-10-05_14-32.png");
    std::fs::create_dir_all(&root.0).unwrap();
    std::fs::write(&saved, img.to_png().unwrap()).unwrap();
    let meta = Meta { captured: t, title: "#design-review".into(), app: "Slack".into(), saved: Some(saved), ..Meta::default() };
    st.write_shot(&dir, &img, &objs, None, &meta).unwrap();
    let e = st.get(&id).unwrap();
    let theme = if th == DARK { "dark" } else { "light" };
    let cfg = Config { theme: theme.into(), ..Config::default() };
    let canvas = Canvas::new(img, objs, cfg.clone(), th);
    let (_tx, rx) = crate::chan::channel();
    let mut w = Window::new(Edit::new(st, e, canvas, cfg), rx);
    w.scale = Some(k);
    w.event(Ev::Resize((W as f32 * k) as u32, (H as f32 * k) as u32));
    w.render();
    (root, w)
}

fn at(w: &mut Window, ev: Ev) {
    if w.event(ev) {
        w.render();
    }
}

fn click(w: &mut Window, p: Pt) {
    let (x, y) = (p.x as i32, p.y as i32);
    for e in [Ev::Move { x, y }, Ev::Down { x, y }, Ev::Up { x, y }] {
        at(w, e);
    }
}

fn drag(w: &mut Window, a: Pt, b: Pt) {
    at(w, Ev::Move { x: a.x as i32, y: a.y as i32 });
    at(w, Ev::Down { x: a.x as i32, y: a.y as i32 });
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        at(w, Ev::Move { x: (a.x + (b.x - a.x) * t) as i32, y: (a.y + (b.y - a.y) * t) as i32 });
    }
    at(w, Ev::Up { x: b.x as i32, y: b.y as i32 });
}

fn key(w: &mut Window, vk: u32, mods: Mods) {
    at(w, Ev::Key { vk, up: false, repeat: false, mods });
    at(w, Ev::Key { vk, up: true, repeat: false, mods });
}

#[test]
fn fit_matches_the_board_and_zoom_keeps_the_point() {
    let (_r, mut w) = window("fit", page(1180, 760), objects(), DARK, 1.0);
    // The layout with the OS's title bar above it (macOS's, under it,
    // moves the zoom control to the status bar at 1200 px:
    // `the_toolbar_clears_the_macos_traffic_lights`).
    w.e.chrome = crate::wind::Overlap::NONE;
    w.event(Ev::Resize(W, H));
    w.render();
    // 1180 x 760 in the board's canvas: 72 %.
    let z = (w.e.canvas.zoom() * 100.0).round();
    assert!((72.0..=73.0).contains(&z), "{z}");
    assert!(w.e.canvas.is_fit());
    // Ctrl+= zooms in a step; Ctrl+0 back to Fit; Ctrl+1 is 100 %.
    let ctrl = Mods { ctrl: true, ..Mods::default() };
    key(&mut w, 0xBB, ctrl);
    assert!((w.e.canvas.zoom() - 0.75).abs() < 1e-3 && !w.e.canvas.is_fit());
    key(&mut w, '1' as u32, ctrl);
    assert_eq!(w.e.canvas.zoom(), 1.0);
    key(&mut w, '0' as u32, ctrl);
    assert!(w.e.canvas.is_fit());
    // Zooming about a point keeps the image point under it.
    let p = Pt::new(600.0, 400.0);
    let before = w.e.canvas.view.to_img(p);
    w.e.canvas.zoom_by(2.0, p);
    let after = w.e.canvas.view.to_img(p);
    assert!((before.x - after.x).abs() < 1.0 && (before.y - after.y).abs() < 1.0, "{before:?} {after:?}");
    // The zoom control's Fit.
    let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
    assert!(!lay.zoom_in_status, "room for the zoom control in the strip at 1200 px");
    click(&mut w, Pt::new(lay.zoom.fit.x + 5.0, lay.zoom.fit.y + 5.0));
    assert!(w.e.canvas.is_fit());
}

#[test]
fn drawing_at_a_zoom_lands_in_image_coordinates() {
    let (_r, mut w) = window("draw", page(1180, 760), Vec::new(), DARK, 1.0);
    // The arrow tool from the docked toolbar.
    let arrow = w.e.canvas.button("arrow").expect("arrow button");
    click(&mut w, Pt::new(arrow.x + arrow.w / 2.0, arrow.y + arrow.h / 2.0));
    let v = w.e.canvas.view;
    let (a, b) = (v.to_win(Pt::new(200.0, 200.0)), v.to_win(Pt::new(500.0, 400.0)));
    drag(&mut w, a, b);
    let o = w.e.canvas.objects().to_vec();
    assert_eq!(o.len(), 1);
    let Obj::Arrow { a: oa, b: ob, .. } = &o[0] else { panic!("{o:?}") };
    assert!((oa.x - 200.0).abs() < 2.0 && (oa.y - 200.0).abs() < 2.0, "{oa:?}");
    assert!((ob.x - 500.0).abs() < 2.0 && (ob.y - 400.0).abs() < 2.0, "{ob:?}");
    assert!(w.e.canvas.unsaved());
    // Esc goes back to Select, never closes the window.
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    assert!(!w.e.closing && w.e.flow.dialog.is_none());
    // Space-drag pans (at 200 %).
    w.e.canvas.zoom_by(2.8, Pt::new(600.0, 400.0));
    let v0 = w.e.canvas.view;
    at(&mut w, Ev::Key { vk: crate::wind::key::SPACE, up: false, repeat: false, mods: Mods::default() });
    drag(&mut w, Pt::new(600.0, 400.0), Pt::new(560.0, 380.0));
    at(&mut w, Ev::Key { vk: crate::wind::key::SPACE, up: true, repeat: false, mods: Mods::default() });
    assert_eq!(w.e.canvas.objects().len(), 1, "a pan draws nothing");
    assert!((w.e.canvas.view.ox - (v0.ox - 40.0)).abs() < 1.0, "{:?} {:?}", w.e.canvas.view, v0);
    // A middle drag pans too.
    let v1 = w.e.canvas.view;
    at(&mut w, Ev::Middle { down: true, x: 600, y: 400 });
    at(&mut w, Ev::Move { x: 620, y: 410 });
    at(&mut w, Ev::Middle { down: false, x: 620, y: 410 });
    assert!((w.e.canvas.view.oy - (v1.oy + 10.0)).abs() < 1.0);
}

#[test]
fn the_list_selects_and_reorders() {
    let (_r, mut w) = window("list", page(1180, 760), objects(), DARK, 1.0);
    let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
    // Top of the list is front-most: the callout.
    assert_eq!(lay.rows.iter().map(|r| r.1).collect::<Vec<_>>(), [3, 2, 1, 0]);
    assert_eq!(draw::obj_name(&w.e.canvas.objects()[3]), "Callout \"Move this to\u{2026}\"");
    assert_eq!(draw::obj_name(&w.e.canvas.objects()[1]), "Number 1");
    // Right to left, the quoted text is isolated (its "…" stays at its end).
    let rtl = crate::i18n::with_lang("qps-rtl", || draw::obj_name(&w.e.canvas.objects()[3]));
    assert!(rtl.contains("\u{2068}\"Move this to\u{2026}\"\u{2069}"), "{rtl:?}");
    let r = lay.rows[3].0;
    click(&mut w, Pt::new(r.x + 50.0, r.y + 10.0));
    assert_eq!(w.e.canvas.selected(), [0]);
    // Drag the arrow (bottom row) to the top: it becomes front-most.
    let top = lay.rows[0].0;
    drag(&mut w, Pt::new(r.x + 50.0, r.y + 10.0), Pt::new(top.x + 50.0, top.y + 4.0));
    assert!(matches!(w.e.canvas.objects().last(), Some(Obj::Arrow { .. })));
    assert_eq!(w.e.canvas.selected(), [3]);
    // Del removes it.
    key(&mut w, crate::wind::key::DELETE, Mods::default());
    assert_eq!(w.e.canvas.objects().len(), 3);
    // Collapse to the rail.
    click(&mut w, Pt::new(lay.collapse.x + 5.0, lay.collapse.y + 5.0));
    assert!(w.e.collapsed);
}

#[test]
fn saving_writes_the_file_and_the_entry_never_the_original() {
    let (r, mut w) = window("save", page(400, 300), objects()[..1].to_vec(), DARK, 1.0);
    let orig = std::fs::read(w.e.entry.original()).unwrap();
    w.e.canvas.edit_mut_for_tests().push(Obj::Rect { r: FRect { x: 10.0, y: 10.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 });
    assert!(w.e.canvas.unsaved());
    // Ctrl+S asks; Save as new file.
    key(&mut w, 'S' as u32, Mods { ctrl: true, ..Mods::default() });
    assert!(matches!(w.e.flow.dialog, Some(Dialog::Choose { .. })));
    let (over, new) = w.e.choice_files();
    assert_eq!((over.as_str(), new.as_str()), ("2026-10-05_14-32.png", "2026-10-05_14-32-edited.png"));
    let rem = w.e.remembered();
    for d in w.e.flow.press(Btn::Pick(Choice::New), rem).into_iter().chain(w.e.flow.press(Btn::Save, rem)) {
        w.e.perform(d);
    }
    let out = r.0.join("2026-10-05_14-32-edited.png");
    let saved = PixBuf::from_png(&std::fs::read(&out).expect("written")).unwrap();
    assert_eq!(saved.dimensions(), (400, 300));
    assert!(!w.e.canvas.unsaved());
    let e = w.e.store.get(&w.e.entry.id).unwrap();
    assert!(e.meta.edited);
    assert_eq!(e.meta.saved.as_deref(), Some(out.as_path()));
    assert_eq!(w.e.store.objects(&e).unwrap().len(), 2);
    assert_eq!(std::fs::read(e.original()).unwrap(), orig, "original.png is never written");
    // Closing with nothing unsaved closes at once.
    at(&mut w, Ev::Close);
    assert!(w.e.closing);
}

const CTRL: Mods = Mods { ctrl: true, shift: false, alt: false };
const CTRL_SHIFT: Mods = Mods { ctrl: true, shift: true, alt: false };

/// Pixels that differ by more than a little: how many.
fn differing(a: &PixBuf, b: &PixBuf) -> usize {
    assert_eq!(a.dimensions(), b.dimensions());
    a.as_raw().as_chunks::<4>().0.iter().zip(b.as_raw().as_chunks::<4>().0).filter(|(p, q)| p.iter().zip(q.iter()).any(|(u, v)| u.abs_diff(*v) > 8)).count()
}

/// Rotate, Flip and their undo: the picture turns and the objects with
/// it; undo gives them back exactly; Save writes them in the original's
/// pixels with the stack, History shows what was saved, and the entry
/// opens again as it was left.
#[test]
fn image_edits_turn_undo_save_and_reopen() {
    use crate::imgedit::Orient;
    let (_r, mut w) = window("img-turn", page(1180, 760), objects(), DARK, 1.0);
    let before = w.e.canvas.objects().to_vec();
    key(&mut w, 'R' as u32, CTRL);
    assert_eq!((w.e.canvas.size(), w.e.canvas.edits().orient), ((760, 1180), Orient { rot: 1, flip: false }));
    assert!(w.e.canvas.unsaved());
    let Obj::Arrow { a, .. } = &w.e.canvas.objects()[0] else { panic!("the arrow") };
    assert_eq!(*a, Pt::new(760.0 - 653.0, 417.0), "turned with the picture");
    assert_eq!(w.e.canvas.doc().objects[0], before[0], "saved in the original's pixels");
    key(&mut w, 'Z' as u32, CTRL);
    assert_eq!(w.e.canvas.size(), (1180, 760));
    assert_eq!(w.e.canvas.objects(), &before[..], "undo: exactly as before");
    assert!(!w.e.canvas.unsaved());
    key(&mut w, 'Y' as u32, CTRL);
    assert_eq!(w.e.canvas.size(), (760, 1180));
    key(&mut w, 'H' as u32, CTRL_SHIFT);
    assert_eq!(w.e.canvas.edits().orient, Orient::ID.rotated(true).flipped_h());
    // A rect drawn on the turned picture.
    key(&mut w, 'R' as u32, Mods::default());
    let v = w.e.canvas.view;
    drag(&mut w, v.to_win(Pt::new(100.0, 100.0)), v.to_win(Pt::new(200.0, 150.0)));
    assert_eq!(w.e.canvas.objects().len(), 5);
    let o = w.e.canvas.edits().orient;
    let (Obj::Rect { r, .. }, Obj::Rect { r: q, .. }) = (&w.e.canvas.objects()[4], &w.e.canvas.doc().objects[4]) else { panic!("a rect") };
    assert_eq!(*q, o.inverse().rect(*r, (760, 1180)));
    let shown = w.e.canvas.export();
    // Save over the file.
    w.e.perform(Do::Write { choice: Choice::Overwrite, close: false, remember: false });
    assert!(!w.e.canvas.unsaved());
    let e = w.e.store.get(&w.e.entry.id).unwrap();
    let file = PixBuf::from_png(&std::fs::read(e.meta.saved.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(file, shown, "the file is the picture as shown");
    let orig = w.e.store.original(&e).unwrap();
    assert_eq!(orig.dimensions(), (1180, 760), "the original is never turned");
    let doc = w.e.store.doc(&e).unwrap();
    assert_eq!((doc.edits, doc.objects.len()), (w.e.canvas.edits(), 5));
    let pic = crate::history_ui::picture(&w.e.store, &e).unwrap();
    assert!(differing(&pic, &file) * 1000 < (760 * 1180), "History's picture is the saved one");
    // Opened again: turned as it was left, nothing unsaved.
    let mut c = Canvas::new(orig, doc.objects.clone(), w.e.cfg.clone(), DARK);
    c.set_doc(doc.crop, None);
    c.set_edits(doc.edits);
    assert_eq!(c.size(), (760, 1180));
    assert!(!c.unsaved());
    let nums = |o: &Obj| format!("{o:?}").split(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).filter_map(|t| t.parse::<f32>().ok()).collect::<Vec<_>>();
    for (p, q) in c.objects().iter().zip(w.e.canvas.objects()) {
        let (a, b) = (nums(p), nums(q));
        assert!(a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| (x - y).abs() < 1e-2), "{p:?} vs {q:?}");
    }
    assert!(differing(&c.export(), &file) * 1000 < (760 * 1180));
    // Reset image edits: the picture as captured (the objects stay).
    w.e.image_act(super::image::ImgAct::Reset);
    assert_eq!((w.e.canvas.size(), w.e.canvas.edits()), ((1180, 760), Default::default()));
    assert_eq!(w.e.canvas.objects().len(), 5);
}

/// A crop and a lasso turn with the picture: the export is the turned
/// export, the crop is saved in the original's pixels, undo restores the
/// crop's own frame.
#[test]
fn a_crop_and_a_lasso_turn_with_the_picture() {
    use crate::imgedit::Orient;
    let img = page(400, 300);
    let crop = FRect { x: 40.0, y: 30.0, w: 200.0, h: 120.0 };
    let mut c = Canvas::new(img.clone(), objects()[..1].to_vec(), Config::default(), DARK);
    c.set_doc(Some(crop), None);
    let flat = c.export();
    c.rotate(true);
    c.flip(false);
    let o = Orient::ID.rotated(true).flipped_v();
    assert_eq!(c.export(), o.image(&flat), "turned after the crop");
    assert_eq!(c.doc().crop, Some(crop), "saved in the original's pixels");
    assert_eq!(c.crop(), Some(o.rect(crop, (400, 300))));
    assert_eq!(c.source_size(), (120, 200));
    // A lasso (a triangle) leaves the same corners out, turned.
    let tri = vec![Pt::new(0.0, 0.0), Pt::new(400.0, 0.0), Pt::new(0.0, 300.0)];
    let mut l = Canvas::new(img, Vec::new(), Config::default(), DARK);
    l.set_doc(None, Some(tri));
    let flat = l.export();
    assert_eq!(flat.get_pixel(399, 299)[3], 0, "outside the lasso");
    l.rotate(false);
    let turned = l.export();
    assert_eq!(differing(&turned, &Orient::ID.rotated(false).image(&flat)), 0, "the lasso's edge within a step of its alpha");
    l.flip(true);
    assert_eq!(differing(&l.export(), &Orient::ID.rotated(false).flipped_h().image(&flat)), 0);
    // Undo twice: the picture as captured, its lasso where it was.
    for _ in 0..2 {
        l.key('Z' as u32, false, false, CTRL);
    }
    assert_eq!(l.export(), flat);
}

/// The Image menu from the status bar's chip; Resize… typed into (the
/// height follows), Enter applies, one undo step; Canvas… with the
/// presentation look; Esc cancels; Save at does not shrink a resized
/// picture again.
#[test]
fn the_image_menu_and_its_dialogs() {
    use super::image::ImgDialog;
    let (_r, mut w) = window("img-menu", page(1180, 760), objects(), LIGHT, 1.0);
    let th = LIGHT;
    let _ = th;
    let chip = {
        let k = 1.0;
        let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
        let mut px = [0u8; 4];
        let inp = crate::ui::Input::default();
        let mut focus = crate::ui::FocusState::default();
        let mut clip = crate::ui::SystemClipboard;
        let ui = crate::ui::Ui::new(crate::uifb::Fb::new(&mut px, 1), &LIGHT, &inp, &mut focus, &mut clip, k, FRect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
        let c = draw::chip(&ui, &w.e, &lay).1;
        let (m, rows) = { w.e.img_menu = true; let r = draw::img_menu_lay(&ui, &w.e, &lay); w.e.img_menu = false; r };
        (c, m, rows)
    };
    let mid = |r: FRect| Pt::new(r.x + r.w / 2.0, r.y + r.h / 2.0);
    click(&mut w, mid(chip.0));
    assert!(w.e.img_menu, "the chip opens the menu");
    assert!(chip.1.y1() <= chip.0.y, "above the chip");
    // A press elsewhere closes it.
    click(&mut w, Pt::new(600.0, 300.0));
    assert!(!w.e.img_menu);
    click(&mut w, mid(chip.0));
    click(&mut w, mid(chip.2[0].0));
    assert!(!w.e.img_menu && matches!(w.e.img_dialog, Some(ImgDialog::Resize(_))), "Resize…");
    // The width is selected: typing replaces it.
    for c in "590".encode_utf16() {
        at(&mut w, Ev::Char(c));
    }
    let Some(ImgDialog::Resize(f)) = &w.e.img_dialog else { panic!() };
    assert_eq!((f.w.text.as_str(), f.h.text.as_str(), f.pct.text.as_str()), ("590", "380", "50"));
    key(&mut w, crate::wind::key::RETURN, Mods::default());
    assert!(w.e.img_dialog.is_none());
    assert_eq!(w.e.canvas.edits().resize.map(|r| (r.w, r.h)), Some((590, 380)));
    assert_eq!(w.e.canvas.export().dimensions(), (590, 380));
    assert_eq!(w.e.canvas.size(), (1180, 760), "the canvas still edits the full picture");
    key(&mut w, 'Z' as u32, CTRL);
    assert_eq!(w.e.canvas.edits().resize, None, "one undo step");
    key(&mut w, 'Y' as u32, CTRL);
    // Canvas… by its key: the presentation look by default.
    key(&mut w, 'K' as u32, CTRL_SHIFT);
    assert!(matches!(w.e.img_dialog, Some(ImgDialog::Canvas(_))));
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    assert!(w.e.img_dialog.is_none() && w.e.canvas.edits().canvas.is_none(), "Esc cancels");
    key(&mut w, 'K' as u32, CTRL_SHIFT);
    key(&mut w, crate::wind::key::RETURN, Mods::default());
    assert_eq!(w.e.canvas.edits().canvas, Some(crate::imgedit::Pad::presentation()));
    assert_eq!(w.e.canvas.export().dimensions(), (590 + 128, 380 + 128));
    // Save at 50 %: a resized picture is not shrunk again.
    w.e.cfg.save_scale = "custom".into();
    w.e.cfg.save_scale_percent = 50;
    w.e.perform(Do::Write { choice: Choice::Overwrite, close: false, remember: false });
    let e = w.e.store.get(&w.e.entry.id).unwrap();
    let file = PixBuf::from_png(&std::fs::read(e.meta.saved.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(file.dimensions(), (718, 508));
    // Without the resize it is.
    w.e.canvas.set_resize(None);
    w.e.perform(Do::Write { choice: Choice::Overwrite, close: false, remember: false });
    let file = PixBuf::from_png(&std::fs::read(e.meta.saved.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(file.dimensions(), ((1180 + 128) / 2, (760 + 128) / 2));
    // The menu's Reset is there; while typing in a field the keys are the field's.
    key(&mut w, 'R' as u32, CTRL_SHIFT);
    for c in "abc".encode_utf16() {
        at(&mut w, Ev::Char(c));
    }
    let Some(ImgDialog::Resize(f)) = &w.e.img_dialog else { panic!() };
    assert!(f.size().is_none());
    key(&mut w, crate::wind::key::RETURN, Mods::default());
    assert!(w.e.img_dialog.is_some(), "Enter with a bad size does nothing");
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    assert!(w.e.img_dialog.is_none());
}

/// Preview PNGs: the Image menu, the Resize and Canvas dialogs, a turned
/// picture, and a presentation canvas export (dark and light).
#[test]
fn preview_image_edit_pngs() {
    use super::image::ImgAct;
    for (tn, th) in [("dark", DARK), ("light", LIGHT)] {
        let (_r, mut w) = window(&format!("pv-img-{tn}"), page(1180, 760), objects(), th, 1.0);
        w.e.img_menu = true;
        w.render();
        crate::ui::preview::save(&format!("edit-image-menu-{tn}.png"), w.pixels());
        w.image_act(ImgAct::Resize);
        for c in "800".encode_utf16() {
            at(&mut w, Ev::Char(c));
        }
        crate::ui::preview::save(&format!("edit-resize-{tn}.png"), w.pixels());
        key(&mut w, crate::wind::key::ESCAPE, Mods::default());
        w.image_act(ImgAct::Canvas);
        w.render();
        crate::ui::preview::save(&format!("edit-canvas-{tn}.png"), w.pixels());
        key(&mut w, crate::wind::key::RETURN, Mods::default());
        crate::ui::preview::save(&format!("edit-presentation-export-{tn}.png"), &w.e.canvas.export());
        key(&mut w, 'R' as u32, CTRL);
        crate::ui::preview::save(&format!("edit-rotated-{tn}.png"), w.pixels());
    }
}

#[test]
fn closing_with_unsaved_changes_asks() {
    let (_r, mut w) = window("close", page(400, 300), Vec::new(), LIGHT, 1.0);
    w.e.canvas.edit_mut_for_tests().push(Obj::Rect { r: FRect { x: 10.0, y: 10.0, w: 50.0, h: 40.0 }, color: red(), width: 3.0 });
    at(&mut w, Ev::Close);
    assert_eq!(w.e.flow.dialog, Some(Dialog::Unsaved));
    assert!(!w.e.closing);
    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
    assert!(w.e.flow.dialog.is_none() && !w.e.closing, "Cancel");
    at(&mut w, Ev::Close);
    // Discard (the button).
    let (_, bs) = {
        let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
        let th = DARK;
        let inp = crate::ui::Input::default();
        let mut focus = crate::ui::FocusState::default();
        let mut clip = crate::ui::preview::FakeClip::default();
        let mut px = [0u8; 4];
        let ui = crate::ui::Ui::new(crate::uifb::Fb::new(&mut px, 1), &th, &inp, &mut focus, &mut clip, 1.0, FRect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 });
        draw::dialog_lay(&ui, &w.e, &lay)
    };
    let d = bs.iter().find(|(_, b)| *b == Btn::Discard).unwrap().0;
    click(&mut w, Pt::new(d.x + 5.0, d.y + 5.0));
    assert!(w.e.closing);
}

/// The board's states, dark and light, at 100 % and 150 %.
#[test]
fn preview_edit_pngs() {
    for k in [1.0f32, 1.5] {
        for (tn, th) in [("dark", DARK), ("light", LIGHT)] {
            let name = |what: &str| if k == 1.0 { format!("edit-{what}-{tn}.png") } else { format!("edit-{what}-{tn}-{}.png", (k * 100.0) as u32) };
            // State 2: the callout selected, its mini-toolbar, Delete's tip.
            let (_r, mut w) = window(&format!("pv-{tn}-{k}"), page(1180, 760), objects(), th, k);
            w.e.canvas.select(3, false);
            let unsaved = Obj::Rect { r: FRect { x: 0.0, y: 0.0, w: 1.0, h: 1.0 }, color: C4::new(0, 0, 0, 0), width: 1.0 };
            let _ = unsaved;
            w.render();
            crate::ui::preview::save(&name("callout"), w.pixels());
            // State 1: nothing selected, the list collapsed.
            let (_r2, mut w) = window(&format!("pv1-{tn}-{k}"), page(1180, 760), objects(), th, k);
            w.e.collapsed = true;
            w.event(Ev::Resize((W as f32 * k) as u32, (H as f32 * k) as u32));
            w.render();
            crate::ui::preview::save(&name("collapsed"), w.pixels());
            // The arrow selected at 100 %.
            w.e.collapsed = false;
            w.e.canvas.zoom_actual();
            w.e.canvas.select(0, false);
            w.render();
            crate::ui::preview::save(&name("arrow-100"), w.pixels());
            // Several selected (Ctrl+A).
            w.e.canvas.zoom_fit();
            key(&mut w, 'A' as u32, Mods { ctrl: true, ..Mods::default() });
            crate::ui::preview::save(&name("multi"), w.pixels());
            // The save questions.
            w.e.flow.dialog = Some(Dialog::Unsaved);
            w.render();
            crate::ui::preview::save(&name("unsaved"), w.pixels());
            w.e.flow.dialog = Some(Dialog::Choose { choice: Choice::Overwrite, dont_ask: false, close: false });
            w.render();
            crate::ui::preview::save(&name("choose"), w.pixels());
            w.e.flow.dialog = None;
            // Typing in the callout.
            let v = w.e.canvas.view;
            key(&mut w, crate::wind::key::ESCAPE, Mods::default());
            key(&mut w, 'K' as u32, Mods::default());
            let p = v.to_win(Pt::new(800.0, 150.0));
            click(&mut w, p);
            for c in " so people see it".encode_utf16() {
                at(&mut w, Ev::Char(c));
            }
            crate::ui::preview::save(&name("typing"), w.pixels());
            // The crop frame, then the crop applied (the rest hidden).
            let (_r3, mut w) = window(&format!("pv3-{tn}-{k}"), page(1180, 760), objects(), th, k);
            key(&mut w, 'C' as u32, Mods::default());
            let v = w.e.canvas.view;
            drag(&mut w, v.to_win(Pt::new(0.0, 0.0)), v.to_win(Pt::new(220.0, 40.0)));
            crate::ui::preview::save(&name("crop-frame"), w.pixels());
            key(&mut w, crate::wind::key::RETURN, Mods::default());
            crate::ui::preview::save(&name("cropped"), w.pixels());
            // Text mode over the page's words (a fake recognizer).
            crate::ocr::FAKE_LINES.with(|f| {
                f.set(Some(|_| {
                    let l = |y: f32, ws: &[&str]| crate::ocr::Line {
                        words: ws.iter().enumerate().map(|(i, t)| crate::ocr::Word { text: (*t).into(), x: 312.0 + i as f32 * 120.0, y, w: 100.0, h: 16.0 }).collect(),
                    };
                    Ok(vec![l(84.0, &["Quarterly", "summary", "draft"]), l(274.0, &["Contact", "ops@example.com"])])
                }))
            });
            let (_r4, mut w) = window(&format!("pv4-{tn}-{k}"), page(1180, 760), objects(), th, k);
            key(&mut w, 'O' as u32, Mods::default());
            let t0 = std::time::Instant::now();
            while !w.e.toast.as_ref().is_some_and(|t| t.0.starts_with("Select text")) {
                assert!(t0.elapsed() < std::time::Duration::from_secs(10), "the words never came");
                std::thread::sleep(std::time::Duration::from_millis(2));
                at(&mut w, Ev::Timer);
            }
            let v = w.e.canvas.view;
            drag(&mut w, v.to_win(Pt::new(330.0, 90.0)), v.to_win(Pt::new(450.0, 280.0)));
            crate::ui::preview::save(&name("text-mode"), w.pixels());
            crate::ocr::FAKE_LINES.with(|f| f.set(None));
        }
    }
}

/// The title is the file name first, so the unsaved marker attaches to
/// it ("*2026-10-05_14-32.png — Rustshot" where the OS has no dot).
#[test]
fn the_title_starts_with_the_file_and_marks_unsaved_changes() {
    use crate::wind::Driver;
    let (_r, mut w) = window("title", page(320, 200), objects(), DARK, 1.0);
    assert_eq!(w.title().as_deref(), Some("2026-10-05_14-32.png \u{2014} Rustshot"));
    assert!(!w.edited());
    w.e.canvas.select(0, false);
    key(&mut w, crate::wind::key::DELETE, Mods::default());
    assert!(w.edited(), "an object deleted is unsaved");
    let mut t = crate::wind::Title::new(&w.title().unwrap());
    let star = if cfg!(target_os = "macos") { "" } else { "*" };
    assert_eq!(t.set_edited(w.edited()).as_deref(), Some(format!("{star}2026-10-05_14-32.png \u{2014} Rustshot").as_str()));
}

/// macOS (board 12): the 44 px strip runs under the transparent title
/// bar; the toolbar's buttons start at x 84, clear of the traffic
/// lights' 72 x 28 zone (right to left, where the toolbar starts at the
/// right, the zoom control ends before it), and a press in the strip's
/// top 28 px drags the window off the buttons. Writes
/// `edit-macos-*.png`.
#[test]
fn the_toolbar_clears_the_macos_traffic_lights() {
    use crate::wind::Driver;
    let zone = FRect { x: 0.0, y: 0.0, w: 72.0, h: 28.0 };
    let meets = |a: FRect, b: FRect| a.x < b.x1() && b.x < a.x1() && a.y < b.y1() && b.y < a.y1();
    for lang in ["en", "qps-rtl"] {
        crate::i18n::with_lang(lang, || {
            let rtl = crate::i18n::is_rtl();
            for (tn, th) in [("dark", DARK), ("light", LIGHT)] {
                let (_r, mut w) = window(&format!("mac-{lang}-{tn}"), page(1180, 760), objects(), th, 1.0);
                w.e.chrome = crate::wind::Overlap::MACOS;
                w.event(Ev::Resize(W, H));
                w.render();
                let buttons = w.e.canvas.bar_buttons();
                assert!(!buttons.is_empty());
                // The toolbar is in screen space; the zoom control in the
                // layout (mirrored right to left).
                for (icon, r) in &buttons {
                    assert!(!meets(*r, zone), "{lang}: {icon} {r:?} under the traffic lights");
                }
                let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
                let z = if rtl { FRect { x: W as f32 - lay.zoom.r.x1(), ..lay.zoom.r } } else { lay.zoom.r };
                assert!(!meets(z, zone), "{lang}: the zoom control {z:?}");
                if !rtl {
                    let first = buttons.iter().map(|b| b.1.x).fold(f32::MAX, f32::min);
                    assert_eq!(first, 84.0, "the buttons start 12 past the zone");
                    // A button is ours; the strip's empty middle drags.
                    let (_, b) = buttons[0];
                    assert!(!w.drags_window((b.x + 4.0) as i32, (b.y + 4.0) as i32), "a button");
                    let end = buttons.iter().map(|b| b.1.x1()).fold(0.0, f32::max);
                    let stop = if lay.zoom_in_status { W as f32 - 84.0 } else { z.x };
                    assert!(end < stop, "{end} {stop}");
                    assert!(w.drags_window(((end + stop) / 2.0) as i32, 2), "between the toolbar and the zoom");
                    if !lay.zoom_in_status {
                        assert!(!w.drags_window((z.x + 4.0) as i32, (z.y + 4.0) as i32), "the zoom control");
                    }
                    let mut img = w.pixels().clone();
                    crate::ui::preview::traffic_lights(&mut img, 1.0);
                    crate::ui::preview::save(&format!("edit-macos-{tn}.png"), &img);
                }
            }
        });
    }
}

/// The frame time on a 4K capture with objects: dragging an object at
/// Fit and at 100 % (`cargo test --release edit_frame_time -- --ignored
/// --nocapture` for the numbers; the debug build is far slower).
#[test]
#[ignore = "timing; run in release with --nocapture"]
fn edit_frame_time() {
    for (label, k) in [("100% UI", 1.0f32), ("150% UI", 1.5)] {
        let img = page(3840, 2160);
        let objs: Vec<Obj> = objects()
            .into_iter()
            .map(|mut o| {
                crate::objects::edit::map_box(&mut o, FRect { x: 0.0, y: 0.0, w: 1180.0, h: 760.0 }, FRect { x: 0.0, y: 0.0, w: 3840.0, h: 2473.0 });
                o
            })
            .collect();
        let (_r, mut w) = window(&format!("perf-{k}"), img, objs, DARK, k);
        for (zoom, fit) in [("Fit", true), ("1:1", false)] {
            if fit {
                w.e.canvas.zoom_fit();
            } else {
                w.e.canvas.zoom_actual();
            }
            w.render();
            // Drag the callout about (on screen at 100 % too).
            let c = w.e.canvas.objects()[3].clone();
            let Obj::Callout { r, .. } = c else { unreachable!() };
            let at_c = w.e.canvas.view.to_win(Pt::new(r.x + r.w / 2.0, r.y + r.h / 2.0));
            w.e.canvas.pan_by(W as f32 * k * 0.6 - at_c.x, H as f32 * k * 0.5 - at_c.y);
            w.render();
            let v = w.e.canvas.view;
            let start = v.to_win(Pt::new(r.x + 30.0, r.y + 30.0));
            w.e.canvas.select(3, false);
            at(&mut w, Ev::Move { x: start.x as i32, y: start.y as i32 });
            at(&mut w, Ev::Down { x: start.x as i32, y: start.y as i32 });
            let mut times = Vec::new();
            #[cfg(windows)]
            {
                crate::perf::force_on();
                crate::perf::take();
            }
            for i in 0..60 {
                let x = start.x + (i as f32 * 3.0) % 120.0;
                let y = start.y + (i as f32 * 2.0) % 80.0;
                let t0 = std::time::Instant::now();
                w.event(Ev::Move { x: x as i32, y: y as i32 });
                w.render();
                times.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            #[cfg(windows)]
            {
                let t = crate::perf::take();
                let parts: Vec<String> = crate::perf::NAMES.iter().zip(t).filter(|(_, (_, n))| *n > 0).map(|(k, (ms, n))| format!("{k} {:.2}/{n}", ms / 60.0)).collect();
                println!("  per frame: {}", parts.join(", "));
            }
            at(&mut w, Ev::Up { x: start.x as i32, y: start.y as i32 });
            // Drawing a new arrow (the draft).
            key(&mut w, 'A' as u32, Mods::default());
            let a = Pt::new(w.e.canvas.view.ox + 100.0, w.e.canvas.view.oy + 100.0);
            at(&mut w, Ev::Move { x: a.x as i32, y: a.y as i32 });
            at(&mut w, Ev::Down { x: a.x as i32, y: a.y as i32 });
            let mut draft = Vec::new();
            for i in 0..60 {
                let t0 = std::time::Instant::now();
                w.event(Ev::Move { x: (a.x + 5.0 * i as f32) as i32, y: (a.y + 3.0 * i as f32) as i32 });
                w.render();
                draft.push(t0.elapsed().as_secs_f64() * 1000.0);
            }
            at(&mut w, Ev::Up { x: a.x as i32 + 300, y: a.y as i32 + 180 });
            key(&mut w, crate::wind::key::ESCAPE, Mods::default());
            let stat = |v: &mut Vec<f64>| {
                v.sort_by(|a, b| a.total_cmp(b));
                (v.iter().sum::<f64>() / v.len() as f64, v[v.len() / 2], v[v.len() * 95 / 100])
            };
            let (m1, p50, p95) = stat(&mut times);
            let (m2, d50, d95) = stat(&mut draft);
            println!("4K {label} {zoom}: move object mean {m1:.2} ms p50 {p50:.2} p95 {p95:.2}; draw arrow mean {m2:.2} ms p50 {d50:.2} p95 {d95:.2}");
        }
    }
}

/// Smoke (needs a display): the real Edit window opens over an entry,
/// draws and closes after about a second.
/// `cargo test edit_window_smoke -- --ignored --test-threads=1`
#[cfg(not(target_os = "macos"))]
#[test]
#[ignore = "opens a window"]
fn edit_window_smoke() {
    if !crate::wind::has_display() {
        eprintln!("no display; skipped");
        return;
    }
    let _guard = crate::wind::test_window_lock();
    // RUSTSHOT_EDIT_SMOKE_4K=1: a 4K capture (with RUSTSHOT_PERFLOG, the
    // paint lines say what presenting a frame costs).
    let big = std::env::var_os("RUSTSHOT_EDIT_SMOKE_4K").is_some();
    let img = if big { page(3840, 2160) } else { page(1180, 760) };
    let (_r, mut w) = window("smoke", img, objects(), DARK, 1.0);
    w.scale = None;
    let mut d = crate::wind::AutoClose::new(&mut w, if big { 3000 } else { 1000 });
    let spec = crate::wind::WindowSpec { title: "Rustshot Edit".into(), w: W, h: H, resizable: true, min: MIN, controls: crate::wind::Controls::MinMaxClose };
    crate::wind::run_window(spec, &mut d).expect("edit window");
    assert!(d.frames > 0, "drew a frame");
}

/// Image › Effects…: each tab (dark and light), Apply is one undo step
/// and the export carries the effects after the canvas.
#[test]
fn effects_dialog_applies_and_previews() {
    use super::image::{DlgOut, ImgAct, ImgDialog};
    for (tn, th) in [("dark", DARK), ("light", LIGHT)] {
        let (_r, mut w) = window(&format!("pv-fx-{tn}"), page(1180, 760), objects(), th, 1.0);
        let before = w.e.canvas.export().dimensions();
        w.image_act(ImgAct::Effects);
        let Some(ImgDialog::Effects(f)) = w.e.img_dialog.as_mut() else { panic!("the Effects dialog") };
        f.on = [true, true, true, true];
        f.wm_text.set("Rustshot");
        f.sides = [false, true, true, false];
        for tab in 0..4 {
            if let Some(ImgDialog::Effects(f)) = w.e.img_dialog.as_mut() {
                f.tab = tab;
            }
            w.render();
            crate::ui::preview::save(&format!("edit-effects-{tab}-{tn}.png"), w.pixels());
        }
        w.e.image_answer(DlgOut::Apply);
        assert!(w.e.img_dialog.is_none());
        let e = w.e.canvas.edits().effects;
        assert!(e.watermark.is_some() && e.shadow.is_some() && e.torn.is_some() && e.reflection.is_some());
        let after = w.e.canvas.export().dimensions();
        assert!(after.0 > before.0 && after.1 > before.1, "{before:?} -> {after:?}");
        crate::ui::preview::save(&format!("edit-effects-export-{tn}.png"), &w.e.canvas.export());
        // No effects: back to the picture.
        w.image_act(ImgAct::Effects);
        w.e.image_answer(DlgOut::Remove);
        assert!(w.e.canvas.edits().effects.is_empty());
        assert_eq!(w.e.canvas.export().dimensions(), before);
    }
}

/// The window at its smallest fits in English and the long
/// pseudo-languages: the chrome, the save questions, the Image menu and
/// its Resize and Canvas dialogs (previews per language).
#[test]
fn fits_in_long_languages() {
    use super::image::ImgAct;
    let (mw, mh) = MIN;
    for lang in crate::ui::preview::langs() {
        crate::i18n::with_lang(lang, || {
            for k in [1.0f32, 1.5] {
                let (pw, ph) = ((mw as f32 * k).round() as u32, (mh as f32 * k).round() as u32);
                let (_r, mut w) = window(&format!("fit-{lang}-{k}"), page(1180, 760), objects(), DARK, k);
                w.event(Ev::Resize(pw, ph));
                let shot = |w: &mut Window, name: &str| {
                    crate::ui::preview::begin_check(pw);
                    w.render();
                    let problems = crate::ui::preview::take_problems();
                    assert!(problems.is_empty(), "edit {name} {lang} {k}x: {problems:#?}");
                    crate::ui::preview::assert_fits(w.dialog_focus(), mw, mh, k, &format!("edit {name} {lang} {k}x"));
                    if k == 1.0 {
                        crate::ui::preview::save(&format!("edit-{name}-{lang}.png"), w.pixels());
                    }
                };
                w.e.canvas.select(3, false);
                shot(&mut w, "callout");
                w.e.flow.dialog = Some(Dialog::Unsaved);
                shot(&mut w, "unsaved");
                w.e.flow.dialog = Some(Dialog::Choose { choice: Choice::Overwrite, dont_ask: false, close: false });
                shot(&mut w, "choose");
                w.e.flow.dialog = None;
                w.e.img_menu = true;
                shot(&mut w, "image-menu");
                w.e.img_menu = false;
                w.image_act(ImgAct::Resize);
                shot(&mut w, "resize");
                key(&mut w, crate::wind::key::ESCAPE, Mods::default());
                w.image_act(ImgAct::Canvas);
                shot(&mut w, "canvas");
                for tab in 0..4 {
                    key(&mut w, crate::wind::key::ESCAPE, Mods::default());
                    w.image_act(ImgAct::Effects);
                    if let Some(super::image::ImgDialog::Effects(f)) = w.e.img_dialog.as_mut() {
                        f.tab = tab;
                        f.on = [true; 4];
                    }
                    shot(&mut w, &format!("effects-{tab}"));
                }
            }
        });
    }
}

/// The docked toolbar fits the window at its smallest, in every language
/// and at every scale: each button inside the window and clear of the
/// zoom control (Save As and Save to Desktop in Save's menu then, its
/// rows inside too); a wide window keeps them as buttons. With the OS's
/// title bar above the content and with macOS's over it (the smallest
/// window wider by the traffic lights' zone: `min_size`).
#[test]
fn toolbar_fits_at_the_minimum_width() {
    for chrome in [crate::wind::Overlap::NONE, crate::wind::Overlap::MACOS] {
        let (mw, mh) = min_size(chrome);
        for lang in crate::ui::preview::langs() {
            crate::i18n::with_lang(lang, || {
                for k in [1.0f32, 1.25, 1.5, 2.0] {
                    let (pw, ph) = ((mw as f32 * k).round() as u32, (mh as f32 * k).round() as u32);
                    let (_r, mut w) = window(&format!("bar-fit-{lang}-{k}"), page(1180, 760), objects(), DARK, k);
                    w.e.chrome = chrome;
                    w.event(Ev::Resize(pw, ph));
                    w.render();
                    let at = format!("{lang} {k}x {chrome:?}");
                    let buttons = w.e.canvas.bar_buttons();
                    assert!(buttons.len() >= 20, "{at}: the toolbar is there ({})", buttons.len());
                    let lay = draw::layout(&w.e, mw as f32, mh as f32, draw::bar_w(&w.e, mw as f32));
                    let mut zoom = crate::ui::paint::px(lay.zoom.r, k);
                    if crate::i18n::is_rtl() {
                        zoom.x = pw as f32 - zoom.x1();
                    }
                    for (icon, r) in &buttons {
                        assert!(r.x >= -0.5 && r.x1() <= pw as f32 + 0.5, "{at}: {icon} at {r:?} past the window's edge ({pw})");
                        let apart = r.x1() <= zoom.x + 0.5 || r.x >= zoom.x1() - 0.5 || r.y1() <= zoom.y + 0.5 || r.y >= zoom.y1() - 0.5;
                        assert!(apart, "{at}: {icon} at {r:?} under the zoom control at {zoom:?}");
                    }
                    for a in ["save", "copy", "cloud"] {
                        assert!(buttons.iter().any(|(i, _)| *i == a), "{at}: {a}");
                    }
                    let menu = w.e.canvas.button("chevron");
                    let as_buttons = w.e.canvas.button("save-as").is_some() && w.e.canvas.button("save-desktop").is_some();
                    assert!(menu.is_some() || as_buttons, "{at}: Save As and Save to Desktop are somewhere");
                    // Save's menu opens inside the window.
                    if menu.is_some() {
                        w.e.canvas.open_save_menu_for_tests();
                        w.render();
                        let rows = w.e.canvas.bar_menu_rows();
                        assert!(rows.len() >= 3, "{at}: the save menu's rows ({})", rows.len());
                        for r in rows {
                            assert!(r.x >= -0.5 && r.x1() <= pw as f32 + 0.5 && r.y1() <= ph as f32 + 0.5, "{at}: a save menu row at {r:?}");
                        }
                    }
                }
            });
        }
    }
    // Wide: every save button on the bar, no menu.
    let (_r, mut w) = window("bar-wide", page(1180, 760), objects(), DARK, 1.0);
    w.event(Ev::Resize(1440, 900));
    w.render();
    assert!(w.e.canvas.button("save-as").is_some() && w.e.canvas.button("save-desktop").is_some());
    assert!(w.e.canvas.button("chevron").is_none());
}

/// The Microsoft Store screenshot (docs/store/screenshots): the Edit
/// window at 125 % with the Canvas dialog on Presentation (gradient,
/// padding, rounded corners and a shadow) and its preview.
#[test]
#[ignore = "writes preview PNGs; set RUSTSHOT_PREVIEW_DIR"]
fn store_screenshot_edit() {
    use super::image::ImgAct;
    for lang in crate::ui::preview::store_langs() {
        crate::i18n::with_lang(lang, || {
            let (_r, mut w) = window(&format!("store-edit-{lang}"), page(1180, 760), objects(), LIGHT, 1.25);
            w.image_act(ImgAct::Canvas);
            w.render();
            crate::ui::preview::save_lang(lang, "store-edit-presentation-light.png", w.pixels());
        });
    }
}

/// Pixels `x0..x1` × `y0..y1` of `img`.
fn crop(img: &PixBuf, (x0, y0, x1, y1): (u32, u32, u32, u32)) -> Vec<[u8; 4]> {
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| img.get_pixel(x, y))).collect()
}

/// `c` (`w` wide) mirrored left-right.
fn mirrored(c: &[[u8; 4]], w: usize) -> Vec<[u8; 4]> {
    c.chunks(w).flat_map(|r| r.iter().rev().copied()).collect()
}

/// Right to left, what `r` (physical px of the left-to-right frame
/// `ltr`: one line of text per band of rows, on a plain background)
/// shows reads as it does left to right in the mirrored frame `rtl`:
/// each band's ink is the same pixels at the mirrored place, not its
/// mirror image (glyphs drawn mirrored). Returns the bands that are not
/// symmetric (where a mirrored glyph would have shown).
fn assert_reads_ltr(ltr: &PixBuf, rtl: &PixBuf, r: (u32, u32, u32, u32), what: &str) -> usize {
    let w = ltr.width();
    let (x0, y0, x1, y1) = r;
    let (bga, bgb) = (ltr.get_pixel(x0, y0), rtl.get_pixel(w - 1 - x0, y0));
    let ink = |img: &PixBuf, bg: [u8; 4], xs: std::ops::Range<u32>, y: u32| xs.filter(|&x| img.get_pixel(x, y) != bg).collect::<Vec<_>>();
    let mut asym = 0;
    let mut y = y0;
    while y < y1 {
        if ink(ltr, bga, x0..x1, y).is_empty() {
            y += 1;
            continue;
        }
        let ya = y;
        while y < y1 && !ink(ltr, bga, x0..x1, y).is_empty() {
            y += 1;
        }
        let cols = |img: &PixBuf, bg, xs: std::ops::Range<u32>| {
            let c: Vec<u32> = (ya..y).flat_map(|yy| ink(img, bg, xs.clone(), yy)).collect();
            (*c.iter().min().unwrap_or(&0), *c.iter().max().unwrap_or(&0) + 1)
        };
        let (a0, a1) = cols(ltr, bga, x0..x1);
        let (b0, b1) = cols(rtl, bgb, w - x1..w - x0);
        let a = crop(ltr, (a0, ya, a1, y));
        let b = crop(rtl, (b0, ya, b1, y));
        let m = mirrored(&a, (a1 - a0) as usize);
        // Mirrored glyphs, at either place (the region flipped twice).
        let (s0, s1) = cols(rtl, rtl.get_pixel(x0, y0), x0..x1);
        let same = crop(rtl, (s0, ya, s1, y));
        assert!(a == m || (b != m && same != m), "{what}: rows {ya}..{y} drawn mirrored right to left");
        assert_eq!((b1 - b0, b == a), (a1 - a0, true), "{what}: rows {ya}..{y} differ right to left ({a0}..{a1} vs {b0}..{b1})");
        // (Within a pixel: a text box of a fractional width.)
        assert!(b1.abs_diff(w - a0) <= 1, "{what}: rows {ya}..{y} at the mirrored place ({b1} vs {})", w - a0);
        asym += (a != m) as usize;
    }
    asym
}

/// Right to left the window is mirrored (the list on the right, the
/// canvas on the left) but nothing in it reads backwards: the list's
/// heading, its rows and its note, the picture on the canvas, and the
/// Canvas and Effects dialogs' previews are the left-to-right pixels at
/// their mirrored places.
#[test]
fn right_to_left_mirrors_the_window_not_its_text() {
    use super::image::{ImgAct, LAST_PREVIEW};
    let frames = |rtl: bool| {
        let run = || {
            let (_r, mut w) = window(&format!("rtl-text-{rtl}"), page(1180, 760), objects(), DARK, 1.0);
            w.e.canvas.select(3, false);
            w.render();
            let main = w.pixels().clone();
            let mut previews = Vec::new();
            for a in [ImgAct::Canvas, ImgAct::Effects] {
                LAST_PREVIEW.with(|c| c.set(None));
                w.image_act(a);
                w.render();
                previews.push((w.pixels().clone(), LAST_PREVIEW.with(|c| c.get()).expect("a preview")));
                key(&mut w, crate::wind::key::ESCAPE, Mods::default());
            }
            let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
            (main, previews, lay)
        };
        if rtl { crate::i18n::with_rtl(run) } else { run() }
    };
    let (ltr, ltr_pv, lay) = frames(false);
    let (rtl, rtl_pv, _) = frames(true);
    crate::ui::preview::save("edit-rtl-forced.png", &rtl);
    let u = |v: f32| v.round() as u32;
    let rail = lay.rail;
    let mut asym = 0;
    let head = (u(rail.x + 4.0), u(rail.y + 2.0), u(lay.collapse.x - 2.0), u(rail.y + draw::RAIL_HEAD - 2.0));
    asym += assert_reads_ltr(&ltr, &rtl, head, "the list's heading");
    for (rr, i) in &lay.rows {
        asym += assert_reads_ltr(&ltr, &rtl, (u(rr.x + 36.0), u(rr.y + 2.0), u(rr.x1() - 8.0), u(rr.y1() - 2.0)), &format!("row {i}"));
    }
    let ny = rail.y1() - draw::note_h();
    asym += assert_reads_ltr(&ltr, &rtl, (u(rail.x + 4.0), u(ny + 2.0), u(rail.x1() - 4.0), u(rail.y1() - 2.0)), "the list's note");
    assert!(asym >= 6, "the heading, four rows and the note lines: {asym}");
    // The canvas: the same pixels, moved to the left.
    let (cx0, cy0, cx1, cy1) = (u(lay.canvas.x), u(lay.canvas.y), u(lay.canvas.x1()), u(lay.canvas.y1()));
    assert!(crop(&ltr, (cx0, cy0, cx1, cy1)) == crop(&rtl, (W - cx1, cy0, W - cx0, cy1)), "the canvas reads left to right");
    // The previews: the same layout, the picture not mirrored.
    for ((a, ra), (b, rb)) in ltr_pv.iter().zip(&rtl_pv) {
        assert_eq!(ra, rb);
        let (x0, y0, x1, y1) = (u(ra.x), u(ra.y), u(ra.x1()), u(ra.y1()));
        let pa = crop(a, (x0, y0, x1, y1));
        assert_ne!(pa, mirrored(&pa, (x1 - x0) as usize), "an asymmetric picture");
        assert!(pa == crop(b, (W - x1, y0, W - x0, y1)), "the preview at {ra:?} reads left to right");
    }
}

/// Right to left the pointer lands where things show: a row of the list
/// (on the right), a tool of the toolbar, a drag on the canvas (on the
/// left) draws where it went in the picture.
#[test]
fn right_to_left_pointer_lands_where_things_show() {
    use crate::wind::Driver;
    crate::i18n::with_rtl(|| {
        let (_r, mut w) = window("rtl-pointer", page(1180, 760), objects(), DARK, 1.0);
        let screen = |w: &mut Window, evs: &[Ev]| {
            for &e in evs {
                if w.on_event(e) {
                    w.render();
                }
            }
        };
        let click = |w: &mut Window, x: f32, y: f32| {
            let (x, y) = (x as i32, y as i32);
            screen(w, &[Ev::Move { x, y }, Ev::Down { x, y }, Ev::Up { x, y }]);
        };
        // The list's row for the arrow (object 0), at its mirrored place.
        let lay = draw::layout(&w.e, W as f32, H as f32, draw::bar_w(&w.e, W as f32));
        let (rr, _) = *lay.rows.iter().find(|(_, i)| *i == 0).unwrap();
        click(&mut w, W as f32 - 1.0 - (rr.x + rr.w / 2.0), rr.y + rr.h / 2.0);
        assert_eq!(w.e.canvas.selected(), [0], "the row selects its object");
        // The toolbar and the canvas are in screen space.
        let arrow = w.e.canvas.button("arrow").expect("arrow button");
        click(&mut w, arrow.x + arrow.w / 2.0, arrow.y + arrow.h / 2.0);
        let v = w.e.canvas.view;
        let (a, b) = (v.to_win(Pt::new(200.0, 200.0)), v.to_win(Pt::new(500.0, 400.0)));
        assert!(b.x < W as f32 - draw::RAIL_W, "the canvas is on the left: {b:?}");
        let mut evs = vec![Ev::Move { x: a.x as i32, y: a.y as i32 }, Ev::Down { x: a.x as i32, y: a.y as i32 }];
        evs.extend((1..=6).map(|i| {
            let t = i as f32 / 6.0;
            Ev::Move { x: (a.x + (b.x - a.x) * t) as i32, y: (a.y + (b.y - a.y) * t) as i32 }
        }));
        evs.push(Ev::Up { x: b.x as i32, y: b.y as i32 });
        screen(&mut w, &evs);
        let o = w.e.canvas.objects().to_vec();
        assert_eq!(o.len(), 5);
        let Obj::Arrow { a: oa, b: ob, .. } = &o[4] else { panic!("{o:?}") };
        assert!((oa.x - 200.0).abs() < 2.0 && (oa.y - 200.0).abs() < 2.0, "{oa:?}");
        assert!((ob.x - 500.0).abs() < 2.0 && (ob.y - 400.0).abs() < 2.0, "{ob:?}");
    });
}
