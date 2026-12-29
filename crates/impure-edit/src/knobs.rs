//! Values to change: whatever numbers a part of the file has, and handles for those that are places in a picture.

use crate::state::State;
use eframe::egui::{self, Color32, DragValue, Painter, Pos2, Rect, Sense, Stroke, Ui, Vec2, vec2};
use impure::edit::Step;
use impure::filter::{Chain, Filter, FilterSpec, Stretch};
use impure::glam;
use impure::path;
use impure::slice::propose;
use toml::Value;

enum Change {
    Number(Vec<Step>, f64),
    Bool(Vec<Step>, String, bool),
    Text(Vec<Step>, &'static str),
    /// A number that may not be there yet.
    Put(Vec<Step>, &'static str, f64),
}

const LINE: Color32 = Color32::from_rgb(255, 220, 60);
const MOVED: Color32 = Color32::from_rgb(255, 90, 255);
const REACH: Color32 = Color32::from_rgb(255, 170, 60);

fn with(path: &[Step], more: impl Into<Step>) -> Vec<Step> {
    path.iter().cloned().chain([more.into()]).collect()
}

/// How much a value changes with a pixel of the mouse.
fn speed(name: &str) -> f64 {
    match name {
        "turn" | "tilt" | "roll" => 0.5,
        "line" | "by" | "reach" | "fade" | "rect" | "middle" | "origin" | "from" | "to" | "places" | "sizes" | "pixels" | "focal"
        | "near" => 0.1,
        "steps" | "outline" | "bridge" => 0.05,
        "color" => 0.01,
        _ => 0.002,
    }
}

fn value(ui: &mut Ui, path: &[Step], name: &str, v: &Value, out: &mut Vec<Change>) {
    let mut number = |ui: &mut Ui, now: f64, whole: bool| {
        let mut new = now;
        let knob = DragValue::new(&mut new).speed(speed(name)).max_decimals(if whole { 0 } else { 3 });
        if ui.add(knob).changed() {
            out.push(Change::Number(path.to_vec(), if whole { new.round() } else { new }));
        }
    };
    match v {
        // Numbers of pieces and of pixels have to be whole.
        Value::Integer(n) => {
            number(ui, *n as f64, matches!(name, "steps" | "outline" | "bridge") || name == "size" && path.contains(&"make".into()))
        }
        Value::Float(n) => number(ui, *n, false),
        Value::Boolean(b) => {
            let mut new = *b;
            if ui.checkbox(&mut new, "").changed() {
                let (Some(Step::Key(key)), table) = (path.last(), &path[..path.len() - 1]) else { return };
                out.push(Change::Bool(table.to_vec(), key.clone(), new));
            }
        }
        Value::String(t) => {
            let choices: &[&'static str] = match name {
                "between" => &["geometric", "perspective"],
                "edge" => &["top", "right", "bottom", "left"],
                "facing" => &["front", "right", "back", "left", "up", "down"],
                _ => &[],
            };
            if choices.is_empty() {
                ui.weak(t);
                return;
            }
            egui::ComboBox::from_id_salt(format!("{path:?}")).selected_text(t).show_ui(ui, |ui| {
                for c in choices {
                    if ui.selectable_label(t == c, *c).clicked() {
                        out.push(Change::Text(path.to_vec(), c));
                    }
                }
            });
        }
        Value::Array(all) if all.iter().any(|v| matches!(v, Value::Array(_) | Value::Table(_))) => {
            ui.vertical(|ui| {
                for (i, v) in all.iter().enumerate() {
                    ui.horizontal(|ui| value(ui, &with(path, i), name, v, out));
                }
            });
        }
        Value::Array(all) => all.iter().enumerate().for_each(|(i, v)| value(ui, &with(path, i), name, v, out)),
        Value::Table(t) => {
            ui.vertical(|ui| table(ui, path, t, &[], out));
        }
        Value::Datetime(_) => {}
    }
}

fn table(ui: &mut Ui, path: &[Step], t: &toml::Table, without: &[&str], out: &mut Vec<Change>) {
    for (k, v) in t.iter().filter(|(k, _)| !without.contains(&k.as_str())) {
        ui.horizontal(|ui| {
            ui.weak(k);
            value(ui, &with(path, k.as_str()), k, v, out);
        });
    }
}

fn apply(s: &mut State, changes: Vec<Change>) {
    for c in changes {
        match c {
            Change::Number(path, to) => s.edit(&format!("{path:?}"), |d| d.set_number(&path, to)),
            Change::Bool(table, key, to) => s.edit(&format!("{table:?}{key}"), |d| d.put(&table, &key, to)),
            Change::Put(table, key, to) => s.edit(&format!("{table:?}{key}"), |d| {
                // As a number that is there, for its spelling.
                d.put(&table, key, 0)?;
                d.set_number(&with(&table, key), to)
            }),
            Change::Text(path, to) => s.edit(&format!("{path:?}"), |d| d.set(&path, to)),
        }
    }
}

/// To take a shape from a file, or one of the built-in kinds as long as there are any.
pub fn shapes(ui: &mut Ui, s: &mut State) {
    if ui.button("From a file...").on_hover_text("Copies the shape of another model into this one: a sample, or any other").clicked() {
        s.importing = Some(crate::importing::Importing::new(s));
        ui.close();
    }
    ui.weak("built in, these will go:");
    for (name, what, shape) in [
        ("Block", "A box", "{ kind = \"block\", size = [1.0, 1.0, 1.0] }"),
        ("Plane", "One rectangle: a wall, or lying a floor", "{ kind = \"plane\", size = [1.0, 1.0], facing = \"front\" }"),
        ("Gable", "A roof with a ridge from front to back", "{ kind = \"gable\", size = [1.0, 1.0], eaves = 0.05, ridge = 0.4 }"),
        ("Cross-gable", "Two roofs that cross", "{ kind = \"cross-gable\", size = 1.0, eaves = 0.05, ridge = 0.4 }"),
        (
            "Arch",
            "A wall with a round opening",
            "{ kind = \"arch\", size = [1.0, 1.0], depth = 0.15, opening = [0.5, 0.8], rise = 0.25, steps = 16 }",
        ),
        (
            "Sheets",
            "Rock or leaves, as flat pieces one behind the other",
            "{ kind = \"sheets\", size = [1.0, 1.0], depths = [0.0, 0.2, 0.4] }",
        ),
    ] {
        if !ui.button(name).on_hover_text(what).clicked() {
            continue;
        }
        let parts = s.table.get("part").and_then(Value::as_array).cloned().unwrap_or_default();
        let taken = |n: &str| parts.iter().any(|p| p.get("name").and_then(Value::as_str) == Some(n));
        let low = name.to_lowercase();
        let free = std::iter::once(low.clone()).chain((2..).map(|k| format!("{low}-{k}"))).find(|n| !taken(n)).unwrap_or_default();
        s.done();
        s.edit("add shape", |d| d.add_part(&format!("name = {free:?}\nat = [0.0, 0.0, 0.0]\nshape = {shape}\n")).map(|_| ()));
        // The new one, so that its sizes are there to be changed; and all of it to be seen.
        let first = s.loaded.as_ref().and_then(|l| l.model.faces.iter().position(|f| f.name.starts_with(&format!("{free}."))));
        s.face = first.unwrap_or(s.face);
        s.reset_view();
        ui.close();
    }
}

/// What a shape is stretched by, one after the other. All of them anew if one is added or taken away.
fn stretches(ui: &mut Ui, here: &[Step], part: &toml::Table, out: &mut Vec<Change>) -> Option<Vec<String>> {
    let all = part.get("stretch").and_then(Value::as_array).cloned().unwrap_or_default();
    let texts = || all.iter().map(|v| v.to_string()).collect::<Vec<_>>();
    let mut new = None;
    for (i, one) in all.iter().enumerate() {
        let path = with(&with(here, "stretch"), i);
        ui.horizontal_wrapped(|ui| {
            ui.weak("stretch");
            if let Some(by) = one.get("by") {
                value(ui, &with(&path, "by"), "factor", by, out);
            }
            for key in ["along", "from"] {
                if let Some(v) = one.get(key) {
                    ui.weak(key);
                    // In space, and not in pixels as others of that name.
                    value(ui, &with(&path, key), "place", v, out);
                }
            }
            if ui.small_button("x").on_hover_text("Not stretched like that any more").clicked() {
                let mut left = texts();
                left.remove(i);
                new = Some(left);
            }
        });
    }
    ui.horizontal(|ui| {
        ui.weak(if all.is_empty() { "stretch" } else { "and" });
        for (name, along, what) in [
            ("wider", "[1, 0, 0]", "To the left and right of its origin"),
            ("higher", "[0, 1, 0]", "Up from its origin, which mostly is its foot"),
            ("deeper", "[0, 0, 1]", "To the front and back of its origin"),
        ] {
            let more = "The whole shape, before any picture is laid on. Any other way can then be said as `along`, and what stays where it is as \
                        `from`";
            if ui.small_button(name).on_hover_text(format!("{what}. {more}")).clicked() {
                let one = format!("{{ along = {along}, by = 1.1, from = [0, 0, 0] }}");
                new = Some(texts().into_iter().chain([one]).collect());
            }
        }
    });
    new
}

/// The part of the file the chosen face is of.
pub fn shape(ui: &mut Ui, s: &mut State) {
    let Some(name) = s.loaded.as_ref().map(|l| l.model.faces[s.face].name.clone()) else { return };
    let Some(parts) = s.table.get("part").and_then(Value::as_array).cloned() else { return };
    let of = |p: &Value| match p.get("name").and_then(Value::as_str) {
        Some(n) if !n.is_empty() => name.strip_prefix(n).is_some_and(|rest| rest.starts_with('.')),
        _ => !name.contains('.'),
    };
    let Some((n, Value::Table(part))) = parts.iter().enumerate().find(|(_, p)| of(p)) else { return };
    egui::CollapsingHeader::new("Shape").show(ui, |ui| {
        let (mut out, mut place) = (Vec::new(), false);
        let here = path!["part", n];
        let shape = part.get("shape");
        let own = shape.and_then(|s| s.get("kind")).and_then(Value::as_str) == Some("mesh");
        if own {
            let count = |key: &str| shape.and_then(|s| s.get(key)).and_then(Value::as_array).map_or(0, Vec::len);
            ui.weak(format!("geometry of its own: {} points, {} faces", count("points"), count("faces")));
            table(ui, &here, part, &["name", "shape", "stretch", "at", "turn", "tilt", "roll"], &mut out);
        } else {
            table(ui, &here, part, &["name", "stretch", "at", "turn", "tilt", "roll"], &mut out);
        }
        let built_in = s.loaded.as_ref().and_then(|l| l.model.built_in.iter().find(|b| part.get("name").and_then(Value::as_str).unwrap_or("") == b.0));
        if let Some((_, kind)) = built_in {
            let what = "The library will not always have it. Make it its own when its sizes are right, and nothing can happen to it";
            ui.colored_label(LINE, format!("a built-in {kind}: these will go")).on_hover_text(what);
        }
        let mut list = stretches(ui, &here, part, &mut out);
        // Where it is and how it stands can be said of every shape, also if the file does not say it yet.
        ui.horizontal(|ui| {
            ui.weak("at");
            if let Some(at) = part.get("at") {
                value(ui, &with(&here, "at"), "at", at, &mut out);
            } else if ui.button("move").clicked() {
                place = true;
            }
        });
        ui.horizontal(|ui| {
            for (k, what) in [
                ("turn", "Around the upright axis: at 90 its front looks to the right"),
                ("tilt", "Its front raised: at 90 it looks straight up"),
                ("roll", "Turned in itself, against the clock"),
            ] {
                let number = |v: &Value| v.as_float().or(v.as_integer().map(|n| n as f64));
                let mut v = part.get(k).and_then(number).unwrap_or(0.0);
                ui.weak(k);
                let knob = DragValue::new(&mut v).speed(speed(k)).range(-360.0..=360.0).max_decimals(2).suffix("°");
                if ui.add(knob).on_hover_text(what).changed() {
                    out.push(Change::Put(here.to_vec(), k, v));
                }
            }
        });
        if place {
            s.done();
            s.edit("move part", |d| d.put(&here, "at", "[0.0, 0.0, 0.0]".parse::<impure::edit::Value>()?));
        }
        apply(s, out);
        if let Some(list) = list.take() {
            s.done();
            s.edit("stretches", |d| match &list[..] {
                [] => d.forget(&here, "stretch"),
                all => d.put(&here, "stretch", format!("[{}]", all.join(", ")).parse::<impure::edit::Value>()?),
            });
        }
        ui.horizontal(|ui| {
            cuts(ui, s, n);
            ui.menu_button("Add shape", |ui| shapes(ui, s));
            let what = "Keeps this shape as points and polygons in the model, so that it never changes because of the kind of shape it was made \
                        from. What it is stretched by goes into it. Nothing looks different, but there are no more sizes to change or to find: do that first";
            if (!own || part.contains_key("stretch")) && ui.button("Make it its own").on_hover_text(what).clicked() {
                s.done();
                s.edit("own shape", |d| d.own_shape(n).map(|_| ()));
            }
            if parts.len() > 1 && ui.button("Remove").on_hover_text("This shape, from the model").clicked() {
                s.done();
                s.edit("remove shape", |d| d.remove_part(n));
            }
        });
        ui.horizontal(|ui| {
            ui.weak("a pixel is so many times as high as wide");
            let mut tall = s.table.get("tall").and_then(|t| t.as_float().or(t.as_integer().map(|n| n as f64))).unwrap_or(1.0);
            let what = "1.2 for pictures of 320 x 200 made for an old screen";
            if ui.add(DragValue::new(&mut tall).speed(0.005).range(0.1..=10.0).max_decimals(3)).on_hover_text(what).changed() {
                s.edit("tall", |d| {
                    d.put(&[], "tall", 1)?;
                    d.set_number(&path!["tall"], tall)
                });
            }
        });
    });
}

/// Whether the chosen face has its texture from another one.
/// When one picture takes over from another. Only there if several show the chosen face.
pub fn pick(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    if l.remap.textures[s.face].scores.iter().filter(|t| t.shows > 0.0).count() < 2 {
        return;
    }
    let now = l.model.pick;
    let mut new = None;
    ui.horizontal(|ui| {
        ui.weak("changes picture when").on_hover_text("For all faces of this model. The seam then lies where both are equally fine");
        let what = "So much finer another picture must be, to take over from the one that is there. 0: always the finest, with a seam wherever that \
                    changes. More: fewer seams";
        for (key, value, most, end, what) in [
            ("margin", now.margin, 200.0, " % finer", what),
            ("patch", now.patch, 100.0, " % of the face", "And that on at least such a part of the face, in one piece. 0: however small it is"),
        ] {
            let mut percent = value * 100.0;
            let knob = egui::DragValue::new(&mut percent).speed(0.25).range(0.0..=most).max_decimals(1).suffix(end);
            if ui.add(knob).on_hover_text(what).changed() {
                new = Some((key, f64::from(percent) / 100.0));
            }
        }
    });
    if let Some((key, to)) = new {
        s.edit(key, |d| {
            if !d.has("pick") {
                d.put(&[], "pick", "{}".parse::<impure::edit::Value>()?)?;
            }
            // First that it is there, then how much.
            d.put(&path!["pick"], key, 0)?;
            d.set_number(&path!["pick", key], to)
        });
    }
}

/// Whether the finished textures get a raster of their own.
pub fn straighten(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    let now = l.model.straighten.filter(|s| !s.off);
    let (mut on, mut new) = (now.is_some(), now.unwrap_or_default());
    let usual = l.model.tall;
    let mut tall = new.tall.unwrap_or(usual);
    let mut change = None;
    ui.horizontal_wrapped(|ui| {
        let what = "The last thing done to the textures of this model: every face gets square texels, all alike, and about as many as the art has \
                    pixels there, instead of slivers and diamonds. Some pixels are lost by that. Filling and painting come after it";
        if ui.checkbox(&mut on, "Straight pixels").on_hover_text(what).changed() {
            change = Some("off");
        }
        if now.is_some() {
            ui.weak("size");
            let what = "So many times as large as the art. 2: twice as wide and high, so fewer pixels are lost, and those that are left are drawn \
                        with several texels";
            if ui.add(DragValue::new(&mut new.size).speed(0.01).range(0.1..=16.0).max_decimals(2).suffix("x")).on_hover_text(what).changed() {
                change = Some("size");
            }
            ui.weak("supersampling");
            let what = "So many times as fine as the art it is looked at first. With 4x and a size of 2x each texel is made of 2 x 2 places: \
                        their mean if mixed, or else the colour most of them have";
            if ui.add(DragValue::new(&mut new.fine).speed(0.05).range(1..=32).suffix("x")).on_hover_text(what).changed() {
                change = Some("fine");
            }
            let what = "The mean of all colours a texel covers. Otherwise it is one of them, and always a pixel of the art";
            if ui.checkbox(&mut new.mix, "mix").on_hover_text(what).changed() {
                change = Some("mix");
            }
            if !new.mix {
                let what = "Each pixel of the art gets one texel, whatever its colour: none twice, and none lost as long as there are as many \
                            texels. For tiles turned by a quarter";
                if ui.checkbox(&mut new.each, "each once").on_hover_text(what).changed() {
                    change = Some("each");
                }
            }
            ui.weak("tall");
            let what = "So many times as high as wide is a texel on the face. 2 for floors drawn in the usual isometric way, with their upper end \
                        away from who looks; 0.5 is twice as wide as high";
            if ui.add(DragValue::new(&mut tall).speed(0.01).range(0.1..=10.0).max_decimals(3)).on_hover_text(what).changed() {
                change = Some("tall");
            }
        }
    });
    let Some(key) = change else { return };
    s.edit(&format!("straighten {key}"), |d| {
        if !d.has("straighten") {
            return d.put(&[], "straighten", "{}".parse::<impure::edit::Value>()?);
        }
        let here = path!["straighten"];
        match key {
            "off" if on => d.forget(&here, "off"),
            "off" => d.put(&here, "off", true),
            "fine" => d.put(&here, "fine", new.fine as i64),
            "size" => {
                d.put(&here, "size", 1)?;
                d.set_number(&path!["straighten", "size"], f64::from(new.size))
            }
            "tall" => {
                d.put(&here, "tall", 1)?;
                d.set_number(&path!["straighten", "tall"], f64::from(tall))
            }
            "each" => d.put(&here, "each", new.each),
            _ => d.put(&here, "mix", new.mix),
        }
    });
}

pub fn same(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    let (faces, wishes) = (&l.model.faces, &l.model.wishes);
    let (n, own) = (s.face, faces[s.face].size);
    // Those it could be: as large, and not themselves the same as another.
    let could = |k: &usize| *k != n && wishes[*k].same.is_none() && (faces[*k].size - own).abs().max_element() <= 0.01 * own.max_element();
    let names: Vec<String> = (0..faces.len()).filter(could).map(|k| faces[k].name.clone()).collect();
    let taken = wishes.iter().any(|w| w.same == Some(n));
    if names.is_empty() || taken {
        return;
    }
    let now = wishes[n].same.map(|k| faces[k].name.clone());
    let name = faces[n].name.clone();
    let mut new = None;
    ui.horizontal(|ui| {
        ui.weak("same as").on_hover_text("This face then has the texture of that one, with all that is done to it");
        egui::ComboBox::from_id_salt("same").selected_text(now.as_deref().unwrap_or("-")).show_ui(ui, |ui| {
            if ui.selectable_label(now.is_none(), "-").clicked() {
                new = Some(None);
            }
            for of in names {
                if ui.selectable_label(now.as_ref() == Some(&of), &of).clicked() {
                    new = Some(Some(of));
                }
            }
        });
    });
    if let Some(to) = new {
        s.done();
        s.edit("same", |d| d.put_face(&name, "same", to.map(|t| t.into())));
    }
}

/// Whether what is empty in the main picture of the chosen face stays so. Only there if it has something to say.
pub fn open(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    let (wish, name) = (&l.model.wishes[s.face], l.model.faces[s.face].name.clone());
    if wish.same.is_some() || l.remap.textures[s.face].base.is_none() {
        return;
    }
    let mut now = wish.open;
    let what = "Where the main picture of this face, the one with *, is see-through, nothing is put, though another one has something there: \
                the gap under a door";
    if ui.checkbox(&mut now, "gaps stay open").on_hover_text(what).changed() {
        s.done();
        s.edit("open", |d| d.put_face(&name, "open", now.then(|| true.into())));
    }
}

/// Whether the chosen face keeps what was drawn over its edge. Only there if its edge cuts through texels.
pub fn overhang(ui: &mut Ui, s: &mut State) {
    let Some(l) = &s.loaded else { return };
    let (wish, face) = (&l.model.wishes[s.face], &l.model.faces[s.face]);
    if wish.same.is_some() || !face.is_flat() || face.is_rectangle() {
        return;
    }
    let (mut now, name) = (wish.overhang, face.name.clone());
    let what = "Texels are not cut at the edge of this face, but stand out over it as the art does, or leave a gap: for what fits into its \
                neighbours like teeth, such as tiles";
    if ui.checkbox(&mut now, "overhang").on_hover_text(what).changed() {
        s.done();
        // Said either way, as it may be so for all faces.
        s.edit("overhang", |d| d.put_face(&name, "overhang", Some(now.into())));
    }
}

/// A picture made here for the chosen face, which only fills what no other shows.
pub fn add_made(ui: &mut Ui, s: &mut State) {
    let what = "A gradient between two colours, laid onto the chosen face where no picture shows anything. It is a picture like any other: \
                turn it, crop it, stretch it, give it more weight, or another projection";
    if !ui.button("Add gradient").on_hover_text(what).clicked() {
        return;
    }
    let Some(l) = &s.loaded else { return };
    let taken = |n: &str| l.model.pictures.iter().any(|p| p.name == n);
    let name = (1..).map(|k| format!("made-{k}")).find(|n| !taken(n)).unwrap_or_default();
    let face = &l.model.faces[l.model.wishes[s.face].same.unwrap_or(s.face)].name;
    let text = format!(
        "name = {name:?}\nmake = {{ kind = \"gradient\", from = [60, 50, 40], to = [20, 16, 12], size = [16, 32], steps = 8 }}\n\
         projection = {{ kind = \"face\" }}\nturn = 0\nweight = 0\nshows = [{face:?}]\n"
    );
    let last = l.model.pictures.len();
    s.done();
    s.edit("add picture", |d| d.add_picture(&text).map(|_| ()));
    if s.loaded.as_ref().is_some_and(|l| l.model.pictures.len() > last) {
        (s.picture, s.filter) = (last, None);
    }
}

/// For the sheets of a part: where to cut the chosen picture, and how far back each piece stands.
fn cuts(ui: &mut Ui, s: &mut State, part: usize) {
    let Some(l) = &s.loaded else { return };
    let Some(p) = l.model.pictures.get(s.picture) else { return };
    let faces = &l.model.faces;
    let of = |f: usize| faces[f].name.rsplit_once('.').map(|n| n.0);
    if !faces[s.face].sheet {
        return;
    }
    let sheets: Vec<usize> = (0..faces.len()).filter(|&f| faces[f].sheet && of(f) == of(s.face)).collect();
    let what = "Cuts the chosen picture along what is dark, one piece to a sheet, and puts each as far back as its foot is drawn. A first proposal: \
                every line can be dragged afterwards";
    let mut turned = None;
    if ui.button(format!("Cut up {}", p.name)).on_hover_text(what).clicked() {
        turned = Some(false);
    }
    if ui.button("turned").on_hover_text("The same, with the near end on the right").clicked() {
        turned = Some(true);
    }
    let Some(made) = turned.and_then(|t| propose(p, faces, &sheets, t)) else { return };
    let names: Vec<String> = sheets.iter().map(|&f| faces[f].name.clone()).collect();
    let k = s.picture;
    let depths = path!["part", part, "shape", "depths"];
    let now = |s: &State| -> Option<Vec<f32>> {
        let all = s.table.get("part")?.get(part)?.get("shape")?.get("depths")?.as_array()?;
        all.iter().map(|v| v.as_float().or(v.as_integer().map(|n| n as f64)).map(|v| v as f32)).collect()
    };
    let Some(now) = now(s) else { return };
    s.done();
    s.edit("cut up", |d| {
        made.filters(&names).iter().try_for_each(|f| d.add_filter(k, f).map(|_| ()))?;
        made.depths(&now).iter().enumerate().try_for_each(|(i, v)| d.set_number(&with(&depths, i), f64::from(*v)))
    });
}

/// New filters, with values one can begin with. `w` and `h`: of the picture.
fn new_filters(w: usize, h: usize, sheet: Option<&str>) -> [(&'static str, &'static str, String); 11] {
    let (x, y) = (w / 2, h / 2);
    [
        (
            "Stretch",
            "Moves a line, and what is beside it gives way",
            format!(
                "{{ kind = \"stretch\", line = [[{}, {y}], [{}, {y}]], by = 0.0, reach = [20, 20], fade = 8, soft = false }}",
                w / 4,
                w * 3 / 4
            ),
        ),
        ("Crop", "What there is of the picture; beyond, nothing is known", format!("{{ kind = \"crop\", rect = [0, 0, {w}, {h}] }}")),
        ("Cut", "A part that is not to be used", format!("{{ kind = \"cut\", rect = [{x}, {y}, {}, {}] }}", x + 10, y + 10)),
        (
            "Trim",
            "Takes away what is to the right of a line that goes up; double click on the line for another corner",
            format!("{{ kind = \"trim\", line = [[{x}, {h}], [{x}, {y}], [{x}, 0]] }}"),
        ),
        (
            "Mask",
            "Any shape, with a brush: take away what does not belong there, and put it back. If a sheet is chosen it is for that one only",
            {
                let faces = sheet.map_or(String::new(), |f| format!("faces = [{f:?}], "));
                format!("{{ kind = \"mask\", {faces}rows = [[0, 0, {w}]] }}")
            },
        ),
        (
            "Flood",
            "Takes out what is of one colour and hangs together, from the outside or from where you click: a background, a gap, or a drawn shadow, \
             which needs an outline of 1 to leave the lines of the thing",
            "{ kind = \"flood\", color = [0, 0, 0], near = 0, from = \"outside\", outline = 0 }".into(),
        ),
        ("Mirror", "Turned over, left and right", "{ kind = \"mirror\" }".into()),
        ("Gain", "Red, green and blue times something", "{ kind = \"gain\", color = [1.0, 1.0, 1.0] }".into()),
        ("Gamma", "Above 1 brighter in the middle, below 1 darker", "{ kind = \"gamma\", value = 1.0 }".into()),
        (
            "Gradient",
            "Brightness that changes evenly from one place to another",
            format!("{{ kind = \"gradient\", from = [{x}, 0], to = [{x}, {h}], gain = [1.0, 1.0], curve = 1.0 }}"),
        ),
        ("Key", "See-through where it is of this colour", "{ kind = \"key\", color = [255, 0, 255], near = 0 }".into()),
    ]
}

/// The filters of the chosen picture, and how it is projected.
pub fn picture(ui: &mut Ui, s: &mut State) {
    let k = s.picture;
    let Some(Value::Table(spec)) = s.table.get("picture").and_then(|p| p.get(k)).cloned() else { return };
    let Some(l) = &s.loaded else { return };
    let Some(p) = l.model.pictures.get(k) else { return };
    let (w, h) = (p.image.w, p.image.h);
    let tone = l.remap.textures[s.face].scores.get(k).and_then(|t| t.tone);
    let mut out = Vec::new();
    let faces = l.model.faces.clone();
    let name = p.name.clone();
    let sheet = Some(&faces[s.face]).filter(|f| f.sheet).map(|f| f.name.clone());
    ui.horizontal_wrapped(|ui| {
        ui.strong(&name);
        for (button, what, mirrored) in [
            ("Duplicate", "The same picture once more, with all its settings", None),
            (
                "Duplicate mirrored",
                "Also with a mirror as its last filter, and attached from the opposite side: for the other half of something you know to be even",
                Some((w as f64, faces.as_slice())),
            ),
        ] {
            if ui.button(button).on_hover_text(what).clicked() {
                s.duplicate(mirrored);
            }
        }
        let what = "Three times more, with the model turned a quarter further each time: for what looks the same from every side, such as a piece \
                    of floor. Each then gives what is near to it";
        if ui.button("From all sides").on_hover_text(what).clicked() {
            s.done();
            s.edit("all sides", |d| d.all_sides(k, 4, &faces));
        }
        let what = "Once more, with the model turned half around: for what is longer than wide and looks the same from behind, such as a table";
        if ui.button("From behind too").on_hover_text(what).clicked() {
            s.done();
            s.edit("both sides", |d| d.all_sides(k, 2, &faces));
        }
        if ui.button("Remove").on_hover_text("From the model; the file with the picture stays").clicked() {
            s.remove_picture();
        }
    });
    if s.picture != k || s.loaded.as_ref().is_none_or(|l| l.model.pictures.get(k).is_none()) {
        return;
    }
    ui.horizontal(|ui| {
        ui.strong("Filters");
        ui.menu_button("Add", |ui| {
            let what = "Places on the model tied to places in the picture, which is bent until they meet";
            if ui.button("Anchors").on_hover_text(what).clicked() {
                s.open_anchors(false);
                ui.close();
            }
            for (name, what, text) in new_filters(w, h, sheet.as_deref()) {
                if ui.button(name).on_hover_text(what).clicked() {
                    s.done();
                    s.edit("add", |d| d.add_filter(k, &text).map(|_| ()));
                    s.filter = Some(s.filters(k).saturating_sub(1));
                    ui.close();
                }
            }
        });
        let what = "Adds a gain that makes this picture as bright as the first one of the chosen face, where both show the same";
        if ui.add_enabled(tone.is_some(), egui::Button::new("Match brightness")).on_hover_text(what).clicked()
            && let Some([r, g, b]) = tone
        {
            s.done();
            s.edit("match", |d| d.add_filter(k, &format!("{{ kind = \"gain\", color = [{r:.3}, {g:.3}, {b:.3}] }}")).map(|_| ()));
            s.filter = Some(s.filters(k).saturating_sub(1));
        }
    });
    let filters = spec.get("filters").and_then(Value::as_array).cloned().unwrap_or_default();
    for (i, f) in filters.iter().enumerate() {
        let Value::Table(f) = f else { continue };
        let here = path!["picture", k, "filters", i];
        ui.horizontal(|ui| {
            let off = f.get("off").and_then(Value::as_bool).unwrap_or(false);
            let mut on = !off;
            if ui.checkbox(&mut on, "").on_hover_text("Off, it stays in the file but does nothing").changed() {
                out.push(Change::Bool(here.to_vec(), "off".into(), !on));
            }
            let kind = f.get("kind").and_then(Value::as_str).unwrap_or("?");
            let says = match (kind, f.get("by")) {
                ("stretch", Some(by)) => format!("{}  stretch by {by}", i + 1),
                ("anchors", _) => {
                    let n = spec.get("anchors").and_then(Value::as_array).map_or(0, Vec::len);
                    format!("{}  anchors ({n})", i + 1)
                }
                _ => format!("{}  {kind}", i + 1),
            };
            if ui.selectable_label(s.filter == Some(i), says).on_hover_text("Open it, to change it").clicked() {
                (s.filter, s.flat) = (if s.filter == Some(i) { None } else { Some(i) }, false);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button("x").on_hover_text("Take it out").clicked() {
                    s.done();
                    s.edit("remove", |d| {
                        // The points are the filter's, and go with it.
                        if kind == "anchors" {
                            d.clear_anchors(k)?;
                        }
                        d.remove_filter(k, i)
                    });
                    s.filter = None;
                }
                for (name, first, to, can) in
                    [("down", i, i + 1, i + 1 < filters.len()), ("up", i.wrapping_sub(1), i.wrapping_sub(1), i > 0)]
                {
                    if ui
                        .add_enabled(can, egui::Button::new(name).small())
                        .on_hover_text("Filters work from the first to the last")
                        .clicked()
                    {
                        s.done();
                        s.edit("swap", |d| d.swap_filters(k, first));
                        // The one that is open stays open, wherever it is now. None is opened by this.
                        s.filter = s.filter.map(|f| {
                            if f == i {
                                to
                            } else if f == to {
                                i
                            } else {
                                f
                            }
                        });
                    }
                }
            });
        });
        if s.filter == Some(i) {
            ui.indent(i, |ui| {
                table(ui, &here, f, &["kind", "off", "rows"], &mut out);
                if f.get("kind").and_then(Value::as_str) == Some("stretch") && !f.contains_key("soft") {
                    ui.horizontal(|ui| {
                        ui.weak("soft");
                        value(ui, &with(&here, "soft"), "soft", &Value::Boolean(false), &mut out);
                    });
                }
            });
        }
    }
    let points = spec.get("anchors").and_then(Value::as_array).map_or(0, Vec::len);
    if points > 0 && !filters.iter().any(|f| f.get("kind").and_then(Value::as_str) == Some("anchors")) {
        ui.horizontal(|ui| {
            ui.weak(format!("{points} anchors, and not used"));
            if ui.button("Open").clicked() {
                s.open_anchors(true);
            }
        });
    }
    ui.horizontal(|ui| {
        ui.weak("weight");
        let mut weight = spec.get("weight").and_then(|w| w.as_float().or(w.as_integer().map(|n| n as f64))).unwrap_or(1.0);
        let slider = egui::Slider::new(&mut weight, 0.0..=4.0).clamping(egui::SliderClamping::Never).max_decimals(2);
        let what = "Its density counts so many times against that of the others. 0: only where no other picture shows anything. \
                    Type 9999 and it takes all it shows";
        if ui.add(slider).on_hover_text(what).changed() && weight >= 0.0 {
            out.push(Change::Put(path!["picture", k].to_vec(), "weight", weight));
        }
    });
    let moves = spec.contains_key("frames");
    egui::CollapsingHeader::new("Frames").id_salt(("frames", moves)).default_open(moves).show(ui, |ui| crate::playing::frames(ui, s));
    egui::CollapsingHeader::new("Settings").show(ui, |ui| {
        table(ui, &path!["picture", k], &spec, &["filters", "file", "frames", "name", "shows", "weight"], &mut out);
    });
    apply(s, out);
}

/// Something round to pull at. The place it was pulled to.
pub fn handle(ui: &Ui, painter: &Painter, at: Pos2, color: Color32, what: &str) -> Option<Pos2> {
    let r = ui.interact(Rect::from_center_size(at, vec2(16.0, 16.0)), ui.scope_id().with(("handle", what)), Sense::drag());
    painter.circle_filled(at, if r.hovered() || r.dragged() { 7.0 } else { 5.0 }, color);
    painter.circle_stroke(at, 5.0, Stroke::new(1.0, Color32::BLACK));
    let r = r.on_hover_text(what);
    r.dragged().then(|| r.interact_pointer_pos()).flatten()
}

/// The chosen filter, drawn on the picture. `screen` and `back`: from places in the picture to the screen, and the other way round.
/// Whether the mouse has something in hand.
pub fn handles(ui: &Ui, painter: &Painter, s: &mut State, screen: impl Fn(Vec2) -> Pos2, back: impl Fn(Pos2) -> Vec2) -> bool {
    let Some(n) = s.filter else { return false };
    let k = s.picture;
    let Some(Value::Table(t)) = s.table.get("picture").and_then(|p| p.get(k)?.get("filters")?.get(n)).cloned() else { return false };
    let Ok(FilterSpec { kind, .. }) = FilterSpec::try_from(t) else { return false };
    let here = path!["picture", k, "filters", n];
    // What one sees is the picture after all filters, but this one's places are those before the ones that follow it.
    let all = s.table.get("picture").and_then(|p| p.get(k)?.get("filters")?.as_array()).into_iter().flatten().skip(n + 1);
    let later: Vec<FilterSpec> = all.filter_map(|f| FilterSpec::try_from(f.as_table()?.clone()).ok()).collect();
    let Ok(later) = Chain::new(&later, |_| Ok(Vec::new())) else { return false };
    let Some(wide) = s.loaded.as_ref().and_then(|l| Some(l.model.pictures.get(k)?.image.w as f32)) else { return false };
    let screen = |p: Vec2| {
        let p = later.forth(None, glam::vec2(p.x, p.y), wide);
        screen(vec2(p.x, p.y))
    };
    let back = |at: Pos2| {
        let p = back(at);
        let p = later.back(None, glam::vec2(p.x, p.y), wide);
        vec2(p.x, p.y)
    };
    let round = |v: f32| f64::from((v * 10.0).round() / 10.0);
    let point = |p: [f32; 2]| vec2(p[0], p[1]);
    let mut set: Vec<(Vec<Step>, f64)> = Vec::new();
    let mut place = |path: Vec<Step>, to: Vec2| {
        set.push((with(&path, 0), round(to.x)));
        set.push((with(&path, 1), round(to.y)));
    };
    match &kind {
        Filter::Stretch(f) => {
            let (along, right, long) = f.axes();
            let (along, right) = (vec2(along.x, along.y), vec2(right.x, right.y));
            let a = point(f.line[0]);
            let beside = |d: f32| [a + right * d, a + along * long + right * d];
            let line = |d: f32, stroke: Stroke| {
                painter.line_segment(beside(d).map(&screen), stroke);
            };
            line(-f.reach[0], Stroke::new(1.0, REACH));
            line(f.reach[1], Stroke::new(1.0, REACH));
            line(0.0, Stroke::new(2.0, LINE));
            line(f.by, Stroke::new(2.0, MOVED));
            for (i, what) in ["The line's first end", "The line's second end"].into_iter().enumerate() {
                if let Some(to) = handle(ui, painter, screen(point(f.line[i])), LINE, what) {
                    place(with(&with(&here, "line"), i), back(to));
                }
            }
            let mid = |part: f32, d: f32| a + along * (long * part) + right * d;
            let pulled = |to: Pos2| (back(to) - a).dot(right);
            let mut new = f.clone();
            if let Some(to) = handle(ui, painter, screen(mid(0.5, f.by)), MOVED, "Where the line is moved to") {
                new.by = round(pulled(to)) as f32;
                new.reach = new.reach.map(|r| r.max((new.by.abs() / new.most()).ceil()));
            }
            let least = |f: &Stretch, side: usize| {
                let towards = if side == 0 { -f.by } else { f.by };
                (towards.max(0.0) / f.most()).max(1.0).ceil()
            };
            for (side, what) in ["How far it gives way on this side", "How far it gives way on that side"].into_iter().enumerate() {
                let d = if side == 0 { -f.reach[0] } else { f.reach[1] };
                if let Some(to) = handle(ui, painter, screen(mid(0.25, d)), REACH, what) {
                    let far = if side == 0 { -pulled(to) } else { pulled(to) };
                    new.reach[side] = (round(far) as f32).max(least(&new, side));
                }
            }
            if new != *f {
                set.push((with(&here, "by"), new.by.into()));
                (0..2).for_each(|i| set.push((with(&with(&here, "reach"), i), new.reach[i].into())));
            }
        }
        Filter::Crop { rect: [l, t, r, b] } | Filter::Cut { rect: [l, t, r, b] } => {
            let of = Rect::from_two_pos(screen(vec2(*l, *t)), screen(vec2(*r, *b)));
            painter.rect_stroke(of, 0.0, Stroke::new(1.5, LINE), egui::StrokeKind::Middle);
            let path = with(&here, "rect");
            for (first, at, what) in [(0, vec2(*l, *t), "Upper left corner"), (2, vec2(*r, *b), "Lower right corner")] {
                if let Some(to) = handle(ui, painter, screen(at), LINE, what).map(&back) {
                    // Whole pixels: a crop goes between them.
                    set.push((with(&path, first), to.x.round().into()));
                    set.push((with(&path, first + 1), to.y.round().into()));
                }
            }
        }
        Filter::Trim { line } => {
            let at: Vec<Pos2> = line.iter().map(|p| screen(point(*p))).collect();
            for w in at.windows(2) {
                painter.line_segment([w[0], w[1]], Stroke::new(2.0, LINE));
            }
            let mut new = None;
            for (i, at) in at.iter().enumerate() {
                let name = format!("Corner {}: drag it, or take it out with the right button", i + 1);
                if let Some(to) = handle(ui, painter, *at, LINE, &name) {
                    place(with(&with(&here, "line"), i), back(to));
                }
                let gone = ui.input(|i| i.pointer.secondary_clicked() && i.pointer.interact_pos().is_some_and(|p| p.distance(*at) < 8.0));
                if gone && line.len() > 2 {
                    let mut l = line.clone();
                    l.remove(i);
                    new = Some(l);
                }
            }
            // On the line, but not on a corner.
            let clicked =
                ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary).then(|| i.pointer.interact_pos()).flatten());
            if let Some(p) = clicked.filter(|p| at.iter().all(|c| c.distance(*p) > 8.0)) {
                let far = |w: &[Pos2]| {
                    let along = w[1] - w[0];
                    let part = ((p - w[0]).dot(along) / along.length_sq().max(1e-6)).clamp(0.0, 1.0);
                    p.distance(w[0] + along * part)
                };
                let near = at.windows(2).map(far).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).filter(|n| n.1 < 6.0);
                if let Some((i, _)) = near {
                    let mut l = line.clone();
                    let to = back(p);
                    l.insert(i + 1, [round(to.x) as f32, round(to.y) as f32]);
                    new = Some(l);
                }
            }
            if let Some(line) = new {
                let points: Vec<String> = line.iter().map(|p| format!("[{}, {}]", p[0], p[1])).collect();
                s.done();
                s.edit("corners", |d| d.set(&with(&here, "line"), format!("[{}]", points.join(", ")).parse::<impure::edit::Value>()?));
                return true;
            }
        }
        Filter::Gradient { from, to, .. } => {
            painter.line_segment([screen(point(*from)), screen(point(*to))], Stroke::new(1.5, LINE));
            for (key, at, what) in [("from", from, "From here"), ("to", to, "To here")] {
                if let Some(to) = handle(ui, painter, screen(point(*at)), LINE, what) {
                    place(with(&here, key), back(to));
                }
            }
        }
        _ => {}
    }
    let busy = !set.is_empty();
    if busy {
        s.edit(&format!("handles {k} {n}"), |d| set.iter().try_for_each(|(path, to)| d.set_number(path, *to)));
    }
    busy
}
