//! Small shared UI pieces.

use crate::input::Field;
use eframe::egui::{self, Color32, RichText, Ui};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Toasts: a short confirmation at the bottom of the window ("Copied",
/// "Saved notes.md"), or an error. Any thread can raise one.
static TOASTS: Mutex<Vec<(String, bool, Instant)>> = Mutex::new(Vec::new());
static CTX: OnceLock<egui::Context> = OnceLock::new();
/// Seconds a toast stays: a confirmation briefly; an error long enough to
/// read why, and longer while the pointer is on it.
const TOAST_FOR: f32 = 2.4;
const ERROR_FOR: f32 = 7.0;

fn toast_for(ok: bool) -> f32 {
    if ok { TOAST_FOR } else { ERROR_FOR }
}

/// Hash of the last text this app put on the clipboard, so exit clears
/// only our own copy, never something copied from another app since.
static LAST_COPY: Mutex<Option<u64>> = Mutex::new(None);

fn hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Put `text` on the clipboard. On Windows it's marked to stay out of
/// clipboard history (Win+V), cloud clipboard sync and clipboard managers,
/// as password managers do; when that can't be done (another program is
/// holding the clipboard), nothing is copied and a message says so, rather
/// than a copy that would land in history unmarked. On Linux it's marked
/// for clipboard managers to leave out of their history.
pub fn copy(ctx: &egui::Context, text: String) {
    if let Some(t) = put(text) {
        // The window's own clipboard: let it through unrouted.
        crate::clip::pass_through(&t);
        ctx.copy_text(t);
    }
}

/// `copy`'s work: put `text` on the clipboard, marked; or give it back when
/// only the window's own clipboard can take it (macOS, which keeps no
/// history; Linux with no X11).
pub(crate) fn put(text: String) -> Option<String> {
    if let Ok(mut l) = LAST_COPY.lock() {
        *l = Some(hash(&text));
    }
    #[cfg(windows)]
    {
        use arboard::SetExtWindows;
        // A remote-desktop or clipboard-manager process can hold the
        // clipboard for a moment: a few tries, ~100 ms in all.
        for _ in 0..5 {
            let done = arboard::Clipboard::new()
                .and_then(|mut c| c.set().exclude_from_monitoring().text(text.clone()));
            if done.is_ok() {
                return None;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        toast(
            "Not copied: another program is holding the clipboard. Try again",
            false,
        );
        None
    }
    // Linux: marked for clipboard managers to leave out of their history
    // (KDE's password-manager hint, which Klipper and others honour). The
    // clipboard is kept open for the app's life, as X11 serves a copy from
    // the program that made it. Where that can't be had (Wayland with no
    // X11), the window's own clipboard copies it, unmarked.
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        use arboard::SetExtLinux;
        let mut held = crate::clip::held();
        if held.is_none() {
            *held = arboard::Clipboard::new().ok();
        }
        if let Some(c) = held.as_mut()
            && c.set().exclude_from_history().text(text.clone()).is_ok()
        {
            return None;
        }
        Some(text)
    }
    // macOS keeps no clipboard history of its own.
    #[cfg(target_os = "macos")]
    Some(text)
}

/// On exit: clear the clipboard if it still holds what this app copied.
pub fn clear_own_clipboard() {
    let Some(ours) = LAST_COPY.lock().ok().and_then(|l| *l) else {
        return;
    };
    if let Ok(mut c) = arboard::Clipboard::new()
        && c.get_text().is_ok_and(|t| hash(&t) == ours)
    {
        let _ = c.clear();
    }
}

/// Let other threads wake the UI for a toast; call once at startup.
pub fn init(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

pub fn toast(text: impl Into<String>, ok: bool) {
    let text = text.into();
    if let Ok(mut t) = TOASTS.lock() {
        // The same message again (a paste repeated) shows once, afresh.
        t.retain(|x| x.0 != text || x.1 != ok);
        t.push((text, ok, Instant::now()));
        t.retain(|x| x.2.elapsed().as_secs_f32() < toast_for(x.1));
        let n = t.len();
        if n > 3 {
            t.drain(..n - 3);
        }
    }
    if let Some(c) = CTX.get() {
        c.request_repaint();
    }
}

/// Draw the toasts over everything, newest at the bottom; call once a frame.
/// A long one wraps to the window; one under the pointer holds still
/// until the pointer leaves it.
pub fn show_toasts(ctx: &egui::Context) {
    let Ok(mut list) = TOASTS.lock() else { return };
    list.retain(|x| x.2.elapsed().as_secs_f32() < toast_for(x.1));
    if list.is_empty() {
        return;
    }
    let pointer = ctx.pointer_hover_pos();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Tooltip,
        egui::Id::new("toasts"),
    ));
    let vis = ctx.global_style().visuals.clone();
    let screen = ctx.content_rect();
    let mut y = screen.bottom() - 40.0;
    let wrap = (screen.width() - 80.0).clamp(200.0, 720.0);
    for (text, good, at) in list.iter_mut().rev() {
        let life = toast_for(*good);
        let mut age = at.elapsed().as_secs_f32();
        let g = painter.layout(
            format!("{}  {text}", if *good { "✔" } else { "⚠" }),
            egui::FontId::proportional(crate::theme::BODY),
            vis.strong_text_color(),
            wrap,
        );
        let size = g.size() + egui::vec2(28.0, 14.0);
        // Under the pointer it holds, fully there, before its fade-out.
        let at_rest = egui::Rect::from_center_size(
            // Its foot where a one-line toast's is: a longer one grows up.
            egui::pos2(screen.center().x, y + 16.0 - size.y / 2.0),
            size,
        );
        if pointer.is_some_and(|p| at_rest.contains(p)) && age > TOAST_IN {
            let hold = age.min(life - TOAST_OUT - 1.0).max(TOAST_IN);
            *at = Instant::now() - Duration::from_secs_f32(hold);
            age = hold;
        }
        // In quickly, rising a few points; out over the last 0.4 s.
        let (a, rise) = toast_look(age, life, crate::theme::moves());
        let colour = if *good { ok() } else { bad() };
        let r = at_rest.translate(egui::vec2(0.0, rise));
        painter.add(
            egui::Shadow {
                offset: [0, 4],
                blur: 16,
                spread: 0,
                color: Color32::from_black_alpha((80.0 * a) as u8),
            }
            .as_shape(r, crate::theme::R_CONTAINER),
        );
        painter.rect(
            r,
            crate::theme::R_CONTAINER,
            vis.window_fill.gamma_multiply(a),
            egui::Stroke::new(1.0, colour.gamma_multiply(0.7 * a)),
            egui::StrokeKind::Inside,
        );
        painter.galley(
            r.min + egui::vec2(14.0, 7.0),
            g,
            vis.strong_text_color().gamma_multiply(a),
        );
        y = r.top() - 22.0;
    }
    // Frames only while one fades in or out; between the two a toast
    // holds still, and the window with it. One more as the next change
    // (a fade-out starting, the last one gone) comes due.
    let ages = list
        .iter()
        .map(|x| (x.2.elapsed().as_secs_f32(), toast_for(x.1)));
    let (fading, next) = toast_frames(ages, crate::theme::moves());
    if fading {
        ctx.request_repaint();
    } else if let Some(wait) = next {
        ctx.request_repaint_after(Duration::from_secs_f32(wait));
    }
}

/// Seconds a toast takes to come in, and to go.
const TOAST_IN: f32 = crate::theme::QUICK;
const TOAST_OUT: f32 = 0.4;

/// How see-through (0 to 1) and how far below its place a toast of `age`
/// seconds, staying `life`, is. Fully there at once, and gone at once,
/// while nothing moves.
fn toast_look(age: f32, life: f32, moves: bool) -> (f32, f32) {
    if !moves {
        return (1.0, 0.0);
    }
    let come = crate::theme::ease(age / TOAST_IN);
    let go = ((life - age) / TOAST_OUT).clamp(0.0, 1.0);
    (come * go, 6.0 * (1.0 - come))
}

/// Whether any toast (given their ages and how long each stays) is
/// mid-fade now, so the next frame is wanted at once; and otherwise how
/// long until one is.
fn toast_frames(ages: impl Iterator<Item = (f32, f32)>, moves: bool) -> (bool, Option<f32>) {
    let (mut fading, mut next) = (false, None::<f32>);
    for (age, life) in ages {
        let out_at = life - TOAST_OUT;
        if moves && (age < TOAST_IN || (age >= out_at && age < life)) {
            fading = true;
        }
        // Still: the only change left is its going.
        let due = if moves && age < out_at { out_at } else { life } - age;
        next = Some(next.map_or(due, |n| n.min(due)));
    }
    (fading, next.map(|n| n.max(0.0) + 0.01))
}

/// Status colours, tuned per theme so they stay readable.
pub fn ok() -> Color32 {
    crate::theme::status().0
}

pub fn warn() -> Color32 {
    crate::theme::status().1
}

pub fn bad() -> Color32 {
    crate::theme::status().2
}

pub enum Action {
    None,
    Start,
    Stop,
}

// One Esc, one job. It leaves a text box or closes a menu first, then
// closes a floating panel, and only then stops a run. egui drops a text
// box's focus and closes its menus before anything is drawn, and a run bar
// is drawn before the panel floating over the page, so who Esc was for is
// read from the frame before.
fn esc_id(what: &str) -> egui::Id {
    egui::Id::new(("esc owner", what))
}

/// Call once, at the end of every frame: whether a text box or menu has
/// Esc now.
pub fn note_esc_owners(ctx: &egui::Context) {
    let busy = ctx.text_edit_focused() || egui::Popup::is_any_open(ctx);
    ctx.data_mut(|d| d.insert_temp(esc_id("text or menu"), busy));
}

/// A panel that Esc closes is floating open this frame.
pub fn floating_open(ctx: &egui::Context) {
    let n = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(esc_id("floating"), n));
}

/// Esc was pressed now to leave a text box or close a menu (as of the
/// frame before).
pub fn esc_for_text_or_menu(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && ctx
            .data(|d| d.get_temp::<bool>(esc_id("text or menu")))
            .unwrap_or(false)
}

/// The windows `window` drew last frame, and the frame each was drawn in.
fn open_windows(ctx: &egui::Context) -> Vec<egui::Id> {
    let n = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<Vec<(egui::Id, u64)>>(esc_id("windows")))
        .unwrap_or_default()
        .into_iter()
        .filter(|(_, at)| at + 1 >= n)
        .map(|(id, _)| id)
        .collect()
}

/// Call once, at the start of every frame, before anything is drawn: an
/// Esc with one of `window`'s windows open (and no text box, menu or
/// dialog to take it first) is the top window's. It's taken out of the
/// frame, so nothing drawn under the window (a floating inspector, the
/// Map's selection, a run) acts on it as well.
pub fn windows_take_esc(ctx: &egui::Context) {
    let open = open_windows(ctx);
    let pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape) && i.modifiers.is_none());
    if open.is_empty()
        || !pressed
        || esc_for_text_or_menu(ctx)
        || egui::Popup::is_any_open(ctx)
        || ctx.memory(|m| m.top_modal_layer().is_some())
    {
        return;
    }
    let top = ctx.memory(|m| {
        m.layer_ids()
            .filter(|l| l.order == egui::Order::Middle && open.contains(&l.id))
            .last()
            .map(|l| l.id)
    });
    let Some(top) = top.or_else(|| open.last().copied()) else {
        return;
    };
    ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
    let n = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp(esc_id("window esc"), (top, n)));
}

/// A window over the app (the Claude Handoff, the Site report, the manual,
/// a certificate), all alike: a compact title bar, centred over the app
/// when it opens, and closed by its × or by Esc (`windows_take_esc`).
/// While it's open, Esc is the window's, not a run's behind it. `shape`
/// sets the rest (width, resizing); what `add` returns, while it's open.
pub fn window<R>(
    ctx: &egui::Context,
    id: &str,
    title: impl Into<egui::WidgetText>,
    open: &mut bool,
    shape: impl FnOnce(egui::Window<'_>) -> egui::Window<'_>,
    add: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    let id = egui::Id::new(("window", id));
    let n = ctx.cumulative_pass_nr();
    if !*open {
        return None;
    }
    if ctx.data(|d| d.get_temp::<(egui::Id, u64)>(esc_id("window esc"))) == Some((id, n)) {
        *open = false;
        return None;
    }
    ctx.data_mut(|d| {
        let list = d.get_temp_mut_or_default::<Vec<(egui::Id, u64)>>(esc_id("windows"));
        list.retain(|(w, at)| *w != id && at + 1 >= n);
        list.push((id, n));
    });
    floating_open(ctx);
    let mut shown = true;
    let mut out = None;
    compact_title(ctx, || {
        let w = egui::Window::new(title)
            .id(id)
            .open(&mut shown)
            .collapsible(false)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(ctx.content_rect().center());
        out = shape(w).show(ctx, add).and_then(|r| r.inner);
    });
    *open = shown;
    out
}

/// The top line of a popover (Settings, Help, Which port): its name,
/// strong, whatever `add` puts beside it, and a × at the right that closes
/// it (as a click outside or Esc does).
pub fn popover_header(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).strong());
        add(ui);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::inspector::icon_button(ui, "×", "Close (Esc)").clicked() {
                ui.close();
            }
        });
    });
}

/// Esc was pressed now and nothing before a run wants it.
pub fn esc_stops_run(ctx: &egui::Context) -> bool {
    let n = ctx.cumulative_pass_nr();
    let floating = ctx
        .data(|d| d.get_temp::<u64>(esc_id("floating")))
        .is_some_and(|f| f + 1 >= n);
    ctx.input(|i| i.key_pressed(egui::Key::Escape))
        && !esc_for_text_or_menu(ctx)
        && !floating
        && !egui::Popup::is_any_open(ctx)
}

/// Start/Stop button pair. `enter` lets a text field's Enter key start the run;
/// Esc stops it, unless it's leaving a text box, closing a menu or closing a
/// floating panel.
pub fn run_button(ui: &mut Ui, running: bool, enter: bool) -> Action {
    if running {
        spinner(ui);
        let esc = esc_stops_run(ui.ctx());
        if ui.button("■ Stop").on_hover_text("Stop (Esc)").clicked() || esc {
            return Action::Stop;
        }
    } else if ui
        .add(primary("▶ Start"))
        .on_hover_text("Start (Enter)")
        .clicked()
        || enter
    {
        return Action::Start;
    }
    Action::None
}

/// The one main action of a screen (Start, Full scan): filled with the
/// theme's accent, so it's the first button the eye finds. One a screen.
pub fn primary<'a>(text: &str) -> egui::Button<'a> {
    let accent = crate::theme::accent();
    egui::Button::new(
        RichText::new(text)
            .strong()
            .color(crate::chrome::on(accent)),
    )
    .fill(accent)
    .min_size(egui::vec2(0.0, TARGET_H))
}

/// A choice of views (ICMP or TCP, Edit or Preview, Layers and Legend):
/// the `selectable_label`s that `add` draws, side by side in one tray
/// with the picked one filled. The one look for such a choice anywhere
/// in the app; a list of settings to pick one of stays radio buttons.
pub fn segmented<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let v = ui.visuals();
    egui::Frame::new()
        .fill(v.extreme_bg_color)
        .corner_radius(crate::theme::R_CONTROL)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().button_padding.x = 10.0;
            // A segment at rest is its name alone; the picked one and the
            // one under the pointer are filled.
            ui.visuals_mut().widgets.inactive.bg_stroke = egui::Stroke::NONE;
            ui.horizontal(add).inner
        })
        .inner
}

/// A tick box with `theme::R_TICK` corners: egui rounds it as it does a
/// button, and at a button's radius a 14-point box reads as a radio button.
pub fn tick(ui: &mut Ui, enabled: bool, b: egui::Checkbox<'_>) -> egui::Response {
    let before = ui.visuals().widgets.clone();
    let w = &mut ui.visuals_mut().widgets;
    for s in [
        &mut w.noninteractive,
        &mut w.inactive,
        &mut w.hovered,
        &mut w.active,
        &mut w.open,
    ] {
        s.corner_radius = egui::CornerRadius::same(crate::theme::R_TICK);
    }
    let r = ui.add_enabled(enabled, b);
    ui.visuals_mut().widgets = before;
    r
}

/// The label of a button that opens a menu: its name and the one arrow
/// the app uses for that.
pub fn menu_label(label: &str) -> String {
    format!("{label} ▾")
}

/// Scan speed presets: (name, threads, probes per second, tooltip).
/// Threads only cap how many probes are in flight; against targets that answer
/// fast (RST, live hosts) the rate limit is what keeps a scan from bursting.
pub const SPEEDS: &[(&str, usize, u32, &str)] = &[
    ("Gentle", 4, 10, "10 probes/s. Least likely to trip IDS/EDR"),
    ("Normal", 16, 50, "50 probes/s"),
    ("Fast", 64, 500, "500 probes/s. Expect IDS/EDR alerts"),
    ("Unthrottled", 256, 0, "No limit. Will be flagged as a scan"),
];
pub const DEFAULT_SPEED: usize = 1;

/// A TextEdit's selection in `text` as a byte range (empty at a bare
/// cursor); None before it has one.
pub fn text_selection(
    ctx: &egui::Context,
    id: egui::Id,
    text: &str,
) -> Option<std::ops::Range<usize>> {
    let state = egui::TextEdit::load_state(ctx, id)?;
    let r = state.cursor.char_range()?;
    let byte = |c: usize| text.char_indices().nth(c).map_or(text.len(), |(i, _)| i);
    let (a, b) = (r.primary.index.0, r.secondary.index.0);
    Some(byte(a.min(b))..byte(a.max(b)))
}

/// Draws `add` with the popups it opens free to use the window's height:
/// egui lays a new popup out at most 400 points tall, so a long list in a
/// drop-down or menu would scroll with room to spare.
pub fn tall_popups<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let ctx = ui.ctx().clone();
    let was = ctx.global_style().spacing.default_area_size;
    let tall = ctx.content_rect().height();
    ctx.global_style_mut(|s| s.spacing.default_area_size.y = tall);
    let r = add(ui);
    ctx.global_style_mut(|s| s.spacing.default_area_size = was);
    r
}

/// Busy indicator. egui's own spinner asks for a redraw every frame, which
/// means 60 full window redraws a second (unbounded without vsync) for as
/// long as a tool runs, focused or not, whatever Animate says. This one
/// shares the nav dots' clock (backdrop::busy_time): the display's rate
/// while things may move, 10 frames a second while they may not, and
/// still while the window isn't focused.
pub fn spinner(ui: &mut Ui) {
    let size = ui.spacing().interact_size.y;
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let t = crate::backdrop::busy_time(ui.ctx());
    let start = t * 4.0;
    let r = rect.height() / 2.0 - 2.0;
    let pts: Vec<egui::Pos2> = (0..=16)
        .map(|i| {
            let a = start + i as f32 / 16.0 * std::f32::consts::PI * 1.4;
            rect.center() + r * egui::vec2(a.cos(), a.sin())
        })
        .collect();
    ui.painter().add(egui::Shape::line(
        pts,
        egui::Stroke::new(2.0, ui.visuals().strong_text_color()),
    ));
}

/// Speed preset picker plus the raw threads / rate values it sets.
/// The speed preset `threads` and `rate` make, or "Custom".
pub fn speed_name(threads: usize, rate: u32) -> &'static str {
    SPEEDS
        .iter()
        .find(|s| s.1 == threads && s.2 == rate)
        .map_or("Custom", |s| s.0)
}

/// A row that folds a body away under it: egui's arrow, then `header`
/// (told whether it's open), which returns the name it drew; a click on
/// that name folds and unfolds too. egui's own `show_header` stores its
/// copy of the state after the body, which undid a click on anything but
/// the arrow.
pub fn fold(
    ui: &mut Ui,
    id: egui::Id,
    indent: bool,
    header: impl FnOnce(&mut Ui, bool) -> egui::Response,
    body: impl FnOnce(&mut Ui),
) {
    let mut state =
        egui::collapsing_header::CollapsingState::load_with_default_open(ui.ctx(), id, false);
    let open = state.is_open();
    // The whole row is the target, 28 high: the word and arrow alone are
    // about 17. Laid under the row's own widgets (where the row was last
    // frame), so the arrow, the word and its tooltip still work on top.
    let row_at = id.with("fold row");
    let whole = ui
        .ctx()
        .data(|d| d.get_temp::<egui::Rect>(row_at))
        .map(|r| ui.interact(r, row_at, egui::Sense::click()));
    let row = ui.horizontal(|ui| {
        ui.set_min_height(crate::theme::TARGET_H);
        state.show_toggle_button(ui, egui::collapsing_header::paint_default_icon);
        header(ui, open)
    });
    ui.ctx()
        .data_mut(|d| d.insert_temp(row_at, row.response.rect));
    let whole_clicked =
        whole.is_some_and(|w| w.on_hover_cursor(egui::CursorIcon::PointingHand).clicked());
    if row
        .inner
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
        || whole_clicked
    {
        state.toggle(ui);
    }
    if indent {
        state.show_body_indented(&row.response, ui, body);
    } else {
        state.show_body_unindented(ui, body);
    }
}

/// A tool's less-used settings, folded under its run bar: "Options" with
/// what they're set to as small chips; a click on the word or its arrow
/// unfolds the settings in place. One row instead of several, and the
/// chips still say how the next run will go. Remembered per tab while the
/// app runs.
pub fn options(ui: &mut Ui, id: &str, summary: &[String], body: impl FnOnce(&mut Ui)) {
    let key = ui.make_persistent_id(("options", id));
    // Close under the run row and close to the rule below: two rows of
    // 28-point targets, inside the height the run bar is allowed.
    ui.add_space(RUN_GAP - ui.spacing().item_spacing.y);
    fold(
        ui,
        key,
        false,
        |ui, open| {
            let r = ui
                .add(
                    egui::Label::new(RichText::new("Options").color(crate::theme::accent()))
                        .sense(egui::Sense::click()),
                )
                .on_hover_text(if open {
                    "Fold the settings away"
                } else {
                    "Show every setting"
                });
            if !open {
                for c in summary {
                    tag(ui, c);
                }
            }
            r
        },
        body,
    );
    ui.add_space(-ui.spacing().item_spacing.y);
}

/// A small pill that says something and does nothing ("timeout 750
/// ms"): as tall as its text, whatever the row's click targets need.
pub fn tag(ui: &mut Ui, text: &str) -> egui::Response {
    let font = egui::TextStyle::Small.resolve(ui.style());
    let v = ui.visuals();
    let (fill, stroke, ink) = (
        v.widgets.inactive.weak_bg_fill,
        v.widgets.noninteractive.bg_stroke,
        v.text_color(),
    );
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, ink);
    let size = galley.size() + egui::vec2(14.0, 4.0);
    let (rect, r) = ui.allocate_exact_size(size, egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        p.rect(
            rect,
            crate::theme::R_PILL,
            fill,
            stroke,
            egui::StrokeKind::Inside,
        );
        p.galley(rect.center() - galley.size() / 2.0, galley, ink);
    }
    r
}

/// Between a tool's run row and its Options row.
const RUN_GAP: f32 = 2.0;

pub fn speed(ui: &mut Ui, id: &str, threads: &mut usize, rate: &mut u32) {
    let current = SPEEDS
        .iter()
        .find(|s| s.1 == *threads && s.2 == *rate)
        .map_or("Custom", |s| s.0);
    ui.label("Speed");
    egui::ComboBox::from_id_salt(id)
        .selected_text(current)
        .show_ui(ui, |ui| {
            for (name, t, r, tip) in SPEEDS {
                let sel = ui
                    .selectable_label(current == *name, *name)
                    .on_hover_text(*tip);
                if sel.clicked() {
                    (*threads, *rate) = (*t, *r);
                }
            }
        });
    ui.add(egui::DragValue::new(rate).range(0..=100_000).suffix(" /s"))
        .on_hover_text("Probes per second (0 = no limit)");
    ui.add(egui::DragValue::new(threads).range(1..=1024).suffix(" thr"))
        .on_hover_text("Max probes in flight at once");
}

/// Progress bar with live rate and time left.
pub fn progress(ui: &mut Ui, done: usize, total: usize, since: std::time::Instant) {
    let secs = since.elapsed().as_secs_f64();
    let rate = if secs > 0.5 { done as f64 / secs } else { 0.0 };
    let mut text = format!("{done} / {total}");
    if rate > 0.0 {
        let left = (total - done.min(total)) as f64 / rate;
        text += &format!("  ·  {rate:.0}/s  ·  ~{} left", fmt_secs(left));
    }
    ui.add(egui::ProgressBar::new(done as f32 / total.max(1) as f32).text(text));
}

/// "45 s", "1 min 5 s", "1 h 2 min": as Results gives a run's length.
fn fmt_secs(s: f64) -> String {
    let s = s.ceil() as u64;
    match s {
        0..60 => format!("{s} s"),
        60..3600 => format!("{} min {} s", s / 60, s % 60),
        _ => format!("{} h {} min", s / 3600, s / 60 % 60),
    }
}

/// Width of the label that starts a toolbar row, so every row's first
/// input lines up under the one above it.
pub const LEAD_W: f32 = 76.0;
/// Width of a tab's main input (Host, Range, Domain, Name or IP).
pub const MAIN_W: f32 = 240.0;
/// Widest an empty state's text runs before it wraps.
const EMPTY_W: f32 = 560.0;
/// How far down the window an empty screen's title sits.
const EMPTY_AT: f32 = 0.28;

/// A label; at the start of a row it takes `LEAD_W`, so the rows of a
/// toolbar line up.
pub fn lead(ui: &mut Ui, text: &str) {
    let at_start = (ui.cursor().min.x - ui.max_rect().min.x).abs() < 0.5;
    if !at_start {
        ui.label(text);
        return;
    }
    let h = ui.spacing().interact_size.y;
    ui.allocate_ui_with_layout(
        egui::vec2(LEAD_W, h),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_min_width(LEAD_W - ui.spacing().item_spacing.x);
            ui.label(text);
        },
    );
}

/// A muted line under a toolbar row, lined up with its inputs.
pub fn toolbar_note(ui: &mut Ui, text: &str) {
    ui.horizontal(|ui| {
        ui.add_space(LEAD_W);
        ui.add(egui::Label::new(RichText::new(text).weak()).wrap());
    });
}

/// The row under a tab's toolbar: what the run found on the left, its
/// output actions on the right (add them in reverse: Save…, then Copy).
/// Drawn on every tab, empty or not, so content starts at the same height.
/// The buttons are laid out first and keep their room: on a narrow window
/// the findings give way, cut with … (whole on hover), never under them.
pub fn status_row(ui: &mut Ui, left: impl FnOnce(&mut Ui), right: impl FnOnce(&mut Ui)) {
    let h = ui.spacing().interact_size.y;
    let gap = ui.spacing().item_spacing.x;
    let full = ui.available_rect_before_wrap();
    let row = egui::Rect::from_min_size(full.min, egui::vec2(full.width(), h));
    let mut r = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(row)
            .layout(egui::Layout::right_to_left(egui::Align::Center)),
    );
    right(&mut r);
    let buttons = r.min_rect();
    let end = if buttons.width() > 0.5 {
        buttons.left() - 2.0 * gap
    } else {
        row.right()
    };
    let room = egui::Rect::from_min_max(row.min, egui::pos2(end.max(row.left()), row.bottom()));
    let mut l = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(room)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    l.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
    l.set_clip_rect(room.expand2(egui::vec2(0.0, 4.0)).intersect(ui.clip_rect()));
    left(&mut l);
    let tall = h.max(l.min_rect().height()).max(buttons.height());
    ui.allocate_rect(
        egui::Rect::from_min_size(row.min, egui::vec2(row.width(), tall)),
        egui::Sense::hover(),
    );
}

/// Muted line for a view that ran but has nothing to show ("No runs match
/// the filter").
pub fn empty_hint(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.vertical_centered(|ui| ui.weak(text));
}

/// What a tab shows before its first run: a title, a line on what to do,
/// and buttons for the likely first step. Returns the index of the button
/// clicked. Each action is (label, hover text, enabled).
pub fn empty_state(
    ui: &mut Ui,
    title: &str,
    hint: &str,
    actions: &[(&str, &str, bool)],
) -> Option<usize> {
    let avail = ui.available_rect_before_wrap();
    let w = avail.width().min(EMPTY_W);
    // The same height on every tab, however tall the bars above it: a
    // little over a quarter of the way down the window, or just under
    // what's above when that reaches further.
    let window = ui.ctx().content_rect();
    let top = (window.top() + window.height() * EMPTY_AT).max(avail.top() + 12.0);
    let rect = egui::Rect::from_min_max(
        egui::pos2(avail.center().x - w / 2.0, top),
        egui::pos2(avail.center().x + w / 2.0, avail.bottom()),
    );
    let mut hit = None;
    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::top_down(egui::Align::Center)),
        |ui| {
            ui.label(RichText::new(title).heading().strong());
            ui.add_space(4.0);
            ui.add(egui::Label::new(RichText::new(hint).weak()).wrap());
            if actions.is_empty() {
                return;
            }
            ui.add_space(10.0);
            let pad = ui.spacing().button_padding.x * 2.0;
            let gap = ui.spacing().item_spacing.x;
            let total: f32 = actions
                .iter()
                .map(|(label, ..)| {
                    egui::WidgetText::from(*label)
                        .into_galley(
                            ui,
                            Some(egui::TextWrapMode::Extend),
                            f32::INFINITY,
                            egui::TextStyle::Button,
                        )
                        .size()
                        .x
                        + pad
                })
                .sum::<f32>()
                + gap * (actions.len() - 1) as f32;
            ui.horizontal(|ui| {
                ui.add_space(((ui.available_width() - total) / 2.0).max(0.0));
                for (i, (label, tip, enabled)) in actions.iter().enumerate() {
                    if ui
                        .add_enabled(*enabled, egui::Button::new(*label))
                        .on_hover_text(*tip)
                        .clicked()
                    {
                        hit = Some(i);
                    }
                }
            });
        },
    );
    hit
}

/// Single-line text field; returns true if Enter was pressed in it.
pub fn field(
    ui: &mut Ui,
    label: &str,
    kind: Field,
    value: &mut String,
    width: f32,
    hint: &str,
) -> bool {
    lead(ui, label);
    let r = line(ui, kind, value, width, hint);
    r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))
}

/// A single-line text box for `kind`: its length limit, hidden characters
/// dropped as they're typed or pasted, and a right-click menu.
pub fn line(
    ui: &mut Ui,
    kind: Field,
    value: &mut String,
    width: f32,
    hint: &str,
) -> egui::Response {
    let r = add_text_edit(
        ui,
        egui::TextEdit::singleline(value)
            .char_limit(kind.room())
            .desired_width(width)
            .hint_text(hint),
    );
    tidy(ui.ctx(), &r, kind, value);
    r
}

/// What colours the text in an `area` as it's typed.
pub type Layouter<'a> =
    &'a mut dyn FnMut(&Ui, &dyn egui::TextBuffer, f32) -> std::sync::Arc<egui::Galley>;

/// A multi-line text box for `kind`, `rows` lines tall, as `line` is for
/// one line: its length limit, hidden characters dropped as they're typed
/// or pasted, and a right-click menu (the clipboard's items, then `more`'s;
/// `more` returns true when it picked one).
#[allow(clippy::too_many_arguments)]
pub fn area(
    ui: &mut Ui,
    id: egui::Id,
    kind: Field,
    value: &mut String,
    rows: usize,
    hint: &str,
    layouter: Option<Layouter>,
    more: impl FnOnce(&mut Ui) -> bool,
) -> egui::Response {
    let keep = selection_before_right_click(ui.ctx(), id);
    let mut edit = egui::TextEdit::multiline(value)
        .id(id)
        .char_limit(kind.room())
        .desired_width(f32::INFINITY)
        .desired_rows(rows)
        .hint_text(hint);
    if let Some(l) = layouter {
        edit = edit.layouter(l);
    }
    let r = ui.add(edit);
    tidy(ui.ctx(), &r, kind, value);
    restore_selection(ui.ctx(), id, &r, keep);
    r.context_menu(|ui| {
        if text_edit_menu(ui, id, crate::clip::EDITABLE, value.is_empty()) || more(ui) {
            ui.close();
        }
    });
    r
}

/// After text box `r` (holding a `kind`, told it takes `kind.room()`)
/// changed: drop the characters it doesn't keep, cut it to `kind.max()`
/// just before the cursor, as the box would have, leave the cursor where it
/// was, and say so when a paste lost hidden characters or was cut.
pub fn tidy(ctx: &egui::Context, r: &egui::Response, kind: Field, value: &mut String) {
    if !r.changed() {
        return;
    }
    let pasted = ctx.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
    let state = egui::TextEdit::load_state(ctx, r.id);
    let range = state.as_ref().and_then(|s| s.cursor.char_range());
    let at = range.map_or(usize::MAX, |c| kind.kept_before(value, c.primary.index.0));
    let (clean, cut) = kind.fit(value, at);
    if clean == *value {
        return;
    }
    let dropped = kind.dropped(value);
    // The box itself stopped the paste at its room: more was lost.
    let full = value.chars().count() >= kind.room();
    if let (Some(mut state), Some(mut range)) = (state, range) {
        for c in [&mut range.primary, &mut range.secondary] {
            let k = kind.kept_before(value, c.index.0);
            c.index = egui::text::CharIndex(if k >= cut.end {
                k - cut.len()
            } else {
                k.min(cut.start)
            });
        }
        state.cursor.set_char_range(Some(range));
        state.store(ctx, r.id);
    }
    *value = clean;
    if pasted && dropped > 0 {
        toast(
            format!(
                "Took out {dropped} invisible or control character{}",
                if dropped == 1 { "" } else { "s" }
            ),
            true,
        );
    }
    if pasted && (!cut.is_empty() || full) {
        toast(
            format!("Pasted text cut to {} characters", kind.max()),
            false,
        );
    }
}

pub fn num<T: egui::emath::Numeric>(
    ui: &mut Ui,
    label: &str,
    v: &mut T,
    range: std::ops::RangeInclusive<T>,
    suffix: &str,
) {
    lead(ui, label);
    ui.add(egui::DragValue::new(v).range(range).suffix(suffix));
}

/// A count and its noun, singular for one: "1 device", "82 devices".
/// The one way the app writes a count, never "device(s)".
pub fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// `s` cut to `max` characters, the last an ellipsis: a value shown
/// beside a menu item.
pub fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
}

pub fn copy_button(ui: &mut Ui, text: impl FnOnce() -> String) {
    if ui
        .button("Copy")
        .on_hover_text("Copy results to clipboard")
        .clicked()
    {
        copy(ui.ctx(), text());
        toast("Copied to the clipboard", true);
    }
}

/// Save button: opens a native save dialog off the UI thread and writes `text`.
pub fn save_button(ui: &mut Ui, stem: &str, text: impl FnOnce() -> String) {
    if ui
        .button("Save…")
        .on_hover_text("Save results to a text file")
        .clicked()
    {
        save_text(format!("is-alive-{stem}.txt"), text());
    }
}

pub fn save_text(file_name: String, text: String) {
    save_file(file_name, "Text", vec!["txt", "log"], text);
}

/// The shortest a click target is (CLAUDE.md: a trackpad on a tailgate).
pub use crate::theme::TARGET_H;

/// A menu behind a button that says what's in it ("All runs ▾"), at
/// least `TARGET_H` tall: not a bare ⋯, which is small and hides the
/// actions behind it.
pub fn named_menu<R>(
    ui: &mut Ui,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let button = egui::Button::new(menu_label(label)).min_size(egui::vec2(0.0, TARGET_H));
    let (response, inner) =
        egui::containers::menu::MenuButton::from_button(button).ui(ui, add_contents);
    egui::InnerResponse::new(inner.map(|i| i.inner), response)
}

/// A [`named_menu`] that stays open on a click inside, for one holding a
/// [`confirm_button`]: a menu closes on any click, so the first click would
/// arm the button and shut the menu, and the second would need the menu
/// opened again inside three seconds. Its items call `ui.close()` themselves.
pub fn named_menu_stay<R>(
    ui: &mut Ui,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> egui::InnerResponse<Option<R>> {
    let button = egui::Button::new(menu_label(label)).min_size(egui::vec2(0.0, TARGET_H));
    let stay = egui::containers::menu::MenuConfig::new()
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
    let (response, inner) = egui::containers::menu::MenuButton::from_button(button)
        .config(stay)
        .ui(ui, add_contents);
    egui::InnerResponse::new(inner.map(|i| i.inner), response)
}

/// Export menu: each format opens a save dialog with `entries` rendered in it.
pub fn export_menu<'a>(
    ui: &mut Ui,
    stem: &str,
    entries: impl FnOnce() -> Vec<&'a crate::log::Entry>,
) {
    let mut picked = None;
    ui.menu_button(menu_label("Export"), |ui| {
        for f in crate::log::Format::ALL {
            if ui
                .button(format!("{}…", f.name()))
                .on_hover_text(f.hint())
                .clicked()
            {
                picked = Some(f);
                ui.close();
            }
        }
    })
    .response
    .on_hover_text("Save as CSV, JSON, Markdown or HTML");
    if let Some(f) = picked {
        let text = f.export(&entries());
        save_file(
            format!("is-alive-{stem}.{}", f.ext()),
            f.name(),
            vec![f.ext()],
            text,
        );
    }
}

/// The saved file's path, ending in one of `exts`: a name typed as
/// "notes.bat" or "report.xlsm" saves as "notes.bat.txt", so nothing this
/// app writes can be run by a double-click or open with macros.
pub fn safe_path(path: std::path::PathBuf, exts: &[&str]) -> std::path::PathBuf {
    let ok = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| exts.iter().any(|x| x.eq_ignore_ascii_case(e)));
    match exts.first() {
        Some(x) if !ok => {
            let mut s = path.into_os_string();
            s.push(format!(".{x}"));
            s.into()
        }
        _ => path,
    }
}

/// Where Save… dialogs start (Settings › Files): the folder, and whether
/// to go into a folder named after the open site inside it.
static SAVE_DIR: std::sync::Mutex<(Option<std::path::PathBuf>, bool)> =
    std::sync::Mutex::new((None, false));

/// Settings › Files changed (or the app started): where saves start.
/// With none (Reset), the next Save… asks again.
pub fn set_save_dir(dir: Option<std::path::PathBuf>, by_site: bool) {
    if dir.is_none() {
        ASKED.store(false, std::sync::atomic::Ordering::Relaxed);
    }
    *SAVE_DIR.lock().unwrap_or_else(|e| e.into_inner()) = (dir, by_site);
}

/// Asked this session where saves go (no folder chosen yet): once.
static ASKED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The folder picked when asked, for the app to keep in its settings.
static PICKED: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// With no folder chosen in Settings › Files, the first Save… of a
/// session asks for one before its Save dialog; picked, it's where saves
/// start from then on. Cancelled, this save goes ahead and the next
/// session asks again. Runs on the save's own thread, as its dialog does.
fn ask_where_to_save() {
    if SAVE_DIR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .0
        .is_some()
        || ASKED.swap(true, std::sync::atomic::Ordering::Relaxed)
    {
        return;
    }
    let Some(dir) = rfd::FileDialog::new()
        .set_title("Choose the folder is-alive saves to (Settings › Files changes it)")
        .pick_folder()
    else {
        return;
    };
    SAVE_DIR.lock().unwrap_or_else(|e| e.into_inner()).0 = Some(dir.clone());
    toast(
        format!("Saving to {} (Settings › Files)", dir.display()),
        true,
    );
    *PICKED.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

/// The folder picked when a Save… asked, once, for the settings.
pub fn take_picked_save_dir() -> Option<std::path::PathBuf> {
    PICKED.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// The folder Save… dialogs start in: the one picked in Settings, or the
/// open site's folder inside it (made the first time); None when none was
/// picked, or it's gone (an unplugged drive): then the system decides.
pub fn save_start() -> Option<std::path::PathBuf> {
    let (dir, by_site) = SAVE_DIR.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let dir = dir.filter(|d| d.is_dir())?;
    if by_site && crate::site::current().is_some() {
        let own = dir.join(folder_name(&crate::site::name()));
        if own.is_dir() {
            return Some(own);
        }
        if std::fs::create_dir_all(&own).is_ok() {
            // Made for the dialog to start in: taken away again if nothing
            // is saved in it (`tidy_save_folder`), so a cancelled save
            // leaves no folder named after the client behind.
            *MADE.lock().unwrap_or_else(|e| e.into_inner()) = Some(own.clone());
            return Some(own);
        }
    }
    Some(dir)
}

/// The site folder `save_start` made, while its dialog is open.
static MADE: Mutex<Option<std::path::PathBuf>> = Mutex::new(None);

/// After a save dialog: the site folder made for it goes again if it's
/// still empty (the save was cancelled, or went somewhere else).
pub fn tidy_save_folder() {
    if let Some(d) = MADE.lock().unwrap_or_else(|e| e.into_inner()).take() {
        // Fails, as it should, on a folder with anything in it.
        let _ = std::fs::remove_dir(d);
    }
}

/// A site's name as a folder name on any system: the characters Windows
/// refuses become `-`, and no trailing dots or spaces.
pub fn folder_name(name: &str) -> String {
    let s: String = name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '-',
            c if c.is_control() => '-',
            c => c,
        })
        .collect();
    let s = s.trim().trim_end_matches(['.', ' ']).to_string();
    if s.is_empty() { "Site".into() } else { s }
}

/// A Save dialog, starting where Settings › Files says (asking for that
/// folder first when none is chosen).
pub fn save_dialog() -> rfd::FileDialog {
    ask_where_to_save();
    match save_start() {
        Some(dir) => rfd::FileDialog::new().set_directory(dir),
        None => rfd::FileDialog::new(),
    }
}

pub fn save_file(file_name: String, filter: &'static str, exts: Vec<&'static str>, text: String) {
    save_made(file_name, filter, exts, move || Ok(text.into_bytes()));
}

/// Like `save_file`, with the bytes made once a file is picked, off the
/// UI thread (a big picture takes a moment).
pub fn save_made(
    file_name: String,
    filter: &'static str,
    exts: Vec<&'static str>,
    make: impl FnOnce() -> Result<Vec<u8>, String> + Send + 'static,
) {
    std::thread::spawn(move || {
        // Scripted runs (IS_ALIVE_SAVE_DIR=<dir>) save there, no dialog.
        let picked = match std::env::var_os("IS_ALIVE_SAVE_DIR") {
            Some(dir) => Some(std::path::PathBuf::from(dir).join(&file_name)),
            None => save_dialog()
                .set_file_name(&file_name)
                .add_filter(filter, &exts)
                .save_file(),
        };
        let Some(path) = picked else {
            tidy_save_folder();
            return;
        };
        let path = safe_path(path, &exts);
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        if let Err(e) = make().and_then(|b| std::fs::write(&path, b).map_err(|e| e.to_string())) {
            toast(format!("Couldn't save {name}: {e}"), false);
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("Save failed")
                .set_description(format!("{}: {e}", path.display()))
                .show();
        } else {
            toast(format!("Saved {name}"), true);
        }
        // Saved elsewhere, or the save failed: the empty folder goes.
        tidy_save_folder();
    });
}

pub fn error(ui: &mut Ui, err: &Option<String>) {
    if let Some(e) = err {
        error_text(ui, e);
    }
}

/// "⚠ …" in the error colour, as a sentence.
pub fn error_text(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(format!("⚠ {}", sentence(text))).color(bad()));
}

/// "⚠ …" in the warning colour: worth knowing, not a failure.
pub fn warning(ui: &mut Ui, text: &str) -> egui::Response {
    ui.label(RichText::new(format!("⚠ {}", sentence(text))).color(warn()))
}

/// `text` starting with a capital, as a sentence on screen does: an error
/// passed up from below ("couldn't resolve …", "timed out") reads like
/// the app's own. A first word that isn't plain lower-case letters (an
/// apostrophe allowed, as in "couldn't"), such as a host name or "mDNS",
/// or that names what speaks ("dsregcmd: …"), is left as it is.
pub fn sentence(text: &str) -> std::borrow::Cow<'_, str> {
    let first = text.split_whitespace().next();
    match first {
        Some(w)
            if w.trim_end_matches(',')
                .chars()
                .all(|c| c.is_ascii_lowercase() || c == '\'' || c == '’') =>
        {
            let mut s = String::with_capacity(text.len());
            s.push(text.as_bytes()[0].to_ascii_uppercase() as char);
            s.push_str(&text[1..]);
            std::borrow::Cow::Owned(s)
        }
        _ => std::borrow::Cow::Borrowed(text),
    }
}

/// A button for something that can't be undone: the first click arms it
/// ("Clear: sure?") for three seconds, the second does it.
pub fn confirm_button(ui: &mut Ui, id: &str, enabled: bool, label: &str, tip: &str) -> bool {
    let id = ui.id().with(("confirm", id));
    let now = ui.input(|i| i.time);
    let armed = ui
        .data(|d| d.get_temp::<f64>(id))
        .is_some_and(|t| now - t < 3.0);
    let button = if armed {
        egui::Button::new(RichText::new(format!("{label}: sure?")).color(bad()))
    } else {
        egui::Button::new(label)
    };
    let clicked = ui
        .add_enabled(enabled, button)
        .on_hover_text(format!("{tip} (click twice)"))
        .clicked();
    if clicked && armed {
        ui.data_mut(|d| d.remove::<f64>(id));
        return true;
    }
    if clicked {
        ui.data_mut(|d| d.insert_temp(id, now));
        ui.ctx().request_repaint_after(Duration::from_secs(3));
    }
    false
}

pub fn fmt_ms(ms: f64) -> String {
    if ms < 1.0 {
        format!("{ms:.2} ms")
    } else if ms < 100.0 {
        format!("{ms:.1} ms")
    } else {
        format!("{ms:.0} ms")
    }
}

/// Latency sparkline. `None` samples are drawn as red loss ticks.
pub fn latency_chart(ui: &mut Ui, samples: &[Option<f64>], height: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), egui::Sense::hover());
    let p = ui.painter_at(rect);
    let vis = ui.visuals();
    p.rect_filled(rect, crate::theme::R_CONTROL, vis.extreme_bg_color);
    if samples.is_empty() {
        return;
    }
    // Floor of 0.1 ms so LAN pings aren't a flat line; the scale eases
    // to a new peak instead of jumping.
    let peak = samples.iter().flatten().fold(0.1f64, |a, &b| a.max(b)) * 1.15;
    let max = crate::theme::glide(
        ui.ctx(),
        ui.id().with("chart_scale"),
        peak as f32,
        crate::theme::SLOW,
    ) as f64;
    let n = samples.len().max(2) - 1;
    let x = |i: usize| rect.left() + 4.0 + (rect.width() - 8.0) * i as f32 / n as f32;
    let y = |v: f64| rect.bottom() - 4.0 - (rect.height() - 8.0) * (v / max) as f32;

    let mut line = Vec::new();
    for (i, s) in samples.iter().enumerate() {
        match s {
            Some(v) => line.push(egui::pos2(x(i), y(*v))),
            None => {
                p.line_segment(
                    [
                        egui::pos2(x(i), rect.top() + 2.0),
                        egui::pos2(x(i), rect.bottom() - 2.0),
                    ],
                    egui::Stroke::new(1.5, bad().gamma_multiply(0.6)),
                );
                flush(&p, &mut line);
            }
        }
    }
    flush(&p, &mut line);
    p.text(
        rect.left_top() + egui::vec2(6.0, 4.0),
        egui::Align2::LEFT_TOP,
        fmt_ms(max / 1.15),
        egui::FontId::monospace(crate::theme::SMALL),
        vis.weak_text_color(),
    );

    fn flush(p: &egui::Painter, line: &mut Vec<egui::Pos2>) {
        match line.len() {
            0 => {}
            1 => {
                p.circle_filled(line[0], 2.0, ok());
            }
            _ => {
                p.add(egui::Shape::line(
                    std::mem::take(line),
                    egui::Stroke::new(1.5, ok()),
                ));
            }
        }
        line.clear();
    }
}

/// Draw a floating window with a short title bar: egui sizes the bar (and
/// its close button) from the Heading style, which is sized for page
/// titles, so it is smaller while `show` runs.
pub fn compact_title(ctx: &egui::Context, show: impl FnOnce()) {
    let heading = egui::TextStyle::Heading;
    let before = ctx.global_style().text_styles.get(&heading).cloned();
    ctx.global_style_mut(|s| {
        s.text_styles.insert(
            heading.clone(),
            egui::FontId::proportional(crate::theme::BODY),
        );
    });
    show();
    if let Some(f) = before {
        ctx.global_style_mut(|s| {
            s.text_styles.insert(heading, f);
        });
    }
}

/// The selection in text box `id` as a right-click lands: egui's text box
/// moves the cursor on a press of any button, which would leave the menu's
/// Cut, Copy and Redact nothing to work on. Pair with `restore_selection`.
pub fn selection_before_right_click(
    ctx: &egui::Context,
    id: egui::Id,
) -> Option<egui::text::CCursorRange> {
    if !ctx.input(|i| i.pointer.button_pressed(egui::PointerButton::Secondary)) {
        return None;
    }
    egui::TextEdit::load_state(ctx, id)?.cursor.char_range()
}

/// Put back what `selection_before_right_click` saved, if the right-click
/// was on this box (`resp`).
pub fn restore_selection(
    ctx: &egui::Context,
    id: egui::Id,
    resp: &egui::Response,
    saved: Option<egui::text::CCursorRange>,
) {
    let Some(range) = saved else { return };
    if !resp.hovered() {
        return;
    }
    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    state.cursor.set_char_range(Some(range));
    state.store(ctx, id);
}

/// Add a text box with a right-click menu (Cut, Copy, Paste, Select all)
/// that keeps the selection it was opened on. For a box without its own
/// `.id(…)`; one with an id goes through `add_text_edit_with_id`.
pub fn add_text_edit(ui: &mut Ui, edit: egui::TextEdit<'_>) -> egui::Response {
    // A box with no id of its own takes the next automatic one.
    let id = ui.next_auto_id();
    add_text_edit_with_id(ui, id, edit)
}

/// `add_text_edit` for a box given `.id(id)`.
pub fn add_text_edit_with_id(
    ui: &mut Ui,
    id: egui::Id,
    edit: egui::TextEdit<'_>,
) -> egui::Response {
    add_text_box(ui, id, edit, crate::clip::EDITABLE)
}

/// A box that hides what's typed (`.password(true)`): its menu has Paste
/// and Select all, never Cut or Copy, as Ctrl+C and Ctrl+X do nothing in it.
pub fn add_masked_text_edit(ui: &mut Ui, edit: egui::TextEdit<'_>) -> egui::Response {
    let id = ui.next_auto_id();
    add_text_box(ui, id, edit.password(true), crate::clip::MASKED)
}

fn add_text_box(
    ui: &mut Ui,
    id: egui::Id,
    edit: egui::TextEdit<'_>,
    b: crate::clip::TextBox,
) -> egui::Response {
    let keep = selection_before_right_click(ui.ctx(), id);
    let out = edit.show(ui);
    let r = out.response.response;
    let empty = out.galley.text().is_empty();
    restore_selection(ui.ctx(), r.id, &r, keep);
    r.context_menu(|ui| {
        if text_edit_menu(ui, r.id, b, empty) {
            ui.close();
        }
    });
    r
}

/// A right-click menu for text box `id`: Cut, Copy, Paste and Select all,
/// as the keyboard shortcuts do them, each offered and enabled as
/// `clip::items` says for a box like `b` (holding nothing when `empty`).
/// Returns true when an item was picked.
pub fn text_edit_menu(ui: &mut Ui, id: egui::Id, b: crate::clip::TextBox, empty: bool) -> bool {
    use crate::clip::shortcut;
    let ctx = ui.ctx().clone();
    let selected = egui::TextEdit::load_state(&ctx, id)
        .and_then(|s| s.cursor.char_range())
        .is_some_and(|r| r.primary != r.secondary);
    let clipboard = if b.editable {
        crate::clip::clipboard_has_text(&ctx, id)
    } else {
        None
    };
    let items = crate::clip::items(b, selected, clipboard, empty);
    let mut picked = false;
    // The command reaches the box on the next frame, so it gets the focus
    // back (and keeps its selection) first.
    let send = |cmd: egui::ViewportCommand| {
        ctx.memory_mut(|m| m.request_focus(id));
        ctx.send_viewport_cmd(cmd);
    };
    let item = |ui: &mut Ui, on: Option<bool>, name: &str, key: &str| {
        on.is_some_and(|on| {
            ui.add_enabled(on, egui::Button::new(name).shortcut_text(shortcut(key)))
                .clicked()
        })
    };
    if item(ui, items.cut, "Cut", "X") {
        send(egui::ViewportCommand::RequestCut);
        picked = true;
    }
    if item(ui, items.copy, "Copy", "C") {
        send(egui::ViewportCommand::RequestCopy);
        picked = true;
    }
    if item(ui, items.paste, "Paste", "V") {
        send(egui::ViewportCommand::RequestPaste);
        picked = true;
    }
    if item(ui, items.select_all, "Select all", "A") {
        let mut state = egui::TextEdit::load_state(&ctx, id).unwrap_or_default();
        // The far end is clamped to the text's length when it's drawn.
        let all = egui::text::CCursorRange::two(
            egui::text::CCursor::new(egui::text::CharIndex(0)),
            egui::text::CCursor::new(egui::text::CharIndex(usize::MAX / 2)),
        );
        state.cursor.set_char_range(Some(all));
        state.store(&ctx, id);
        ctx.memory_mut(|m| m.request_focus(id));
        picked = true;
    }
    picked
}

/// Take every link egui was asked to open this frame (`ctx.open_url`,
/// `hyperlink`) and open it with `open_url`. Call once, after the UI.
pub fn open_requested_links(ctx: &egui::Context) {
    let mut urls = Vec::new();
    ctx.output_mut(|o| {
        o.commands.retain(|c| match c {
            egui::OutputCommand::OpenUrl(u) => {
                urls.push(u.url.clone());
                false
            }
            _ => true,
        })
    });
    for url in urls {
        open_url(url);
    }
}

/// Open an http(s) link in the default browser, off the UI thread, with
/// the system's own launcher by absolute path (never a PATH lookup). A
/// toast says so if it can't.
pub fn open_url(url: String) {
    if !is_web_link(&url) {
        toast("Only web links open from here", false);
        return;
    }
    std::thread::spawn(move || {
        if let Err(e) = launch(&url) {
            toast(format!("Couldn't open the browser ({e}): {url}"), false);
        }
    });
}

/// http or https, and nothing that could read as an option to the launcher.
fn is_web_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    (lower.starts_with("https://") || lower.starts_with("http://"))
        && !url.chars().any(|c| c.is_control() || c.is_whitespace())
}

#[cfg(windows)]
fn launch(url: &str) -> Result<(), String> {
    let root = std::env::var_os("SystemRoot").ok_or("SystemRoot not set")?;
    // explorer.exe hands a URL to the default browser; its exit code
    // means nothing, so only failing to start it counts.
    std::process::Command::new(std::path::PathBuf::from(root).join("explorer.exe"))
        .arg(url)
        .spawn()
        .map(drop)
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "macos")]
fn launch(url: &str) -> Result<(), String> {
    let s = std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|e| e.to_string())?;
    s.success()
        .then_some(())
        .ok_or_else(|| format!("open exited with {s}"))
}

#[cfg(all(unix, not(target_os = "macos")))]
fn launch(url: &str) -> Result<(), String> {
    let tool = crate::net::system_tool("xdg-open").ok_or("xdg-open not found")?;
    let mut cmd = std::process::Command::new(tool);
    cmd.arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    host_libraries(&mut cmd);
    let s = cmd.status().map_err(|e| e.to_string())?;
    s.success()
        .then_some(())
        .ok_or_else(|| format!("xdg-open exited with {s}"))
}

/// Run from an AppImage, LD_LIBRARY_PATH leads with the AppImage's own
/// libraries; a browser or terminal started with them can fail to load.
/// Hand on the user's own value only.
#[cfg(not(windows))]
pub fn host_libraries(cmd: &mut std::process::Command) {
    let appdir = std::env::var("APPDIR").ok();
    if let Ok(v) = std::env::var("LD_LIBRARY_PATH") {
        match host_library_path(&v, appdir.as_deref()) {
            Some(keep) => cmd.env("LD_LIBRARY_PATH", keep),
            None => cmd.env_remove("LD_LIBRARY_PATH"),
        };
    }
}

/// `LD_LIBRARY_PATH` without the AppImage's entries (those under `appdir`,
/// or any `.mount_*` AppImage mount when `appdir` isn't known); None when
/// nothing is left.
#[cfg_attr(windows, allow(dead_code))]
fn host_library_path(value: &str, appdir: Option<&str>) -> Option<String> {
    let keep: Vec<&str> = value
        .split(':')
        .filter(|p| !p.is_empty())
        .filter(|p| match appdir {
            Some(d) if !d.is_empty() => !p.starts_with(d),
            _ => !p.contains("/.mount_"),
        })
        .collect();
    (!keep.is_empty()).then(|| keep.join(":"))
}

/// A click target at least 28 points tall around `label` (a line of
/// text is about 18): its row's height, centred on it, as wide as it.
pub fn tall_hit(
    ui: &Ui,
    label: &egui::Response,
    id: impl std::hash::Hash + std::fmt::Debug,
) -> egui::Response {
    let extra = ((crate::theme::TARGET_H - label.rect.height()) / 2.0).max(0.0);
    let hit = label.rect.expand2(egui::vec2(0.0, extra));
    ui.interact(hit, ui.id().with(id), egui::Sense::click())
        .on_hover_cursor(egui::CursorIcon::PointingHand)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Time left reads as Results gives a run's length.
    #[test]
    fn time_left_reads_like_a_runs_length() {
        assert_eq!(fmt_secs(44.2), "45 s");
        assert_eq!(fmt_secs(65.0), "1 min 5 s");
        assert_eq!(fmt_secs(3720.0), "1 h 2 min");
        assert_eq!(
            Some(fmt_secs(123.0)),
            crate::results_ui::took("2026-11-10 14:00:00", "2026-11-10 14:02:03")
        );
    }

    /// An error passed up from below reads as a sentence; a name that
    /// starts it is left alone.
    #[test]
    fn errors_start_with_a_capital() {
        assert_eq!(sentence("couldn't resolve x: y"), "Couldn't resolve x: y");
        assert_eq!(sentence("can’t reach it"), "Can’t reach it");
        assert_eq!(sentence("timed out"), "Timed out");
        assert_eq!(sentence("Already one"), "Already one");
        assert_eq!(
            sentence("example.com doesn't answer"),
            "example.com doesn't answer"
        );
        assert_eq!(sentence("mDNS is off"), "mDNS is off");
        assert_eq!(sentence("dsregcmd: failed"), "dsregcmd: failed");
        assert_eq!(sentence("no, not that"), "No, not that");
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn a_count_names_one_or_many() {
        assert_eq!(plural(0, "device", "devices"), "0 devices");
        assert_eq!(plural(1, "device", "devices"), "1 device");
        assert_eq!(plural(82, "run", "runs"), "82 runs");
    }

    /// One Esc, one job: leaving a text box (as of the frame before, since
    /// egui drops the focus first) or closing a floating panel doesn't
    /// stop a run; an Esc with neither does.
    #[test]
    fn esc_leaves_a_text_box_or_closes_a_panel_before_it_stops_a_run() {
        let ctx = egui::Context::default();
        let esc = || egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let mut text = String::new();
        let mut stops = Vec::new();
        let frame = |mut out: egui::FullOutput| out.textures_delta.clear();
        // Frame 1: typing in a box.
        frame(ctx.run_ui(Default::default(), |ui| {
            let r = ui.text_edit_singleline(&mut text);
            r.request_focus();
            note_esc_owners(ui.ctx());
        }));
        frame(ctx.run_ui(Default::default(), |ui| {
            ui.text_edit_singleline(&mut text);
            note_esc_owners(ui.ctx());
        }));
        // Frame 3: Esc leaves the box.
        frame(ctx.run_ui(esc(), |ui| {
            stops.push(esc_stops_run(ui.ctx()));
            ui.text_edit_singleline(&mut text);
            note_esc_owners(ui.ctx());
        }));
        // A panel floating open, then Esc: it's the panel's.
        frame(ctx.run_ui(Default::default(), |ui| {
            floating_open(ui.ctx());
            note_esc_owners(ui.ctx());
        }));
        frame(ctx.run_ui(esc(), |ui| {
            stops.push(esc_stops_run(ui.ctx()));
            note_esc_owners(ui.ctx());
        }));
        // Nothing else open: Esc stops the run.
        frame(ctx.run_ui(Default::default(), |ui| note_esc_owners(ui.ctx())));
        frame(ctx.run_ui(esc(), |ui| {
            stops.push(esc_stops_run(ui.ctx()));
            note_esc_owners(ui.ctx());
        }));
        assert_eq!(stops, [false, false, true]);
    }

    /// Esc with a window open closes the window and does nothing else: a
    /// run behind it goes on, and nothing drawn under it sees the key.
    /// With the window shut, the next Esc stops the run.
    #[test]
    fn esc_closes_a_window_and_nothing_behind_it() {
        let ctx = egui::Context::default();
        let esc = || egui::RawInput {
            events: vec![egui::Event::Key {
                key: egui::Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        };
        let mut open = true;
        let mut seen = Vec::new();
        for input in [Default::default(), Default::default(), esc(), esc()] {
            let mut out = ctx.run_ui(input, |ui| {
                windows_take_esc(ui.ctx());
                let behind = ui.input(|i| i.key_pressed(egui::Key::Escape));
                seen.push((esc_stops_run(ui.ctx()), behind));
                window(
                    ui.ctx(),
                    "test",
                    "Test",
                    &mut open,
                    |w| w,
                    |ui| {
                        ui.label("Over the app");
                    },
                );
                note_esc_owners(ui.ctx());
            });
            out.textures_delta.clear();
            if seen.len() == 2 {
                assert!(open, "open until Esc");
            }
        }
        assert!(!open);
        assert_eq!(seen[2], (false, false), "the window's Esc reached the page");
        assert_eq!(seen[3], (true, true), "with it shut, Esc stops the run");
    }

    /// A named menu's button is a comfortable click target and says what
    /// it holds.
    #[test]
    fn a_named_menu_is_tall_enough_to_hit() {
        let ctx = egui::Context::default();
        let mut button = egui::Rect::NOTHING;
        let mut out = ctx.run_ui(Default::default(), |ui| {
            button = named_menu(ui, "All runs", |ui| ui.label("Copy all"))
                .response
                .rect;
        });
        out.textures_delta.clear();
        assert!(button.height() >= TARGET_H, "{button:?}");
        let mut label = false;
        for c in &out.shapes {
            if let egui::Shape::Text(t) = &c.shape {
                label |= t.galley.text() == "All runs ▾";
            }
        }
        assert!(label, "it says what's in it");
    }

    /// Clicking the word Options unfolds the settings, as the arrow does,
    /// and clicking it again folds them.
    #[test]
    fn the_word_options_folds_and_unfolds() {
        let ctx = egui::Context::default();
        let mut shown = false;
        let mut word = egui::Rect::NOTHING;
        let frame = |events: Vec<egui::Event>, shown: &mut bool, word: &mut egui::Rect| {
            let input = egui::RawInput {
                events,
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(800.0, 400.0),
                )),
                time: Some(ctx.input(|i| i.time) + 0.5),
                ..Default::default()
            };
            *shown = false;
            let mut out = ctx.run_ui(input, |ui| {
                options(ui, "test", &["every 1000 ms".into()], |ui| {
                    ui.label("Interval");
                    *shown = true;
                });
            });
            out.textures_delta.clear();
            fn find(s: &egui::Shape, word: &mut egui::Rect) {
                match s {
                    egui::Shape::Text(t) if t.galley.text() == "Options" => {
                        *word = t.visual_bounding_rect()
                    }
                    egui::Shape::Vec(v) => v.iter().for_each(|s| find(s, word)),
                    _ => {}
                }
            }
            for c in &out.shapes {
                find(&c.shape, word);
            }
        };
        let click = |at| {
            let press = |pressed| egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            [
                vec![egui::Event::PointerMoved(at)],
                vec![press(true)],
                vec![press(false)],
            ]
        };
        frame(vec![], &mut shown, &mut word);
        assert!(!shown, "folded to start with");
        assert!(word.is_positive(), "the word is drawn");
        for e in click(word.center()) {
            frame(e, &mut shown, &mut word);
        }
        for _ in 0..3 {
            frame(vec![], &mut shown, &mut word);
        }
        assert!(shown, "a click on the word unfolds the settings");
        for e in click(word.center()) {
            frame(e, &mut shown, &mut word);
        }
        for _ in 0..3 {
            frame(vec![], &mut shown, &mut word);
        }
        assert!(!shown, "and a second click folds them");
    }

    /// A site's name as a folder: readable, and legal on Windows too.
    #[test]
    fn a_sites_folder_name_is_safe_everywhere() {
        assert_eq!(folder_name("Harbor Dental"), "Harbor Dental");
        assert_eq!(folder_name("Acme: HQ/2nd floor?"), "Acme- HQ-2nd floor-");
        assert_eq!(folder_name("Contoso Ltd. "), "Contoso Ltd");
        assert_eq!(folder_name("  "), "Site");
    }

    /// Saves start in the folder picked, in the open site's own folder when
    /// asked (made on the first save), and where the system says when the
    /// folder isn't there.
    /// A toast on screen used to redraw the whole window every 16 ms for
    /// its 2.4 seconds. Now only its fades want frames, and in between
    /// one wake-up is booked for when the fade-out starts.
    #[test]
    fn a_toast_asks_for_frames_only_while_it_fades() {
        let out_at = TOAST_FOR - TOAST_OUT;
        let ok = |age: f32| (age, TOAST_FOR);
        // Coming in: the next frame at once.
        assert!(toast_frames([ok(0.05)].into_iter(), true).0);
        // Holding: none, and a wake-up for the start of the fade-out.
        let (fading, next) = toast_frames([ok(1.0)].into_iter(), true);
        assert!(!fading);
        assert!((next.unwrap() - (out_at - 1.0)).abs() < 0.02);
        // Going: frames again.
        assert!(toast_frames([ok(out_at + 0.1)].into_iter(), true).0);
        // Two toasts: the earlier change is the one waited for.
        let (fading, next) = toast_frames([ok(0.5), ok(1.5)].into_iter(), true);
        assert!(!fading && (next.unwrap() - (out_at - 1.5)).abs() < 0.02);
        // Nothing may move: no fades at all, one wake-up to take it away.
        let (fading, next) = toast_frames([ok(0.05)].into_iter(), false);
        assert!(!fading && (next.unwrap() - (TOAST_FOR - 0.05)).abs() < 0.02);
        assert_eq!(toast_look(0.01, TOAST_FOR, false), (1.0, 0.0));
        assert_eq!(toast_look(1.0, TOAST_FOR, true), (1.0, 0.0));
        assert!(toast_look(0.01, TOAST_FOR, true).0 < 0.5);
        assert!(toast_frames(std::iter::empty(), true).1.is_none());
        // An error stays long enough to read why: still there, not yet
        // fading, when a confirmation has gone.
        assert!(toast_for(false) >= 6.0 && toast_for(true) < 3.0);
        let (fading, next) = toast_frames([(3.0, toast_for(false))].into_iter(), true);
        assert!(!fading && next.unwrap() > 3.0);
        assert_eq!(toast_look(3.0, toast_for(false), true), (1.0, 0.0));
    }

    /// Linux: a copy lands on the clipboard with the history-exclusion
    /// mark. Needs an X display (run under xvfb-run with --ignored).
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    #[ignore]
    fn a_linux_copy_is_marked_for_clipboard_managers() {
        let ctx = egui::Context::default();
        copy(&ctx, "Harbor2024!".into());
        let got = arboard::Clipboard::new().unwrap().get_text().unwrap();
        assert_eq!(got, "Harbor2024!");
    }

    /// The site folder made for a save dialog goes if nothing was saved in
    /// it, and stays once a file is there.
    #[test]
    fn a_cancelled_save_leaves_no_site_folder() {
        let base = std::env::temp_dir().join(format!("is-alive-tidy-{}", std::process::id()));
        let empty = base.join("Contoso");
        std::fs::create_dir_all(&empty).unwrap();
        *MADE.lock().unwrap() = Some(empty.clone());
        tidy_save_folder();
        assert!(!empty.exists());
        let used = base.join("Fabrikam");
        std::fs::create_dir_all(&used).unwrap();
        std::fs::write(used.join("report.html"), "x").unwrap();
        *MADE.lock().unwrap() = Some(used.clone());
        tidy_save_folder();
        assert!(used.join("report.html").exists());
        assert!(MADE.lock().unwrap().is_none());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn saves_start_where_settings_say() {
        let dir = std::env::temp_dir().join(format!("is-alive-save-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        set_save_dir(Some(dir.clone()), false);
        assert_eq!(save_start(), None, "not there: the system decides");
        std::fs::create_dir_all(&dir).unwrap();
        assert_eq!(save_start(), Some(dir.clone()));
        // Scratch (no site open): straight into the folder, by site or not.
        set_save_dir(Some(dir.clone()), true);
        if crate::site::current().is_none() {
            assert_eq!(save_start(), Some(dir.clone()));
        }
        // Reset: the next Save… asks where again.
        ASKED.store(true, std::sync::atomic::Ordering::Relaxed);
        set_save_dir(None, false);
        assert_eq!(save_start(), None);
        assert!(!ASKED.load(std::sync::atomic::Ordering::Relaxed));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn speed_presets_are_named_and_anything_else_is_custom() {
        for (name, t, r, _) in SPEEDS {
            assert_eq!(speed_name(*t, *r), *name);
        }
        assert_eq!(speed_name(3, 7), "Custom");
    }
    use std::path::PathBuf;

    #[test]
    fn saves_only_with_an_allowed_extension() {
        let p = |s: &str| safe_path(PathBuf::from(s), &["txt", "log"]);
        assert_eq!(p("a.txt"), PathBuf::from("a.txt"));
        assert_eq!(p("a.LOG"), PathBuf::from("a.LOG"));
        assert_eq!(p("a.bat"), PathBuf::from("a.bat.txt"));
        assert_eq!(p("report.xlsm"), PathBuf::from("report.xlsm.txt"));
        assert_eq!(p("noext"), PathBuf::from("noext.txt"));
    }

    #[test]
    fn only_plain_web_links_open() {
        assert!(super::is_web_link(
            "https://github.com/hammerknife404/is-alive/wiki"
        ));
        assert!(super::is_web_link("http://10.0.0.1:8443"));
        assert!(!super::is_web_link("file:///etc/passwd"));
        assert!(!super::is_web_link("javascript:alert(1)"));
        assert!(!super::is_web_link("https://x.example/a b"));
        assert!(!super::is_web_link("--help"));
    }

    #[test]
    fn the_appimage_libraries_stay_behind() {
        let v = "/tmp/.mount_is-aliXYZ/usr/lib:/opt/mine/lib";
        assert_eq!(
            super::host_library_path(v, Some("/tmp/.mount_is-aliXYZ")),
            Some("/opt/mine/lib".into())
        );
        assert_eq!(
            super::host_library_path(v, None),
            Some("/opt/mine/lib".into())
        );
        assert_eq!(
            super::host_library_path(
                "/tmp/.mount_is-aliXYZ/usr/lib",
                Some("/tmp/.mount_is-aliXYZ")
            ),
            None
        );
    }
}
