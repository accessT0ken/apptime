use crate::ui::*;
use eframe::egui::*;

const HEIGHT: f32 = 44.0;
const EDGE: f32 = 5.0;

pub fn logo(p: &Painter, r: Rect, grow: [f32; 3]) {
    for (i, (h, c)) in [(0.45, 120), (0.7, 180), (1.0, 250)].into_iter().enumerate() {
        let w = r.width() * 0.24;
        let x = r.left() + i as f32 * r.width() * 0.38;
        let bar = Rect::from_min_max(pos2(x, r.bottom() - r.height() * h * grow[i]), pos2(x + w, r.bottom()));
        p.rect_filled(bar, (w * 0.25) as u8, Color32::from_gray(c));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Btn {
    Min,
    Max,
    Close,
}

pub fn top_bar(ui: &mut Ui) {
    let (r, bar) = ui.allocate_exact_size(vec2(ui.available_width(), HEIGHT), Sense::click_and_drag());
    let maximized = ui.input(|i| i.viewport().maximized.unwrap_or(false));
    let on_edge = ui.input(|i| i.pointer.press_origin()).is_some_and(|p| p.y < r.top() + EDGE || p.x < r.left() + EDGE || p.x > r.right() - EDGE);
    if bar.drag_started_by(PointerButton::Primary) && !on_edge {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if bar.double_clicked() {
        ui.ctx().send_viewport_cmd(ViewportCommand::Maximized(!maximized));
    }
    let p = ui.painter().clone();
    let c = r.center().y;
    logo(&p, Rect::from_center_size(pos2(r.left() + 32.0, c), vec2(18.0, 17.0)), [1.0; 3]);
    let name = p.text(pos2(r.left() + 52.0, c), Align2::LEFT_CENTER, TITLE, bold(16.0), TEXT);
    let ver = p.text(pos2(name.right() + 8.0, c + 1.0), Align2::LEFT_CENTER, crate::update::VERSION, f(12.0), DIM);
    if std::env::var_os("APPTIME_DIR").is_some() {
        p.text(pos2(ver.right() + 10.0, c), Align2::LEFT_CENTER, "TEST DATA", bold(11.0), DIM);
    }

    let focused = ui.input(|i| i.viewport().focused.unwrap_or(true));
    let mut x = r.right() - 8.0;
    for (b, label) in [(Btn::Close, "Close"), (Btn::Max, if maximized { "Restore" } else { "Maximize" }), (Btn::Min, "Minimize")] {
        let br = Rect::from_min_max(pos2(x - 40.0, c - 15.0), pos2(x, c + 15.0));
        x -= 44.0;
        let resp = ui.interact(br, ui.scope_id().with(("window", label)), Sense::click());
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
        let hot = resp.hovered() || resp.has_focus();
        if hot {
            p.rect_filled(br, 7, if b == Btn::Close { MINE } else { RAISED });
        }
        let ink = if hot && b == Btn::Close { BG } else if hot || focused { TEXT } else { DIM };
        let s = Stroke::new(1.3, ink);
        let m = br.center();
        match b {
            Btn::Min => {
                p.line_segment([m - vec2(5.0, 0.0), m + vec2(5.0, 0.0)], s);
            }
            Btn::Max if maximized => {
                p.rect_stroke(Rect::from_center_size(m + vec2(-1.5, 1.5), vec2(8.0, 8.0)), 1, s, StrokeKind::Middle);
                p.line_segment([m + vec2(-2.5, -5.0), m + vec2(5.0, -5.0)], s);
                p.line_segment([m + vec2(5.0, -5.0), m + vec2(5.0, 2.5)], s);
            }
            Btn::Max => {
                p.rect_stroke(Rect::from_center_size(m, vec2(10.0, 10.0)), 2, s, StrokeKind::Middle);
            }
            Btn::Close => {
                p.line_segment([m - vec2(4.5, 4.5), m + vec2(4.5, 4.5)], s);
                p.line_segment([m + vec2(-4.5, 4.5), m + vec2(4.5, -4.5)], s);
            }
        }
        if resp.clicked() {
            ui.ctx().send_viewport_cmd(match b {
                Btn::Min => ViewportCommand::Minimized(true),
                Btn::Max => ViewportCommand::Maximized(!maximized),
                Btn::Close => ViewportCommand::Close,
            });
        }
    }
}

pub fn resize_edges(ctx: &Context) {
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let r = ctx.content_rect();
    let Some(p) = ctx.input(|i| i.pointer.latest_pos()) else { return };
    let (l, t) = (p.x < r.left() + EDGE, p.y < r.top() + EDGE);
    let (rt, b) = (p.x > r.right() - EDGE, p.y > r.bottom() - EDGE);
    use ResizeDirection::*;
    let (dir, cursor) = match (l, t, rt, b) {
        (true, true, ..) => (NorthWest, CursorIcon::ResizeNwSe),
        (_, true, true, _) => (NorthEast, CursorIcon::ResizeNeSw),
        (true, _, _, true) => (SouthWest, CursorIcon::ResizeNeSw),
        (_, _, true, true) => (SouthEast, CursorIcon::ResizeNwSe),
        (true, ..) => (West, CursorIcon::ResizeHorizontal),
        (_, true, ..) => (North, CursorIcon::ResizeVertical),
        (_, _, true, _) => (East, CursorIcon::ResizeHorizontal),
        (.., true) => (South, CursorIcon::ResizeVertical),
        _ => return,
    };
    ctx.set_cursor_icon(cursor);
    if ctx.input(|i| i.pointer.primary_pressed()) {
        ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
    }
}
