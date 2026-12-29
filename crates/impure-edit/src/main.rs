//! Looks at a model: its pictures, the thing itself, and the textures, side by side. What one points at in one lights up in the others.
//! A file that is not there yet begins a new model.
//! Values can be changed, places dragged, and all of it saved into the model's file, which may be edited as text as well.

mod adding;
mod floating;
mod importing;
mod knobs;
mod masking;
mod matching;
mod paint;
mod playing;
mod state;
mod ui;
mod walking;
mod wiring;

use eframe::egui;
use state::State;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const USAGE: &str = "\
usage: impurer MODEL.toml [--size WxH] [--art FOLDER] [--shot OUT.png [--click X,Y | --drag X,Y,X,Y | --type TEXT | --key KEY | --close]... [--point X,Y]]

If there is no such file yet, a new model begins.

--art: only for a model whose pictures were moved: where its paths begin, instead of where it is itself
--shot: write what the window shows to a file and end; --click, --drag, --type, which
ends with Enter, --key, such as W or ArrowUp, whose step is waited for, and --close, as if
one closed the window: after these, in their order; --point: with the mouse there";

type Shot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

/// So many frames it takes until everything has found its size.
const SETTLED: usize = 12;
/// And so many for one click or drag of a script.
const STEPS: usize = 8;

/// One thing a script does.
enum Act {
    /// From here to there with the button down; a click if that is the same.
    Drag([egui::Pos2; 2]),
    /// With Enter after it.
    Type(String),
    /// Pressed for a moment.
    Key(egui::Key),
    Close,
}

struct App {
    state: State,
    shot: Option<PathBuf>,
    /// Still to come, one after the other.
    clicks: Vec<Act>,
    point: Option<egui::Pos2>,
    frames: usize,
    taken: Shot,
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        // Not before everything has its place. Down in one frame, up in the next.
        let turn = self.frames.saturating_sub(SETTLED);
        let button =
            |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        let key = |key, pressed| egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        if self.shot.is_none() || self.frames < SETTLED {
            return;
        }
        if let Some(Act::Close) = self.clicks.get(turn / STEPS) {
            if turn.is_multiple_of(STEPS)
                && let Some(v) = input.viewports.get_mut(&input.viewport_id)
            {
                v.events.push(egui::ViewportEvent::Close);
            }
        } else if let Some(Act::Type(text)) = self.clicks.get(turn / STEPS) {
            match turn % STEPS {
                1 => input.events.push(egui::Event::Text(text.clone())),
                3 => input.events.push(key(egui::Key::Enter, true)),
                4 => input.events.push(key(egui::Key::Enter, false)),
                _ => {}
            }
        } else if let Some(&Act::Key(k)) = self.clicks.get(turn / STEPS) {
            if let 1 | 2 = turn % STEPS {
                input.events.push(key(k, turn % STEPS == 1));
            }
        } else if let Some(&Act::Drag([from, to])) = self.clicks.get(turn / STEPS) {
            // There, down, on the way in some steps, and up.
            let step = turn % STEPS;
            let at = from.lerp(to, (step.saturating_sub(1) as f32 / (STEPS - 3) as f32).min(1.0));
            input.events.push(egui::Event::PointerMoved(at));
            match step {
                1 => input.events.push(button(at, true)),
                // A click must be short, or it is none.
                2 if from == to => input.events.push(button(at, false)),
                n if n == STEPS - 1 && from != to => input.events.push(button(at, false)),
                _ => {}
            }
        } else {
            input.events.extend(self.point.map(egui::Event::PointerMoved));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.state.look_for_changes();
        ui::show(ui, &mut self.state);
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) && !self.state.may_close() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        ctx.request_repaint_after(Duration::from_millis(500));
        let Some(file) = &self.shot else { return };
        ctx.request_repaint();
        // A step takes its time, however quick the frames are.
        let turn = self.frames.saturating_sub(SETTLED);
        if !(self.state.walk.plays && turn % STEPS == STEPS - 1) {
            self.frames += 1;
        }
        if self.frames == SETTLED + STEPS * self.clicks.len() + 4 {
            let taken = self.taken.clone();
            ctx.request_screenshot(move |image| {
                if let Ok(mut t) = taken.lock() {
                    *t = Some(image);
                }
            });
        }
        if let Some(image) = self.taken.lock().ok().and_then(|mut t| t.take()) {
            let px = image.pixels().iter().map(|c| c.to_array()).collect();
            if let Err(e) = (impure::image::Image { w: image.resolution()[0], h: image.resolution()[1], px }).save(file) {
                eprintln!("{e}");
            }
            self.state.discard = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> impure::Result<()> {
    let (mut file, mut art, mut shot, mut point, mut size) = (None, None, None, None, [1500.0, 900.0]);
    let mut clicks = Vec::new();
    let mut args = std::env::args().skip(1);
    let two = |s: &str, by: char| -> Option<[f32; 2]> {
        let (a, b) = s.split_once(by)?;
        Some([a.parse().ok()?, b.parse().ok()?])
    };
    while let Some(a) = args.next() {
        let mut next = || args.next().ok_or_else(|| format!("{a} needs something after it"));
        match a.as_str() {
            "--art" => art = Some(PathBuf::from(next()?)),
            "--shot" => shot = Some(PathBuf::from(next()?)),
            "--point" => point = Some(two(&next()?, ',').ok_or("--point needs X,Y")?.into()),
            "--click" => clicks.push(Act::Drag([two(&next()?, ',').ok_or("--click needs X,Y")?.into(); 2])),
            "--type" => clicks.push(Act::Type(next()?)),
            "--key" => {
                let name = next()?;
                clicks.push(Act::Key(egui::Key::from_name(&name).ok_or_else(|| format!("there is no key {name}"))?));
            }
            "--close" => clicks.push(Act::Close),
            "--drag" => {
                let four: Vec<f32> = next()?.split(',').map(str::parse).collect::<Result<_, _>>()?;
                let [a, b, c, d] = four[..] else { return Err("--drag needs X,Y,X,Y".into()) };
                clicks.push(Act::Drag([[a, b].into(), [c, d].into()]));
            }
            "--size" => size = two(&next()?, 'x').ok_or("--size needs WxH")?,
            "--version" => {
                println!("impurer {}, format {}", impure::object::VERSION, impure::object::FORMAT);
                return Ok(());
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return Ok(());
            }
            _ if a.starts_with("--") || file.is_some() => return Err(USAGE.into()),
            _ => file = Some(PathBuf::from(a)),
        }
    }
    let state = State::new(file.ok_or(USAGE)?, art);
    if let (Some(e), true) = (&state.error, shot.is_some()) {
        return Err(e.clone().into());
    }
    let title = format!("{} - impure", state.file.display());
    let options =
        eframe::NativeOptions { viewport: egui::ViewportBuilder::default().with_inner_size(size).with_title(title), ..Default::default() };
    let app = App { state, shot, clicks, point, frames: 0, taken: Shot::default() };
    eframe::run_native("impurer", options, Box::new(|_| Ok(Box::new(app)))).map_err(|e| e.to_string().into())
}
