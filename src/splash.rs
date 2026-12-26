use crate::update::{self, Update};
use crate::{chrome, store, ui, win};
use eframe::egui::*;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const NAME: &str = "AppTime loader";
const MIN_TIME: f32 = 1.8;

#[derive(Clone, PartialEq)]
enum Step {
    Checking,
    Updating(String, f32),
    Loading,
    Ready,
    Restart,
}

struct Splash {
    start: Instant,
    step: Arc<Mutex<Step>>,
    rounded: bool,
}

/// Returns true if a new version was installed and started.
pub fn run(found: Option<Update>, check: bool) -> bool {
    let mut viewport = ViewportBuilder::default()
        .with_title(NAME)
        .with_inner_size([280.0, 300.0])
        .with_resizable(false)
        .with_decorations(false)
        .with_icon(ui::window_icon());
    if ui::test_view().is_some() {
        viewport = viewport.with_position([-4000.0, 0.0]).with_active(false).with_taskbar(false);
    }
    let opts = eframe::NativeOptions { viewport, centered: ui::test_view().is_none(), ..Default::default() };
    let step = Arc::new(Mutex::new(if check { Step::Checking } else { Step::Loading }));
    let shared = step.clone();
    std::thread::spawn(move || work(found, check, |s| *shared.lock().unwrap() = s));
    let shared = step.clone();
    let _ = eframe::run_native(NAME, opts, Box::new(|cc| {
        ui::style(&cc.egui_ctx);
        Ok(Box::new(Splash { start: Instant::now(), step: shared, rounded: false }))
    }));
    let done = step.lock().unwrap().clone();
    done == Step::Restart
}

fn work(found: Option<Update>, check: bool, set: impl Fn(Step)) {
    let found = found.or_else(|| if check { update::check(Duration::from_secs(4)) } else { None });
    if let Some(u) = found {
        set(Step::Updating(u.version.clone(), 0.0));
        if let Some(exe) = update::install(&u, |p| set(Step::Updating(u.version.clone(), p))) {
            win::quit_tracker();
            wait_for(|| !win::tracker_running());
            if std::process::Command::new(exe).arg("--updated").spawn().is_ok() {
                set(Step::Restart);
                return;
            }
        }
    }
    set(Step::Loading);
    update::clean_up();
    win::spawn_self("--background");
    wait_for(win::tracker_running);
    let root = store::dir();
    for d in store::list_days(&root) {
        store::load_day(&root, d);
    }
    set(Step::Ready);
}

fn wait_for(done: impl Fn() -> bool) {
    for _ in 0..60 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

impl eframe::App for Splash {
    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        if !self.rounded {
            self.rounded = win::round_corners(NAME);
        }
        let t = self.start.elapsed().as_secs_f32();
        let step = self.step.lock().unwrap().clone();
        if step == Step::Restart || (step == Step::Ready && t > MIN_TIME) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
        }
        let time = (t / MIN_TIME).min(1.0);
        let (text, done) = match step {
            Step::Checking => ("Checking for updates".to_string(), time * 0.4),
            Step::Updating(v, p) => (format!("Updating to {v}"), p),
            Step::Ready if time > 0.8 => ("Ready".to_string(), time),
            _ => ("Loading your stats".to_string(), time * 0.95),
        };
        ui.ctx().request_repaint_after(Duration::from_millis(16));
        CentralPanel::default().frame(Frame::new().fill(ui::BG)).show(ui, |ui| {
            let r = ui.max_rect();
            if ui.interact(r, ui.scope_id().with("move"), Sense::drag()).drag_started() {
                ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
            }
            let p = ui.painter();
            let wave = |i: usize| 0.66 + 0.34 * (t * 5.0 - i as f32 * 0.9).sin();
            chrome::logo(p, Rect::from_center_size(r.center() - vec2(0.0, 40.0), vec2(74.0, 72.0)), [wave(0), wave(1), wave(2)]);
            p.text(r.center() + vec2(0.0, 36.0), Align2::CENTER_CENTER, ui::TITLE, ui::bold(22.0), ui::TEXT);
            p.text(r.center() + vec2(0.0, 64.0), Align2::CENTER_CENTER, text, ui::f(13.0), ui::DIM);
            let track = Rect::from_center_size(r.center() + vec2(0.0, 96.0), vec2(150.0, 4.0));
            p.rect_filled(track, 2, ui::LINE);
            p.rect_filled(track.with_max_x(track.left() + track.width() * done), 2, ui::MINE);
        });
    }
}
