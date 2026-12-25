//! Looks at a model: its pictures, the thing itself, and the textures, side by side. What one points at in one lights up in the others.
//! It changes nothing. The model is edited as text, and shown anew as soon as a file changes.

mod paint;
mod state;
mod ui;

use eframe::egui;
use state::State;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const USAGE: &str = "\
usage: impure-view MODEL.toml [--art FOLDER] [--size WxH] [--shot OUT.png [--click X,Y]... [--point X,Y]]

--art: the folder the pictures are in; without it, that of the model
--shot: write what the window shows to a file and end; --click: after a click there; --point: with the mouse there";

type Shot = Arc<Mutex<Option<Arc<egui::ColorImage>>>>;

/// So many frames it takes until everything has found its size.
const SETTLED: usize = 3;

struct App {
    state: State,
    shot: Option<PathBuf>,
    /// Still to come, one after the other.
    clicks: Vec<egui::Pos2>,
    point: Option<egui::Pos2>,
    frames: usize,
    taken: Shot,
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &egui::Context, input: &mut egui::RawInput) {
        // Not before everything has its place. Down in one frame, up in the next.
        let turn = self.frames.saturating_sub(SETTLED);
        if self.shot.is_none() || self.frames < SETTLED {
            return;
        }
        if let Some(&pos) = self.clicks.get(turn / 2) {
            let (button, modifiers) = (egui::PointerButton::Primary, Default::default());
            input.events.push(egui::Event::PointerMoved(pos));
            input.events.push(egui::Event::PointerButton { pos, button, pressed: turn.is_multiple_of(2), modifiers });
        } else {
            input.events.extend(self.point.map(egui::Event::PointerMoved));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        self.state.look_for_changes();
        ui::show(ui, &mut self.state);
        let ctx = ui.ctx().clone();
        ctx.request_repaint_after(Duration::from_millis(500));
        let Some(file) = &self.shot else { return };
        ctx.request_repaint();
        self.frames += 1;
        if self.frames == SETTLED + 2 * self.clicks.len() + 4 {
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
            "--click" => clicks.push(two(&next()?, ',').ok_or("--click needs X,Y")?.into()),
            "--size" => size = two(&next()?, 'x').ok_or("--size needs WxH")?,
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
    eframe::run_native("impure-view", options, Box::new(|_| Ok(Box::new(app)))).map_err(|e| e.to_string().into())
}
