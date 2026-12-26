use crate::fmt::{axis_step, fmt_time};
use crate::store::{self, Day, Names, Use, PC};
use crate::win;
use eframe::egui::*;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub const TITLE: &str = "AppTime";

pub const BG: Color32 = Color32::from_gray(10);
const CARD: Color32 = Color32::from_gray(20);
pub const RAISED: Color32 = Color32::from_gray(34);
pub const LINE: Color32 = Color32::from_gray(44);
pub const TEXT: Color32 = Color32::from_gray(242);
pub const DIM: Color32 = Color32::from_gray(160);
pub const MINE: Color32 = Color32::from_gray(240);
const FADED: Color32 = Color32::from_gray(80);

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const WEEK: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

fn date(day: i32) -> String {
    let (_, m, d) = store::from_day(day);
    format!("{d} {}", MONTHS[m as usize - 1])
}

fn long_date(day: i32) -> String {
    format!("{} {}", WEEK[store::weekday(day)], date(day))
}

pub fn f(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

#[derive(Clone, Copy, PartialEq)]
enum Range {
    Day,
    Week,
    Month,
    All,
}

struct Bar {
    label: String,
    tip: String,
    value: u64,
}

struct App {
    root: PathBuf,
    days: HashMap<i32, Day>,
    all_days: Vec<i32>,
    names: Names,
    icons: HashMap<String, Option<TextureHandle>>,
    loaded: Option<Instant>,
    today: i32,
    tracking: bool,
    paused: bool,
    autostart: bool,
    range: Range,
    back: i32,
    open: bool,
    sel: Option<String>,
    show_all: bool,
    scroll_to: f32,
    rounded: bool,
    test_click: Option<Pos2>,
    test_step: i32,
}

pub fn test_view() -> Option<String> {
    std::env::var("APPTIME_DIR").and(std::env::var("APPTIME_VIEW")).ok()
}

fn title() -> String {
    test_view().unwrap_or(TITLE.into())
}

pub fn run() {
    let mut viewport = ViewportBuilder::default();
    if test_view().is_some() {
        viewport = viewport.with_position([-4000.0, 0.0]).with_active(false).with_taskbar(false);
    }
    let opts = eframe::NativeOptions {
        viewport: viewport
            .with_title(title())
            .with_decorations(false)
            .with_inner_size([860.0, 620.0])
            .with_maximized(false)
            .with_min_inner_size([820.0, 440.0])
            .with_icon(window_icon()),
        centered: test_view().is_none(),
        ..Default::default()
    };
    let _ = eframe::run_native(TITLE, opts, Box::new(|cc| {
        style(&cc.egui_ctx);
        Ok(Box::new(App::new()))
    }));
}

pub fn window_icon() -> IconData {
    let n = 32u32;
    let mut rgba = Vec::new();
    for y in 0..n {
        for x in 0..n {
            let l = match x {
                6..=10 if (17..26).contains(&y) => 120,
                13..=18 if (12..26).contains(&y) => 180,
                21..=25 if (6..26).contains(&y) => 255,
                _ => 20,
            };
            rgba.extend([l, l, l, 255]);
        }
    }
    IconData { rgba, width: n, height: n }
}

pub fn style(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    let dir = PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
    let base = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let mut add = |family: FontFamily, file: &str| {
        let mut list = base.clone();
        if let Ok(b) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(file.into(), Arc::new(FontData::from_owned(b).tweak(FontTweak { y_offset_factor: -0.08, ..Default::default() })));
            list.insert(0, file.into());
        }
        fonts.families.insert(family, list);
    };
    add(FontFamily::Proportional, "segoeui.ttf");
    add(FontFamily::Name("bold".into()), "seguisb.ttf");
    ctx.set_fonts(fonts);

    ctx.set_theme(Theme::Dark);
    let mut s = (*ctx.global_style()).clone();
    let mut v = Visuals::dark();
    v.panel_fill = BG;
    v.window_fill = Color32::from_gray(28);
    v.window_stroke = Stroke::NONE;
    v.extreme_bg_color = BG;
    v.faint_bg_color = CARD;
    v.hyperlink_color = TEXT;
    v.override_text_color = Some(TEXT);
    v.selection.bg_fill = Color32::from_gray(90);
    v.selection.stroke = Stroke::new(1.0, TEXT);
    v.popup_shadow = Shadow::NONE;
    let w = &mut v.widgets;
    for (x, fill) in [(&mut w.noninteractive, 20), (&mut w.inactive, 34), (&mut w.hovered, 50), (&mut w.active, 64), (&mut w.open, 40)] {
        x.bg_fill = Color32::from_gray(fill);
        x.weak_bg_fill = Color32::from_gray(fill);
        x.bg_stroke = Stroke::NONE;
        x.fg_stroke = Stroke::new(1.0, TEXT);
        x.corner_radius = CornerRadius::same(6);
        x.expansion = 0.0;
    }
    s.visuals = v;
    s.spacing.item_spacing = vec2(10.0, 10.0);
    s.spacing.button_padding = vec2(12.0, 6.0);
    s.interaction.selectable_labels = false;
    for (t, size) in [(TextStyle::Body, 14.0), (TextStyle::Button, 14.0), (TextStyle::Small, 12.0)] {
        s.text_styles.insert(t, f(size));
    }
    ctx.set_global_style(s);
}

fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new().fill(CARD).corner_radius(10).inner_margin(18).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add(ui);
    });
}

fn heading(ui: &mut Ui, title: &str, sub: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).font(bold(16.0)));
        if !sub.is_empty() {
            ui.label(RichText::new(sub).font(f(13.0)).color(DIM));
        }
    });
}

fn segmented<T: PartialEq + Copy>(ui: &mut Ui, now: &mut T, items: &[(T, &str)]) -> bool {
    let mut changed = false;
    let widths: Vec<f32> = items.iter().map(|(_, t)| ui.painter().layout_no_wrap(t.to_string(), f(14.0), TEXT).size().x + 26.0).collect();
    let (rect, _) = ui.allocate_exact_size(vec2(widths.iter().sum::<f32>() + 6.0, 34.0), Sense::hover());
    ui.painter().rect_filled(rect, 8, CARD);
    let mut x = rect.left() + 3.0;
    for (i, (value, text)) in items.iter().enumerate() {
        let r = Rect::from_min_size(pos2(x, rect.top() + 3.0), vec2(widths[i], 28.0));
        x += widths[i];
        let on = *now == *value;
        let resp = ui.interact(r, ui.scope_id().with(("seg", *text, i)), Sense::click()).on_hover_cursor(CursorIcon::PointingHand);
        resp.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, on, *text));
        if on || resp.hovered() || resp.has_focus() {
            ui.painter().rect_filled(r, 6, if on { MINE } else { RAISED });
        }
        ui.painter().text(r.center(), Align2::CENTER_CENTER, text, f(14.0), if on { BG } else { TEXT });
        if resp.clicked() && !on {
            *now = *value;
            changed = true;
        }
    }
    changed
}

fn switch(ui: &mut Ui, on: bool, text: &str) -> bool {
    let g = ui.painter().layout_no_wrap(text.into(), f(14.0), TEXT);
    let (r, resp) = ui.allocate_exact_size(vec2(g.size().x + 46.0, 34.0), Sense::click());
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    resp.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, on, text));
    let track = Rect::from_min_size(pos2(r.left(), r.center().y - 10.0), vec2(36.0, 20.0));
    ui.painter().rect_filled(track, 10, if on { MINE } else if resp.hovered() { FADED } else { LINE });
    let x = if on { track.right() - 10.0 } else { track.left() + 10.0 };
    ui.painter().circle_filled(pos2(x, track.center().y), 7.0, if on { BG } else { DIM });
    ui.painter().galley(pos2(r.left() + 46.0, r.center().y - g.size().y / 2.0), g, TEXT);
    resp.clicked()
}

fn tile(ui: &mut Ui, width: f32, label: &str, value: &str, sub: &str) {
    ui.allocate_ui(vec2(width, 64.0), |ui| {
        ui.set_width(width);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.label(RichText::new(label).font(f(13.0)).color(DIM));
            ui.add(Label::new(RichText::new(value).font(bold(20.0))).truncate());
            ui.label(RichText::new(sub).font(f(13.0)).color(DIM));
        });
    });
}

fn axis(ui: &Ui, rect: Rect, max: u64) -> (Rect, u64) {
    let step = axis_step(max.max(1));
    let top = max.max(1).div_ceil(step) * step;
    let plot = Rect::from_min_max(rect.min + vec2(46.0, 8.0), rect.max - vec2(4.0, 24.0));
    for i in 0..=top / step {
        let y = plot.bottom() - plot.height() * (i * step) as f32 / top as f32;
        ui.painter().hline(plot.x_range(), y.round() + 0.5, Stroke::new(1.0, LINE));
        ui.painter().text(pos2(plot.left() - 10.0, y), Align2::RIGHT_CENTER, fmt_time(i * step), f(12.0), DIM);
    }
    (plot, top)
}

fn label_every(ui: &Ui, labels: &[&str], slot: f32) -> usize {
    let widest = labels.iter().map(|l| ui.painter().layout_no_wrap(l.to_string(), f(12.0), DIM).size().x).fold(0.0, f32::max);
    ((widest + 12.0) / slot).ceil().max(1.0) as usize
}

fn columns(ui: &mut Ui, bars: &[Bar]) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 210.0), Sense::hover());
    let (plot, top) = axis(ui, rect, bars.iter().map(|b| b.value).max().unwrap_or(0));
    let slot = plot.width() / bars.len().max(1) as f32;
    let w = (slot - 2.0).min(24.0).max(1.0);
    let every = label_every(ui, &bars.iter().map(|b| b.label.as_str()).collect::<Vec<_>>(), slot);
    for (i, b) in bars.iter().enumerate() {
        let cx = plot.left() + slot * (i as f32 + 0.5);
        let hit = Rect::from_min_max(pos2(cx - slot / 2.0, plot.top()), pos2(cx + slot / 2.0, rect.bottom()));
        let resp = ui.interact(hit, ui.scope_id().with(("col", i)), Sense::hover());
        if resp.hovered() {
            ui.painter().rect_filled(hit.with_max_y(plot.bottom()), 4, Color32::from_gray(30));
        }
        if b.value > 0 {
            let h = (plot.height() * b.value as f32 / top as f32).max(2.0);
            let r = Rect::from_min_max(pos2(cx - w / 2.0, plot.bottom() - h), pos2(cx + w / 2.0, plot.bottom()));
            let round = 4.0f32.min(w / 2.0).min(h) as u8;
            ui.painter().rect_filled(r, CornerRadius { nw: round, ne: round, sw: 0, se: 0 }, MINE);
        }
        if i % every == 0 {
            ui.painter().text(pos2(cx, plot.bottom() + 8.0), Align2::CENTER_TOP, &b.label, f(12.0), DIM);
        }
        resp.on_hover_ui_at_pointer(|ui| tip(ui, &b.tip, &[("", fmt_time(b.value))]));
    }
}

fn tip(ui: &mut Ui, title: &str, rows: &[(&str, String)]) {
    ui.spacing_mut().item_spacing = vec2(8.0, 4.0);
    ui.label(RichText::new(title).font(f(13.0)).color(DIM));
    for (name, value) in rows {
        ui.horizontal(|ui| {
            if !name.is_empty() {
                ui.label(*name);
            }
            ui.label(RichText::new(value).font(bold(14.0)));
        });
    }
}

fn hbar(ui: &Ui, left: f32, y: f32, len: f32, h: f32, c: Color32) {
    if len > 0.0 {
        let r = Rect::from_min_size(pos2(left, y), vec2(len.max(2.0), h));
        let n = 4.0f32.min(h / 2.0).min(r.width()) as u8;
        ui.painter().rect_filled(r, CornerRadius { nw: 0, sw: 0, ne: n, se: n }, c);
    }
}

fn fit(ui: &Ui, text: &str, font: FontId, color: Color32, width: f32) -> Arc<Galley> {
    let mut job = text::LayoutJob::simple_singleline(text.into(), font, color);
    job.wrap = text::TextWrapping::truncate_at_width(width);
    ui.painter().layout_job(job)
}

fn heatmap(ui: &mut Ui, cells: &[[u64; 24]; 7], days: &[u32; 7]) {
    let avg = |d: usize, h: usize| cells[d][h] / days[d].max(1) as u64;
    let max = (0..7).flat_map(|d| (0..24).map(move |h| (d, h))).map(|(d, h)| avg(d, h)).max().unwrap_or(0).max(1);
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 7.0 * 24.0 + 24.0), Sense::hover());
    let left = rect.left() + 46.0;
    let slot = (rect.right() - left) / 24.0;
    for d in 0..7 {
        let y = rect.top() + d as f32 * 24.0;
        ui.painter().text(pos2(left - 10.0, y + 12.0), Align2::RIGHT_CENTER, WEEK[d], f(12.0), DIM);
        for h in 0..24 {
            let r = Rect::from_min_size(pos2(left + h as f32 * slot, y), vec2(slot, 24.0));
            let v = avg(d, h);
            let shade = if v == 0 { 27 } else { 48 + (192 * v / max) as u8 };
            ui.painter().rect_filled(r.shrink(1.0), 3, Color32::from_gray(shade));
            let resp = ui.interact(r, ui.scope_id().with(("heat", d, h)), Sense::hover());
            if resp.hovered() {
                ui.painter().rect_filled(r.expand(1.0), 4, Color32::from_gray(shade.max(60)));
            }
            resp.on_hover_ui_at_pointer(|ui| tip(ui, &format!("{} {h:02}:00 to {:02}:00", WEEK[d], (h + 1) % 24), &[("on average", fmt_time(v))]));
        }
    }
    for h in (0..24).step_by(3) {
        ui.painter().text(pos2(left + (h as f32 + 0.5) * slot, rect.bottom() - 16.0), Align2::CENTER_TOP, format!("{h:02}"), f(12.0), DIM);
    }
}

impl App {
    fn new() -> Self {
        let root = store::dir();
        App {
            days: HashMap::new(),
            all_days: vec![],
            names: Names::new(),
            root,
            icons: HashMap::new(),
            loaded: None,
            today: win::now().0,
            tracking: true,
            paused: false,
            autostart: false,
            range: Range::Day,
            back: 0,
            open: false,
            sel: None,
            show_all: false,
            scroll_to: 0.0,
            rounded: false,
            test_click: None,
            test_step: -1,
        }
        .test_view()
    }

    fn test_view(mut self) -> Self {
        for w in test_view().unwrap_or_default().split(' ') {
            match w.split_once('=').unwrap_or((w, "")) {
                ("7", _) => self.range = Range::Week,
                ("30", _) => self.range = Range::Month,
                ("all", _) => self.range = Range::All,
                ("open", _) => self.open = true,
                ("back", v) => self.back = v.parse().unwrap_or(0),
                ("sel", v) => self.sel = Some(v.into()),
                ("click", v) => self.test_click = v.split_once(',').and_then(|(x, y)| Some(pos2(x.parse().ok()?, y.parse().ok()?))),
                ("scroll", v) => self.scroll_to = v.parse().unwrap_or(0.0),
                _ => {}
            }
        }
        self
    }

    fn reload(&mut self) {
        win::flush_tracker();
        self.today = win::now().0;
        self.all_days = store::list_days(&self.root);
        for &d in &self.all_days {
            if d >= self.today - 1 || !self.days.contains_key(&d) {
                self.days.insert(d, store::load_day(&self.root, d));
            }
        }
        self.names = store::load_names(&self.root);
        self.tracking = win::tracker_running();
        self.paused = self.root.join("paused").exists();
        self.autostart = win::autostart_value().is_some();
        self.loaded = Some(Instant::now());
    }

    fn name(&self, key: &str) -> String {
        self.names.get(key).map(|n| n.0.clone()).unwrap_or_else(|| key.strip_suffix(".exe").unwrap_or(key).to_string())
    }

    fn icon(&mut self, ui: &Ui, key: &str) -> Option<TextureId> {
        if !self.icons.contains_key(key) {
            let tex = self.names.get(key).and_then(|(_, path)| win::gray_icon(path, 48)).map(|px| {
                ui.ctx().load_texture(key, ColorImage::from_rgba_unmultiplied([48, 48], &px), TextureOptions::LINEAR)
            });
            self.icons.insert(key.to_string(), tex);
        }
        self.icons[key].as_ref().map(|t| t.id())
    }

    fn draw_icon(&mut self, ui: &Ui, r: Rect, key: &str, name: &str) {
        match self.icon(ui, key) {
            Some(t) => {
                ui.painter().image(t, r, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), Color32::WHITE);
            }
            None => {
                ui.painter().rect_filled(r, 5, Color32::from_gray(55));
                let c: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
                ui.painter().text(r.center(), Align2::CENTER_CENTER, c, bold(13.0), TEXT);
            }
        }
    }

    fn span(&self, back: i32) -> (i32, i32) {
        let n = match self.range {
            Range::Day => 1,
            Range::Week => 7,
            Range::Month => 30,
            Range::All => return (self.all_days.first().copied().unwrap_or(self.today).min(self.today), self.today),
        };
        let end = self.today - back * n;
        (end - n + 1, end)
    }

    fn pick(&self, u: &Use) -> u64 {
        if self.open { u.open } else { u.active }
    }

    fn entries(&self, from: i32, to: i32) -> impl Iterator<Item = (i32, &str, u8, &Use)> {
        self.all_days.iter().filter(move |d| (from..=to).contains(*d)).filter_map(|d| Some((*d, self.days.get(d)?))).flat_map(|(d, day)| day.iter().map(move |((k, h), u)| (d, k.as_str(), *h, u)))
    }

    fn total(&self, from: i32, to: i32, key: &str) -> u64 {
        self.entries(from, to).filter(|e| e.1 == key).map(|e| self.pick(e.3)).sum()
    }

    fn time_bars(&self, from: i32, to: i32, key: &str) -> Vec<Bar> {
        let mut sums: BTreeMap<i32, u64> = BTreeMap::new();
        let months = to - from >= 92;
        let slot = |d: i32, h: u8| {
            if self.range == Range::Day {
                h as i32
            } else if months {
                let (y, m, _) = store::from_day(d);
                y * 12 + m as i32 - 1
            } else {
                d
            }
        };
        for (d, k, h, u) in self.entries(from, to) {
            if k == key {
                *sums.entry(slot(d, h)).or_default() += self.pick(u);
            }
        }
        let (a, b) = if self.range == Range::Day { (0, 23) } else { (slot(from, 0), slot(to, 0)) };
        (a..=b)
            .map(|i| {
                let value = sums.get(&i).copied().unwrap_or(0);
                let (label, tip) = if self.range == Range::Day {
                    (format!("{i:02}"), format!("{i:02}:00 to {:02}:00", (i + 1) % 24))
                } else if months {
                    let m = MONTHS[i.rem_euclid(12) as usize];
                    (m.to_string(), format!("{m} {}", i.div_euclid(12)))
                } else if self.range == Range::Week {
                    (WEEK[store::weekday(i)].to_string(), long_date(i))
                } else {
                    (date(i), long_date(i))
                };
                Bar { label, tip, value }
            })
            .collect()
    }

    fn not_counting(&mut self, ui: &mut Ui) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(32.0);
                let (text, button) = if self.tracking { ("AppTime is paused.", "Resume") } else { ("AppTime isn't counting right now.", "Start counting") };
                ui.label(text);
                if ui.button(button).clicked() {
                    if self.tracking {
                        win::resume_tracker();
                        self.loaded = None;
                    } else {
                        win::spawn_self("--background");
                        self.loaded = Instant::now().checked_sub(Duration::from_secs(9));
                    }
                }
            });
        });
    }

    fn mine(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let items = [(Range::Day, "Day"), (Range::Week, "7 days"), (Range::Month, "30 days"), (Range::All, "All time")];
            if segmented(ui, &mut self.range, &items) {
                self.back = 0;
            }
            segmented(ui, &mut self.open, &[(false, "In use"), (true, "Open")]);
            if self.range != Range::All {
                let (from, to) = self.span(self.back);
                let oldest = self.all_days.first().copied().unwrap_or(self.today);
                if ui.add_enabled(from > oldest, Button::new("<")).on_hover_text("Earlier").clicked() {
                    self.back += 1;
                }
                if ui.add_enabled(self.back > 0, Button::new(">")).on_hover_text("Later").clicked() {
                    self.back -= 1;
                }
                let text = match (self.range, self.back) {
                    (Range::Day, 0) => format!("Today, {}", date(to)),
                    (Range::Day, 1) => format!("Yesterday, {}", date(to)),
                    (Range::Day, _) => long_date(to),
                    _ => format!("{} to {}", date(from), date(to)),
                };
                ui.label(RichText::new(text).color(DIM));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if switch(ui, self.autostart, "Start with Windows") {
                    win::set_autostart(!self.autostart);
                    self.autostart = win::autostart_value().is_some();
                }
            });
        });

        let (from, to) = self.span(self.back);
        let mut apps: BTreeMap<String, Use> = BTreeMap::new();
        for (_, k, _, u) in self.entries(from, to) {
            let a = apps.entry(k.to_string()).or_default();
            a.active += u.active;
            a.open += u.open;
        }
        let pc = apps.remove(PC).unwrap_or_default();
        let mut list: Vec<(String, Use)> = apps.into_iter().filter(|(_, u)| self.pick(u) > 0).collect();
        list.sort_by_key(|(_, u)| std::cmp::Reverse(self.pick(u)));
        if self.sel.as_ref().is_some_and(|s| !list.iter().any(|(k, _)| k == s)) {
            self.sel = None;
        }

        card(ui, |ui| {
            let total = self.pick(&pc);
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(300.0);
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.label(RichText::new(if self.open { "PC switched on" } else { "Time at your PC" }).font(f(13.0)).color(DIM));
                    ui.label(RichText::new(fmt_time(total)).font(bold(48.0)));
                    if self.range != Range::All {
                        let (a, b) = self.span(self.back + 1);
                        let before = self.total(a, b, PC);
                        if before > 0 {
                            let than = if self.range == Range::Day { "the day before" } else { "the period before" };
                            let word = if total >= before { "more" } else { "less" };
                            ui.label(RichText::new(format!("{} {word} than {than}", fmt_time(total.abs_diff(before)))).font(f(13.0)).color(DIM));
                        }
                    }
                });
                let w = ((ui.available_width() - 20.0) / 2.0).max(120.0);
                if let Some((k, u)) = list.first() {
                    tile(ui, w, if self.open { "Open the longest" } else { "Most used app" }, &self.name(k), &fmt_time(self.pick(u)));
                }
                let used = self.all_days.iter().filter(|d| (from..=to).contains(*d) && self.total(**d, **d, PC) > 0).count() as u64;
                if self.range == Range::Day {
                    tile(ui, w, "Apps", &list.len().to_string(), if self.open { "were open" } else { "used" });
                } else if used > 0 {
                    tile(ui, w, "Average per day", &fmt_time(total / used), &format!("over {used} day{}", if used == 1 { "" } else { "s" }));
                }
            });
        });

        if list.is_empty() {
            card(ui, |ui| {
                ui.label(RichText::new("Nothing counted here yet").font(bold(16.0)));
                ui.label(RichText::new("Use your PC as normal and the graphs fill in by themselves. You can close this window: counting goes on in the background.").color(DIM));
            });
            return;
        }

        let key = self.sel.clone().unwrap_or(PC.into());
        card(ui, |ui| {
            let sub = match (self.range, self.sel.is_some()) {
                (Range::Day, false) => "per hour",
                (_, false) if to - from >= 92 => "per month",
                (_, false) => "per day",
                _ => "",
            };
            match self.sel.clone() {
                None => heading(ui, if self.open { "When your PC was on" } else { "When you used your PC" }, sub),
                Some(k) => {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(format!("When you {} {}", if self.open { "had open" } else { "used" }, self.name(&k))).font(bold(16.0)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui.button("Show all apps").clicked() {
                                self.sel = None;
                            }
                        });
                    });
                }
            }
            columns(ui, &self.time_bars(from, to, &key));
        });

        card(ui, |ui| {
            heading(ui, if self.open { "Apps open the longest" } else { "Most used apps" }, "click one to see when");
            let max = self.pick(&list[0].1).max(1);
            let sum: u64 = list.iter().map(|(_, u)| self.pick(u)).sum();
            let shown = if self.show_all { list.len() } else { list.len().min(10) };
            ui.spacing_mut().item_spacing.y = 2.0;
            for (k, u) in &list[..shown] {
                let name = self.name(k);
                let v = self.pick(u);
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}, {}", fmt_time(v))));
                let on = self.sel.as_ref() == Some(k);
                if resp.hovered() || resp.has_focus() || on {
                    ui.painter().rect_filled(r, 6, Color32::from_gray(30));
                }
                self.draw_icon(ui, Rect::from_center_size(pos2(r.left() + 18.0, r.center().y), vec2(24.0, 24.0)), k, &name);
                let name_w = (r.width() * 0.26).clamp(120.0, 230.0);
                let g = fit(ui, &name, f(14.0), TEXT, name_w);
                ui.painter().galley(pos2(r.left() + 40.0, r.center().y - g.size().y / 2.0), g, TEXT);
                let left = r.left() + 40.0 + name_w + 14.0;
                let len = (r.right() - 78.0 - left) * v as f32 / max as f32;
                let c = if self.sel.is_none() || on { MINE } else { FADED };
                hbar(ui, left, r.center().y - 6.0, len, 12.0, c);
                ui.painter().text(pos2(left + len.max(2.0) + 10.0, r.center().y), Align2::LEFT_CENTER, fmt_time(v), f(13.0), TEXT);
                if resp.clicked() {
                    self.sel = if on { None } else { Some(k.clone()) };
                }
                let open = self.open;
                resp.on_hover_ui_at_pointer(|ui| {
                    let mut rows = vec![("In use", fmt_time(u.active)), ("Open", fmt_time(u.open))];
                    if !open {
                        rows.push(("Share of your time", format!("{:.0}%", v as f64 * 100.0 / sum.max(1) as f64)));
                    }
                    tip(ui, &name, &rows);
                });
            }
            if list.len() > 10 {
                ui.add_space(8.0);
                let t = if self.show_all { "Show fewer".to_string() } else { format!("Show all {}", list.len()) };
                if ui.button(t).clicked() {
                    self.show_all = !self.show_all;
                }
            }
        });

        if self.range != Range::Day {
            let mut cells = [[0u64; 24]; 7];
            let mut days = [0u32; 7];
            for d in self.all_days.iter().filter(|d| (from..=to).contains(*d)) {
                days[store::weekday(*d)] += 1;
            }
            for (d, k, h, u) in self.entries(from, to) {
                if k == key {
                    cells[store::weekday(d)][h as usize] += self.pick(u);
                }
            }
            card(ui, |ui| {
                let what = self.sel.as_ref().map(|k| self.name(k)).unwrap_or_default();
                heading(ui, "Your week, hour by hour", &format!("{what}{}brighter means more", if what.is_empty() { "" } else { ", " }));
                heatmap(ui, &cells, &days);
            });
        }
        ui.label(RichText::new("\"In use\" counts the app in front while you're at the PC. \"Open\" also counts apps in the background.").font(f(13.0)).color(DIM));
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let Some(pos) = self.test_click else { return };
        ctx.request_repaint();
        let step = (input.time.unwrap_or(0.0) * 10.0) as i32 - 20;
        if step < 0 || step == self.test_step {
            return;
        }
        self.test_step = step;
        input.events.push(Event::PointerMoved(pos));
        if step >= 1 {
            input.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed: step == 1, modifiers: Modifiers::NONE });
        }
        if step >= 2 {
            self.test_click = None;
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        const EVERY: Duration = Duration::from_secs(10);
        if self.loaded.map_or(true, |t| t.elapsed() >= EVERY) {
            self.reload();
        }
        ui.ctx().request_repaint_after(EVERY);
        let ctx = ui.ctx().clone();
        if !self.rounded {
            self.rounded = win::round_corners(&title());
        }
        CentralPanel::default().frame(Frame::new().fill(BG)).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            crate::chrome::top_bar(ui);
            let area = ScrollArea::vertical().auto_shrink(false);
            let area = if self.scroll_to > 0.0 { area.vertical_scroll_offset(self.scroll_to) } else { area };
            ui.set_max_width(ui.available_width() - 6.0);
            area.show(ui, |ui| {
                Frame::new().inner_margin(Margin { left: 22, right: 16, top: 6, bottom: 18 }).show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 14.0;
                    if !self.tracking || self.paused {
                        self.not_counting(ui);
                    }
                    self.mine(ui);
                });
            });
        });
        crate::chrome::resize_edges(&ctx);
    }
}
