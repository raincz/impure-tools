//! Changing a model's file without touching what one did not mean to change: comments, order and spaces stay as they are.

use crate::Result;
use crate::geometry::Face;
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table};

pub use toml_edit::Value;

/// One step down into a file: `picture`, 3, `filters`, 0, `by`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Step {
    Key(String),
    At(usize),
}

impl From<&str> for Step {
    fn from(s: &str) -> Step {
        Step::Key(s.into())
    }
}

impl From<usize> for Step {
    fn from(n: usize) -> Step {
        Step::At(n)
    }
}

/// `path!["picture", 3, "at"]`
#[macro_export]
macro_rules! path {
    ($($step:expr),* $(,)?) => { [$($crate::edit::Step::from($step)),*] };
}

#[derive(Debug, Clone)]
pub struct Document {
    all: DocumentMut,
    /// The model all paths begin in: the file itself, or one of several in it.
    root: Vec<Step>,
}

impl Document {
    pub fn new(text: &str) -> Result<Document> {
        Ok(Document { all: text.parse::<DocumentMut>()?, root: Vec::new() })
    }

    /// Only one of the models in a file that has several: everything said here is then about that one. None: the file itself.
    pub fn of(text: &str, model: Option<usize>) -> Result<Document> {
        let mut d = Document::new(text)?;
        if let Some(n) = model {
            d.root = path!["model", n].to_vec();
            d.top()?;
        }
        Ok(d)
    }

    /// The table all paths begin in.
    fn top(&mut self) -> Result<&mut Table> {
        if self.root.is_empty() {
            return Ok(self.all.as_table_mut());
        }
        self.item(&[])?.as_table_mut().ok_or_else(|| "the models are not written as [[model]]".into())
    }

    pub fn text(&self) -> String {
        self.all.to_string()
    }

    fn item(&mut self, path: &[Step]) -> Result<&mut Item> {
        let mut at = self.all.as_item_mut();
        for step in self.root.iter().chain(path) {
            let next = match step {
                Step::Key(k) => at.get_mut(k.as_str()),
                Step::At(n) => at.get_mut(*n),
            };
            at = next.ok_or_else(|| format!("nothing at {step:?}"))?;
        }
        Ok(at)
    }

    /// In place of what is there. Whole numbers are written as such.
    pub fn set(&mut self, path: &[Step], to: impl Into<Value>) -> Result<()> {
        let value = self.item(path)?.as_value_mut().ok_or("no value to set there")?;
        let decor = value.decor().clone();
        *value = to.into();
        *value.decor_mut() = decor;
        Ok(())
    }

    pub fn set_number(&mut self, path: &[Step], to: f64) -> Result<()> {
        // Finer than one sees. And no 0.30000001.
        let to = (to * 1e4).round() / 1e4;
        if to == to.trunc() && to.abs() < 1e9 { self.set(path, to as i64) } else { self.set(path, to) }
    }

    /// In a table, whether the key is there already or not.
    pub fn put(&mut self, table: &[Step], key: &str, to: impl Into<Value>) -> Result<()> {
        let inside = self.item(table)?.as_table_like_mut().ok_or("no table")?;
        if inside.contains_key(key) {
            let path: Vec<Step> = table.iter().cloned().chain([key.into()]).collect();
            return self.set(&path, to);
        }
        inside.insert(key, Item::Value(to.into()));
        Ok(())
    }

    /// Whether something is said about it.
    pub fn has(&mut self, key: &str) -> bool {
        self.top().is_ok_and(|t| t.contains_key(key))
    }

    /// Say it no more, if it was said.
    pub fn forget(&mut self, table: &[Step], key: &str) -> Result<()> {
        self.item(table)?.as_table_like_mut().ok_or("no table")?.remove(key);
        Ok(())
    }

    fn filters(&mut self, picture: usize) -> Result<&mut Array> {
        self.list(picture, "filters")
    }

    /// `filters` or `anchors` of a picture, which may not be there yet.
    fn list(&mut self, picture: usize, key: &str) -> Result<&mut Array> {
        let table = self.item(&path!["picture", picture])?.as_table_like_mut().ok_or("the picture is no table")?;
        if table.get(key).is_none() {
            table.insert(key, Item::Value(Value::Array(Array::new())));
        }
        table.get_mut(key).and_then(|f| f.as_array_mut()).ok_or_else(|| format!("{key} is no list").into())
    }

    /// `filter` as in the file: `{ kind = "mirror" }`. After all others.
    pub fn add_filter(&mut self, picture: usize, filter: &str) -> Result<usize> {
        self.add_to(picture, "filters", filter)
    }

    /// The same for an anchor: `{ face = "front", on = [0, 1], at = [20, 60] }`.
    pub fn add_anchor(&mut self, picture: usize, anchor: &str) -> Result<usize> {
        self.add_to(picture, "anchors", anchor)
    }

    /// All of them.
    pub fn clear_anchors(&mut self, picture: usize) -> Result<()> {
        let table = self.item(&path!["picture", picture])?.as_table_like_mut().ok_or("the picture is no table")?;
        table.remove("anchors");
        Ok(())
    }

    pub fn remove_anchor(&mut self, picture: usize, n: usize) -> Result<()> {
        let all = self.list(picture, "anchors")?;
        if n >= all.len() {
            return Err(format!("there is no anchor {n}").into());
        }
        all.remove(n);
        Ok(())
    }

    /// A line whose ends were clicked in the wrong order: its places in the picture the other way round.
    pub fn turn_anchor(&mut self, picture: usize, n: usize) -> Result<()> {
        let anchor = path!["picture", picture, "anchors", n];
        let at = self.item(&path!["picture", picture, "anchors", n, "at"])?.as_array().ok_or("at is no list")?;
        if !at.iter().all(|v| v.is_array()) {
            return Err(format!("anchor {n} is no line").into());
        }
        let plain = |v: &Value| {
            let mut v = v.clone();
            v.decor_mut().clear();
            v
        };
        let new: Array = (0..at.len()).rev().filter_map(|i| at.get(i)).map(plain).collect();
        self.put(&anchor, "at", Value::Array(new))
    }

    /// One corner or end of a line; what is on both sides of it is then joined. Nothing is left of a point, or of a line with only two ends.
    pub fn remove_anchor_end(&mut self, picture: usize, n: usize, end: usize) -> Result<()> {
        let anchor = path!["picture", picture, "anchors", n];
        let mut lists = Vec::new();
        for key in ["on", "at"] {
            let path: Vec<Step> = anchor.iter().cloned().chain([key.into()]).collect();
            lists.push(self.item(&path)?.as_array().ok_or_else(|| format!("{key} is no list"))?.clone());
        }
        if lists.iter().any(|l| l.len() < 3 || !l.iter().all(|v| v.is_array())) {
            return self.remove_anchor(picture, n);
        }
        if lists.iter().any(|l| end >= l.len()) {
            return Err(format!("anchor {n} has no end {end}").into());
        }
        for (key, mut list) in ["on", "at"].into_iter().zip(lists) {
            list.remove(end);
            // The space before the first one went with it.
            if let Some(first) = list.get_mut(0) {
                first.decor_mut().set_prefix("");
            }
            self.put(&anchor, key, Value::Array(list))?;
        }
        Ok(())
    }

    fn add_to(&mut self, picture: usize, key: &str, entry: &str) -> Result<usize> {
        let mut value: Value = entry.parse()?;
        value.decor_mut().set_prefix("\n    ");
        let all = self.list(picture, key)?;
        all.push_formatted(value);
        all.set_trailing_comma(true);
        all.set_trailing("\n");
        Ok(all.len() - 1)
    }

    pub fn set_filter(&mut self, picture: usize, n: usize, filter: &str) -> Result<()> {
        self.set(&path!["picture", picture, "filters", n], filter.parse::<Value>()?)
    }

    /// A mask filter is this one from now on, written out in the file.
    pub fn set_mask(&mut self, picture: usize, n: usize, mask: &crate::mask::Mask) -> Result<()> {
        let here = path!["picture", picture, "filters", n];
        self.forget(&here, "file")?;
        self.put(&here, "rows", mask.text().parse::<Value>()?)
    }

    /// A face of the model's own geometry goes so far back, straight away from who sees it from outside. `name`: with that of its part.
    pub fn move_back(&mut self, name: &str, by: f64) -> Result<()> {
        #[derive(serde::Deserialize)]
        struct Shape {
            points: Vec<[f64; 3]>,
            faces: Vec<Of>,
        }
        #[derive(serde::Deserialize)]
        struct Of {
            name: String,
            polygons: Vec<Vec<usize>>,
        }
        let parts = self.part_names()?;
        for (n, part) in parts.iter().enumerate() {
            let own = |f: &str| {
                if part.is_empty() { f == name } else { name.strip_prefix(part.as_str()).and_then(|r| r.strip_prefix('.')) == Some(f) }
            };
            let shape = self.item(&path!["part", n, "shape"])?.as_value().ok_or("a shape is not written as `shape = { ... }`")?.clone();
            let Ok(shape) = toml::from_str::<std::collections::HashMap<String, Shape>>(&format!("shape = {}", shape.decorated("", "")))
            else {
                continue;
            };
            let shape = &shape["shape"];
            let Some(k) = shape.faces.iter().position(|f| own(&f.name)) else { continue };
            if self.item(&path!["part", n])?.get("stretch").is_some() {
                return Err(format!("{name} is of a part that is stretched: `impure own` puts that into its points").into());
            }
            let used: std::collections::BTreeSet<usize> = shape.faces[k].polygons.iter().flatten().copied().collect();
            let other = shape.faces.iter().enumerate().find(|(i, f)| *i != k && f.polygons.iter().flatten().any(|p| used.contains(p)));
            if let Some((_, other)) = other {
                return Err(format!("{name} has points in common with {}, which would come along: move it by hand", other.name).into());
            }
            let polygon = shape.faces[k].polygons.first().ok_or("a face without polygons")?;
            let at = |i: usize| polygon.get(i).and_then(|&p| shape.points.get(p)).map(|&p| glam::DVec3::from(p));
            let (Some(a), Some(b), Some(c)) = (at(0), at(1), at(2)) else { return Err(format!("{name} has too few points").into()) };
            let away = -(b - a).cross(c - a).normalize_or_zero();
            for i in used {
                let to = shape.points.get(i).map(|&p| glam::DVec3::from(p) + away * by).ok_or("a point that is not there")?;
                for (axis, v) in to.to_array().into_iter().enumerate() {
                    self.set_number(&path!["part", n, "shape", "points", i, axis], v)?;
                }
            }
            return Ok(());
        }
        Err(format!("{name} is no face of the model's own geometry: `impure own` makes it one").into())
    }

    pub fn remove_filter(&mut self, picture: usize, n: usize) -> Result<()> {
        let all = self.filters(picture)?;
        if n >= all.len() {
            return Err(format!("there is no filter {n}").into());
        }
        all.remove(n);
        Ok(())
    }

    /// The same picture from several sides: from all four, for what is square and looks the same from each, such as a piece of floor; or with
    /// `times` 2 only from behind as well, for what is longer than wide. For each there is one more, with the model turned further before it,
    /// around the middle of all its `faces`. What the anchors tie is only right for the first one, so the others have none.
    pub fn all_sides(&mut self, picture: usize, times: usize, faces: &[Face]) -> Result<()> {
        if !matches!(times, 2 | 4) {
            return Err("from 2 sides or from 4".into());
        }
        let table = self.pictures()?.get(picture).ok_or_else(|| format!("there is no picture {picture}"))?;
        let old = name_of(table);
        let kind = |v: &Item| v.get("kind").and_then(|k| k.as_str()).map(String::from);
        if table.get("projection").and_then(kind).as_deref() == Some("fold") {
            return Err("one that is folded around an edge cannot be turned; fold it around the others as well".into());
        }
        if table.get("projection").and_then(kind).as_deref() == Some("corners") {
            return Err("one that is held by its corners cannot be turned".into());
        }
        // Straight on a face nothing has a place.
        let placed = table.get("projection").and_then(kind).as_deref() != Some("face");
        let number = |v: &Item| v.as_float().or(v.as_integer().map(|n| n as f64));
        let turn = table.get("turn").and_then(number).unwrap_or(0.0);
        let at = [0, 1, 2].map(|i| table.get("at").and_then(|a| a.get(i)).and_then(number).unwrap_or(0.0));
        let corners = || faces.iter().flat_map(|f| f.corners.iter().copied());
        let middle = (corners().fold(Vec3::INFINITY, Vec3::min) + corners().fold(Vec3::NEG_INFINITY, Vec3::max)) / 2.0;
        let middle = if middle.is_finite() { vec3(middle.x, 0.0, middle.z) } else { Vec3::ZERO };
        let round = |angle: f64| Quat::from_rotation_y((angle as f32).to_radians());
        let of = |f: &Value, key: &str| f.as_inline_table().and_then(|f| f.get(key)).cloned();
        let anchors = |f: &Value| of(f, "kind").is_some_and(|k| k.as_str() == Some("anchors"));
        let filters = table.get("filters").and_then(|f| f.as_array()).cloned().unwrap_or_default();
        if filters.iter().any(|f| anchors(f) && of(f, "off").and_then(|o| o.as_bool()) != Some(true)) {
            return Err("it is bent to its anchors, which hold for one side only: put it in place and switch that filter off".into());
        }
        // The last one first, as each comes right after the one it is made of.
        for quarter in (1..times).rev().map(|k| k * 4 / times) {
            let by = 90.0 * quarter as f64;
            let n = self.duplicate(picture, None)?;
            let made = name_of(self.pictures()?.get(n).ok_or("no copy")?);
            let here = path!["picture", n];
            self.put(&here, "turn", 0)?;
            self.set_number(&path!["picture", n, "turn"], (turn + by).rem_euclid(360.0))?;
            let to = round(turn) * (middle - round(by) * middle);
            if placed && to.length() > 5e-5 {
                if !self.item(&here)?.as_table_like().is_some_and(|t| t.contains_key("at")) {
                    self.put(&here, "at", "[0, 0, 0]".parse::<Value>()?)?;
                }
                for (i, v) in to.to_array().into_iter().enumerate() {
                    self.set_number(&path!["picture", n, "at", i], at[i] + f64::from(v) + 0.0)?;
                }
            }
            // What was seen of the front is now seen of the back.
            let turned = |name: &str| -> Option<String> {
                let f = faces.iter().find(|f| f.name == name)?;
                let near = 1e-3 * f.size.max_element();
                let there = |g: &&Face| {
                    g.corners.len() == f.corners.len()
                        && g.corners.iter().all(|&c| {
                            let to = round(by) * (c - middle) + middle;
                            f.corners.iter().any(|d| d.distance(to) < near)
                        })
                };
                faces.iter().find(there).map(|g| g.name.clone())
            };
            rename(self.item(&here)?, turned);
            self.clear_anchors(n)?;
            if let Some(k) = filters.iter().position(anchors) {
                self.remove_filter(n, k)?;
            }
            // Called by its side, if nothing else is, also where faces name it.
            let name = format!("{old}-{}", 90 * quarter);
            if !self.pictures()?.iter().any(|t| name_of(t) == name) {
                self.set(&path!["picture", n, "name"], name.as_str())?;
                let faces = self.top()?.get_mut("face").and_then(|f| f.as_array_of_tables_mut());
                for from in faces.into_iter().flat_map(|f| f.iter_mut()).filter_map(|f| f.get_mut("from")?.as_array_mut()) {
                    from.iter_mut().filter(|v| v.as_str() == Some(&made)).for_each(|v| *v = name.as_str().into());
                }
            }
        }
        Ok(())
    }

    /// More frames after those a picture has. One with a single file begins to move by that: its file is then the first of them.
    pub fn add_frames(&mut self, picture: usize, files: &[String]) -> Result<()> {
        let tables = self.pictures()?;
        let table = tables.get_mut(picture).ok_or_else(|| format!("there is no picture {picture}"))?;
        let mut first = None;
        if !table.contains_key("frames") {
            let file = table.get("file").and_then(|f| f.as_str()).ok_or("only a picture from a file can have more frames")?.to_string();
            // Frames may change places, so its name can no longer be that of the first one.
            if !table.contains_key("name") {
                let name = name_of(table);
                name_first(table, &name);
            }
            table.remove("file");
            first = Some(file);
        }
        for f in first.iter().chain(files) {
            self.add_to(picture, "frames", &Value::from(f.as_str()).to_string())?;
        }
        Ok(())
    }

    fn frame(&mut self, picture: usize, n: usize) -> Result<&mut Array> {
        let all = self.list(picture, "frames")?;
        if n < all.len() { Ok(all) } else { Err(format!("there is no frame {}", n + 1).into()) }
    }

    /// This one and the next change places.
    pub fn swap_frames(&mut self, picture: usize, n: usize) -> Result<()> {
        let all = self.frame(picture, n + 1)?;
        let [a, b] = [n, n + 1].map(|i| all.get(i).cloned());
        let (Some(mut a), Some(mut b)) = (a, b) else { return Ok(()) };
        // Each line stays as it is written.
        std::mem::swap(a.decor_mut(), b.decor_mut());
        all.replace_formatted(n, b);
        all.replace_formatted(n + 1, a);
        Ok(())
    }

    /// Not the last one: then it is the picture that has to go.
    pub fn remove_frame(&mut self, picture: usize, n: usize) -> Result<()> {
        let all = self.frame(picture, n)?;
        if all.len() < 2 {
            return Err("it is the only frame: remove the picture instead".into());
        }
        all.remove(n);
        Ok(())
    }

    /// How far it is moved, in pixels to the right and down.
    pub fn move_frame(&mut self, picture: usize, n: usize, to: [i32; 2]) -> Result<()> {
        let all = self.frame(picture, n)?;
        let old = all.get(n).ok_or("no such frame")?;
        let file = old.as_str().or_else(|| old.as_inline_table()?.get("file")?.as_str()).ok_or("a frame without a file")?;
        let file = Value::from(file).to_string();
        let mut new: Value =
            if to == [0, 0] { file.parse()? } else { format!("{{ file = {file}, at = [{}, {}] }}", to[0], to[1]).parse()? };
        *new.decor_mut() = old.decor().clone();
        all.replace_formatted(n, new);
        Ok(())
    }

    fn animations(&mut self) -> Result<&mut ArrayOfTables> {
        let all = self.all.as_table_mut();
        if !all.contains_key("animation") {
            all.insert("animation", Item::ArrayOfTables(ArrayOfTables::new()));
        }
        all["animation"].as_array_of_tables_mut().ok_or_else(|| "the animations are not written as [[animation]]".into())
    }

    /// One that plays all frames in their order, until something else is said of it.
    pub fn add_animation(&mut self, name: &str) -> Result<usize> {
        let mut new = Table::new();
        new.insert("name", toml_edit::value(name));
        new.insert("fps", toml_edit::value(8));
        new.decor_mut().set_prefix("\n");
        let all = self.animations()?;
        all.push(new);
        Ok(all.len() - 1)
    }

    pub fn remove_animation(&mut self, n: usize) -> Result<()> {
        let all = self.animations()?;
        if n >= all.len() {
            return Err(format!("there is no animation {n}").into());
        }
        all.remove(n);
        if all.is_empty() {
            self.all.as_table_mut().remove("animation");
        }
        Ok(())
    }

    fn pictures(&mut self) -> Result<&mut ArrayOfTables> {
        self.item(&path!["picture"])?.as_array_of_tables_mut().ok_or_else(|| "the pictures are not written as [[model.picture]]".into())
    }

    /// The same picture once more, right after it, with all that is said of it. Where a face lists the pictures it may be made from, the new
    /// one stands beside the old one. `mirrored`: how wide the picture is, and all faces there are. Then a mirror is the last of its filters,
    /// so that those before it go on working as they do, and it is attached from the other side of the model's middle, x = 0. That the
    /// thing is even is for who asks for this to know. The number of the new one.
    pub fn duplicate(&mut self, picture: usize, mirrored: Option<(f64, &[Face])>) -> Result<usize> {
        let tables = self.pictures()?;
        let names: Vec<String> = tables.iter().map(name_of).collect();
        let mut new = tables.get(picture).ok_or_else(|| format!("there is no picture {picture}"))?.clone();
        let old = &names[picture];
        let end = if mirrored.is_some() { "mirrored" } else { "copy" };
        let numbered = (2..).map(|n| format!("{old}-{end}-{n}"));
        let name = std::iter::once(format!("{old}-{end}")).chain(numbered).find(|n| !names.contains(n)).unwrap_or_default();
        // A comment before it is about the old one.
        new.decor_mut().set_prefix("\n");
        anywhere(&mut new);
        if new.contains_key("name") {
            new["name"] = toml_edit::value(&name);
        } else {
            name_first(&mut new, &name);
        }
        if let Some((wide, faces)) = mirrored {
            other_side(&mut new, wide, faces)?;
        }
        tables.insert(picture + 1, new);
        if mirrored.is_some() {
            self.add_filter(picture + 1, "{ kind = \"mirror\" }")?;
        }
        self.listed(|list| {
            let at = list.iter().position(|v| v.as_str() == Some(old));
            if let Some(at) = at {
                list.insert(at + 1, name.as_str());
            }
        });
        Ok(picture + 1)
    }

    /// What a [fit](crate::fit) found for a picture. `at` and `turn` may not have been there.
    pub fn put_fit(&mut self, picture: usize, knobs: &[Vec<Step>], values: &[f64]) -> Result<()> {
        for (key, new) in [("at", "[0, 0, 0]"), ("turn", "0")] {
            let asked = knobs.iter().any(|k| k.get(2) == Some(&key.into()) && k[0] == "picture".into());
            let there = self.item(&path!["picture", picture])?.as_table_like().is_some_and(|t| t.contains_key(key));
            if asked && !there {
                self.put(&path!["picture", picture], key, new.parse::<Value>()?)?;
            }
        }
        knobs.iter().zip(values).try_for_each(|(k, v)| self.set_number(k, *v))
    }

    /// Another picture, after all others. `text`: what is said of it, line by line as in a model, without its heading.
    pub fn add_picture(&mut self, text: &str) -> Result<usize> {
        self.add_table("picture", text)
    }

    /// The same for a part.
    pub fn add_part(&mut self, text: &str) -> Result<usize> {
        self.add_table("part", text)
    }

    /// All parts of the model in another file, copied: as geometry, where they stand there, and with names that nothing here has. What they are
    /// called then. `text`: that whole file, with a single model.
    pub fn add_parts_of(&mut self, text: &str) -> Result<Vec<String>> {
        let all = crate::object::models(&crate::object::read(text)?)?;
        let [(model, _)] = &all[..] else { return Err(format!("there are {} models in it, and it has to be one", all.len()).into()) };
        let mut other = Document::of(text, Some(0))?;
        let names = other.part_names()?;
        for n in 0..names.len() {
            other.own_shape(n)?;
        }
        let parts = other.top()?.get("part").and_then(|p| p.as_array_of_tables()).cloned().unwrap_or_default();
        let mut added = Vec::new();
        for (part, name) in parts.iter().zip(names) {
            let taken = self.part_names().unwrap_or_default();
            let name = if name.is_empty() { model.clone() } else { name };
            let free = (2..).map(|k| format!("{name}-{k}"));
            let name = std::iter::once(name.clone()).chain(free).find(|n| !taken.contains(n)).unwrap_or_default();
            let mut part = part.clone();
            // Its comment is about the file it was in.
            part.decor_mut().clear();
            part.remove("name");
            self.add_part(&format!("name = {}\n{part}", Value::from(name.as_str())))?;
            added.push(name);
        }
        Ok(added)
    }

    fn add_table(&mut self, key: &str, text: &str) -> Result<usize> {
        let mut new = text.parse::<DocumentMut>()?.as_table().clone();
        new.set_implicit(false);
        // The first thing in a file needs no space before it.
        new.decor_mut().set_prefix(if self.all.is_empty() { "" } else { "\n" });
        anywhere(&mut new);
        let top = self.top()?;
        if !top.contains_key(key) {
            top.insert(key, Item::ArrayOfTables(ArrayOfTables::new()));
        }
        let all = top.get_mut(key).and_then(|p| p.as_array_of_tables_mut()).ok_or_else(|| format!("not written as [[{key}]]"))?;
        all.push(new);
        Ok(all.len() - 1)
    }

    /// Its shape as geometry of the model's own, in place of the kind and sizes it was made from: nothing changes, and nothing can any more
    /// because of that kind of shape. What it was stretched by goes into it as well. Its place and how it stands are left as they are. False if
    /// it is so already.
    pub fn own_shape(&mut self, part: usize) -> Result<bool> {
        #[derive(serde::Deserialize)]
        struct Only {
            shape: crate::geometry::Shape,
            #[serde(default)]
            stretch: Vec<crate::geometry::Stretch>,
        }
        let here = path!["part", part, "shape"];
        let now = self.item(&here).map_err(|_| format!("there is no part {part} with a shape"))?;
        let value = now.as_value().ok_or("its shape is not written as `shape = { ... }`")?.clone().decorated("", "");
        let by = self
            .item(&path!["part", part])?
            .get("stretch")
            .map(|s| s.as_value().ok_or("its stretch is not written as a list"))
            .transpose()?;
        let by = by.map_or(String::new(), |b| format!("stretch = {}\n", b.clone().decorated("", "")));
        let Only { shape, stretch } = toml::from_str(&format!("shape = {value}\n{by}"))?;
        if matches!(shape, crate::geometry::Shape::Mesh(_)) && stretch.is_empty() {
            return Ok(false);
        }
        self.set(&here, shape.mesh(&stretch)?.text().parse::<Value>()?)?;
        self.forget(&path!["part", part], "stretch")?;
        Ok(true)
    }

    /// Of all parts, empty for those without one.
    pub fn part_names(&mut self) -> Result<Vec<String>> {
        let all = self.top()?.get("part").and_then(|p| p.as_array_of_tables()).ok_or("the parts are not written as [[model.part]]")?;
        Ok(all.iter().map(|p| p.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string()).collect())
    }

    pub fn remove_part(&mut self, part: usize) -> Result<()> {
        let all =
            self.top()?.get_mut("part").and_then(|p| p.as_array_of_tables_mut()).ok_or("the parts are not written as [[model.part]]")?;
        if part >= all.len() {
            return Err(format!("there is no part {part}").into());
        }
        all.remove(part);
        Ok(())
    }

    /// Say something about a face, in an entry of its own if there is none yet. Without a value it is said no more.
    pub fn put_face(&mut self, name: &str, key: &str, to: Option<Value>) -> Result<()> {
        let top = self.top()?;
        if !top.contains_key("face") {
            top.insert("face", Item::ArrayOfTables(ArrayOfTables::new()));
        }
        let all = top.get_mut("face").and_then(|f| f.as_array_of_tables_mut()).ok_or("the faces are not written as [[model.face]]")?;
        let at = all.iter().position(|f| f.get("name").and_then(|n| n.as_str()) == Some(name));
        match (at, to) {
            (Some(at), Some(to)) => self.put(&path!["face", at], key, to)?,
            (Some(at), None) => {
                let f = all.get_mut(at).ok_or("no such face")?;
                f.remove(key);
                // Nothing left to say.
                if f.len() == 1 {
                    all.remove(at);
                }
            }
            (None, Some(to)) => {
                let mut f = Table::new();
                f.decor_mut().set_prefix("\n");
                f.insert("name", toml_edit::value(name));
                f.insert(key, Item::Value(to));
                all.push(f);
            }
            (None, None) => {}
        }
        let top = self.top()?;
        if top.get("face").and_then(|f| f.as_array_of_tables()).is_some_and(|f| f.is_empty()) {
            top.remove("face");
        }
        Ok(())
    }

    /// Also from the lists of faces.
    pub fn remove_picture(&mut self, picture: usize) -> Result<()> {
        let all = self.pictures()?;
        let name = name_of(all.get(picture).ok_or_else(|| format!("there is no picture {picture}"))?);
        all.remove(picture);
        self.listed(|list| list.retain(|v| v.as_str() != Some(&name)));
        Ok(())
    }

    /// For every list of pictures a face has.
    fn listed(&mut self, change: impl Fn(&mut Array)) {
        let faces = self.top().ok().and_then(|t| t.get_mut("face")).and_then(|f| f.as_array_of_tables_mut());
        for f in faces.into_iter().flat_map(|f| f.iter_mut()) {
            if let Some(list) = f.get_mut("from").and_then(|l| l.as_array_mut()) {
                change(list);
            }
        }
    }

    /// The one after it goes before it.
    pub fn swap_filters(&mut self, picture: usize, n: usize) -> Result<()> {
        let all = self.filters(picture)?;
        if n + 1 >= all.len() {
            return Err(format!("there is no filter after {n}").into());
        }
        let mut next = all.remove(n + 1);
        // Spaces and comments belong to the place, not to what stands there.
        let here = all.get(n).map(|v| v.decor().clone()).unwrap_or_default();
        let there = std::mem::replace(next.decor_mut(), here);
        all.insert_formatted(n, next);
        if let Some(v) = all.get_mut(n + 1) {
            *v.decor_mut() = there;
        }
        Ok(())
    }
}

/// What is said about a whole [object](crate::object), and not about one of its models.
impl Document {
    /// Another one, still without anything in it.
    pub fn add_model(&mut self, name: &str) -> Result<usize> {
        self.root.clear();
        self.add_table("model", &format!("name = {name:?}\n"))
    }

    /// The same model once more, right after it, under a name of its own. It is shown as the old one is first shown, right after that.
    pub fn duplicate_model(&mut self, n: usize) -> Result<usize> {
        let all = self.many("model")?;
        let name = |m: &Table| m.get("name").and_then(|n| n.as_str()).unwrap_or_default().to_string();
        let names: Vec<String> = all.iter().map(name).collect();
        let mut new = all.get(n).cloned().ok_or_else(|| format!("there is no model {n}"))?;
        // Of front-2 the next one is front-3, and not front-2-2.
        let old = &names[n];
        let stem = old.rsplit_once('-').filter(|(_, k)| k.parse::<usize>().is_ok()).map_or(old.as_str(), |s| s.0);
        let free = (2..).map(|k| format!("{stem}-{k}")).find(|n| !names.contains(n)).unwrap_or_default();
        new.insert("name", toml_edit::value(&free));
        // A comment before it is about the old one.
        new.decor_mut().set_prefix("\n");
        all.insert(n + 1, new);
        all.iter_mut().for_each(anywhere);
        if self.all.contains_key("show") {
            let shows = self.many("show")?;
            let first = shows.iter().position(|s| s.get("model").and_then(|m| m.as_str()) == Some(old));
            if let Some((k, mut show)) = first.and_then(|k| Some((k, shows.get(k)?.clone()))) {
                show.insert("model", toml_edit::value(&free));
                show.decor_mut().set_prefix("\n");
                shows.insert(k + 1, show);
                shows.iter_mut().for_each(anywhere);
            }
        }
        Ok(n + 1)
    }

    /// What is shown on one side once more on the other one, as in a mirror: for what is even, or was drawn from one side only. It comes right
    /// after it.
    pub fn mirror_show(&mut self, n: usize) -> Result<usize> {
        let all = self.many("show")?;
        let mut new = all.get(n).cloned().ok_or("there is nothing to mirror")?;
        let number = |v: Option<&Item>| v.and_then(|v| v.as_float().or(v.as_integer().map(|n| n as f64)));
        let write = |v: f64| if v == v.trunc() { Value::from(v as i64) } else { Value::from(v) };
        if let Some(turn) = number(new.get("turn")).filter(|t| *t != 0.0) {
            new.insert("turn", Item::Value(write(-turn)));
        }
        if let Some(v) = new.get_mut("at").and_then(|a| a.get_mut(0))
            && let Some(x) = number(Some(v)).filter(|x| *x != 0.0)
        {
            *v = Item::Value(write(-x));
        }
        if let Some(around) = new.get("around") {
            let [a, b] = [0, 1].map(|i| number(around.get(i)).unwrap_or(0.0));
            new.insert("around", Item::Value(Value::Array([write(-b), write(-a)].into_iter().collect())));
        }
        if new.get("mirror").and_then(|m| m.as_bool()) == Some(true) {
            new.remove("mirror");
        } else {
            new.insert("mirror", toml_edit::value(true));
        }
        new.decor_mut().set_prefix("\n");
        all.insert(n + 1, new);
        all.iter_mut().for_each(anywhere);
        Ok(n + 1)
    }

    /// And wherever it is shown.
    pub fn remove_model(&mut self, n: usize) -> Result<()> {
        let all = self.many("model")?;
        if all.len() < 2 {
            return Err("the last model has to stay".into());
        }
        let name = all.get(n).and_then(|m| m.get("name")).and_then(|n| n.as_str()).map(String::from).ok_or("there is no such model")?;
        all.remove(n);
        if self.all.contains_key("show") {
            self.many("show")?.retain(|s| s.get("model").and_then(|m| m.as_str()) != Some(&name));
        }
        Ok(())
    }

    /// Also wherever it is shown, or a picture is from it.
    pub fn rename_model(&mut self, n: usize, to: &str) -> Result<()> {
        self.root.clear();
        let old = self.item(&path!["model", n, "name"])?.as_str().map(String::from);
        let models = self.many("model")?;
        let names: Vec<String> = models.iter().filter_map(|m| Some(m.get("name")?.as_str()?.to_string())).collect();
        let pictures = models.iter_mut().filter_map(|m| m.get_mut("picture")?.as_array_of_tables_mut()).flat_map(|p| p.iter_mut());
        for from in pictures.filter_map(|p| p.get_mut("model")) {
            let new = from.as_str().and_then(|said| {
                let rest = said.strip_prefix(old.as_deref()?)?;
                (crate::object::named(&names, said)?.0 == n).then(|| format!("{to}{rest}"))
            });
            if let Some(new) = new {
                *from = toml_edit::value(new);
            }
        }
        self.set(&path!["model", n, "name"], to)?;
        if self.all.contains_key("show") {
            for s in self.many("show")?.iter_mut().filter(|s| s.get("model").and_then(|m| m.as_str()) == old.as_deref()) {
                s.insert("model", toml_edit::value(to));
            }
        }
        Ok(())
    }

    fn many(&mut self, key: &str) -> Result<&mut ArrayOfTables> {
        self.all.get_mut(key).and_then(|a| a.as_array_of_tables_mut()).ok_or_else(|| format!("not written as [[{key}]]").into())
    }

    /// From everywhere, after all others.
    pub fn add_show(&mut self, model: &str) -> Result<usize> {
        self.root.clear();
        self.add_table("show", &format!("model = {model:?}\n"))
    }

    pub fn remove_show(&mut self, n: usize) -> Result<()> {
        let all = self.many("show")?;
        if n >= all.len() {
            return Err(format!("there is nothing number {n} that is shown").into());
        }
        all.remove(n);
        Ok(())
    }

    /// The one after it goes before it.
    pub fn swap_shows(&mut self, n: usize) -> Result<()> {
        let all = self.many("show")?;
        let next = all.get(n + 1).cloned().ok_or("nothing is shown after that one")?;
        all.remove(n + 1);
        all.insert(n, next);
        // They have changed places, whatever they were in the file.
        all.iter_mut().for_each(anywhere);
        Ok(())
    }

    /// Instead of one that is shown: so many all around, each turned further and seen from its own side only.
    pub fn repeat_show(&mut self, n: usize, times: usize) -> Result<()> {
        let all = self.many("show")?;
        let one = all.get(n).cloned().ok_or("there is nothing to repeat")?;
        let number = |v: Option<&Item>| v.and_then(|v| v.as_float().or(v.as_integer().map(|n| n as f64))).unwrap_or(0.0);
        let (step, first) = (360.0 / times.max(1) as f64, number(one.get("turn")));
        let write = |v: f64| if v == v.trunc() { Value::from(v as i64) } else { Value::from(v) };
        all.remove(n);
        for k in 0..times {
            let mut new = one.clone();
            let middle = step * k as f64;
            if first + middle != 0.0 || new.contains_key("turn") {
                new.insert("turn", Item::Value(write(first + middle)));
            }
            new.insert("around", Item::Value(Value::Array([write(middle - step / 2.0), write(middle + step / 2.0)].into_iter().collect())));
            if new.decor().prefix().is_none() {
                new.decor_mut().set_prefix("\n");
            }
            all.insert(n + k, new);
        }
        all.iter_mut().for_each(anywhere);
        Ok(())
    }
}

/// A name for what has none, before all else, where one looks for it.
fn name_first(t: &mut Table, name: &str) {
    let rest: Vec<(String, Item)> = t.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    let keys: Vec<_> = rest.iter().map(|(k, _)| t.key(k).cloned()).collect();
    rest.iter().for_each(|(k, _)| drop(t.remove(k)));
    t.insert("name", toml_edit::value(name));
    for ((k, v), key) in rest.into_iter().zip(keys) {
        match key {
            Some(key) => t.insert_formatted(&key, v),
            None => t.insert(&k, v),
        };
    }
}

/// As a model calls the picture.
fn name_of(t: &Table) -> String {
    let text = |k: &str| t.get(k).and_then(|v| v.as_str());
    let file = || std::path::Path::new(text("file").unwrap_or_default()).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    text("name").or(text("model")).map_or_else(file, String::from)
}

/// Forget where in the file it was, or its parts would be written among those of the one it is a copy of.
fn anywhere(t: &mut Table) {
    t.set_position(None);
    for (_, v) in t.iter_mut() {
        if let Some(t) = v.as_table_mut() {
            anywhere(t);
        } else if let Some(all) = v.as_array_of_tables_mut() {
            all.iter_mut().for_each(anywhere);
        }
    }
}

/// The names of faces a picture speaks of, where there is another one.
fn rename(picture: &mut Item, to: impl Fn(&str) -> Option<String>) {
    let change = |list: Option<&mut Array>| {
        for v in list.into_iter().flat_map(|l| l.iter_mut()) {
            if let Some(new) = v.as_str().and_then(&to) {
                let decor = v.decor().clone();
                *v = new.into();
                *v.decor_mut() = decor;
            }
        }
    };
    for key in ["shows", "hides"] {
        change(picture.get_mut(key).and_then(|l| l.as_array_mut()));
    }
    for f in picture.get_mut("filters").and_then(|f| f.as_array_mut()).into_iter().flat_map(|f| f.iter_mut()) {
        change(f.as_inline_table_mut().and_then(|f| f.get_mut("faces")).and_then(|l| l.as_array_mut()));
    }
}

/// A picture seen from the other side of the plane x = 0, and turned over, so that a point is drawn where its mirror image was.
fn other_side(t: &mut Table, wide: f64, faces: &[Face]) -> Result<()> {
    fn change(v: Option<&mut Item>, to: impl Fn(f64) -> f64) {
        let Some(v) = v.and_then(|v| v.as_value_mut()) else { return };
        let Some(now) = v.as_float().or(v.as_integer().map(|n| n as f64)) else { return };
        // No -0.
        let new = (to(now) * 1e4).round() / 1e4 + 0.0;
        let decor = v.decor().clone();
        *v = if new == new.trunc() { (new as i64).into() } else { new.into() };
        *v.decor_mut() = decor;
    }
    let (minus, over) = (|v: f64| -v, |v: f64| wide - v);
    change(t.get_mut("turn"), minus);
    change(t.get_mut("at").and_then(|a| a.get_mut(0)), minus);
    // Left becomes right in the names of faces, if there are such.
    let swapped = |n: &str| {
        let to: String = n
            .split_inclusive(['.', '-'])
            .map(|w| match w.trim_end_matches(['.', '-']) {
                "left" => w.replace("left", "right"),
                "right" => w.replace("right", "left"),
                _ => w.into(),
            })
            .collect();
        let there =
            to.strip_suffix('*').map_or(faces.iter().any(|f| f.name == to), |begin| faces.iter().any(|f| f.name.starts_with(begin)));
        if there { to } else { n.to_string() }
    };
    let rename = |list: Option<&mut Item>| {
        for v in list.and_then(|l| l.as_array_mut()).into_iter().flat_map(|l| l.iter_mut()) {
            if let Some(n) = v.as_str().map(&swapped) {
                let decor = v.decor().clone();
                *v = n.into();
                *v.decor_mut() = decor;
            }
        }
    };
    rename(t.get_mut("shows"));
    let filters = t.get_mut("filters").and_then(|f| f.as_array_mut());
    for f in filters.into_iter().flat_map(|f| f.iter_mut()).filter_map(|f| f.as_inline_table_mut()) {
        for v in f.get_mut("faces").and_then(|l| l.as_array_mut()).into_iter().flat_map(|l| l.iter_mut()) {
            if let Some(n) = v.as_str().map(&swapped) {
                *v = n.into();
            }
        }
    }
    // On the other face everything is as in a mirror. In the file it is where it was.
    let anchors = t.get_mut("anchors").and_then(|f| f.as_array_mut());
    for l in anchors.into_iter().flat_map(|f| f.iter_mut()).filter_map(|f| f.as_inline_table_mut()) {
        let Some(old) = l.get("face").and_then(|n| n.as_str()).map(String::from) else { continue };
        let new = swapped(&old);
        l.insert("face", new.as_str().into());
        let [a, b] = [&old, &new].map(|n| faces.iter().find(|f| f.name == **n));
        // Left and right on the model need not be so on the texture: on a lid they may be up and down.
        let mirrored = |on: Vec2| {
            let over = vec2(1.0 - on.x, on.y);
            let (Some(a), Some(b)) = (a, b) else { return over };
            let place = a.at(on * a.size) * vec3(-1.0, 1.0, 1.0);
            let far = |p: Vec2| b.at(p * b.size).distance(place);
            // The first one, unless another is clearly nearer.
            let others = [vec2(on.x, 1.0 - on.y), on, 1.0 - on];
            others.into_iter().fold(over, |best, p| if far(p) < far(best) - 1e-3 * b.size.max_element() { p } else { best })
        };
        let change = |p: &mut Array| {
            let number = |v: &Value| v.as_float().or(v.as_integer().map(|n| n as f64));
            let (Some(x), Some(y)) = (p.get(0).and_then(number), p.get(1).and_then(number)) else { return };
            let new = mirrored(vec2(x as f32, y as f32));
            for (i, (old, new)) in [(x, new.x), (y, new.y)].into_iter().enumerate() {
                let new = (f64::from(new) * 1e4).round() / 1e4;
                if let Some(v) = p.get_mut(i).filter(|_| (new - old).abs() > 5e-5) {
                    let decor = v.decor().clone();
                    *v = if new == new.trunc() { (new as i64).into() } else { new.into() };
                    *v.decor_mut() = decor;
                }
            }
        };
        let Some(on) = l.get_mut("on").and_then(|o| o.as_array_mut()) else { continue };
        if on.iter().all(|v| v.is_array()) {
            on.iter_mut().filter_map(|p| p.as_array_mut()).for_each(change);
        } else {
            change(on);
        }
    }
    let p = t.get_mut("projection").ok_or("the picture has no projection")?;
    ["middle", "origin"].into_iter().for_each(|k| change(p.get_mut(k).and_then(|v| v.get_mut(0)), over));
    match p.get("kind").and_then(|k| k.as_str()) {
        // Laid on the face itself it is only turned over.
        Some("flat" | "steps" | "face") => {}
        Some("plane") => {
            change(p.get_mut("at").and_then(|v| v.get_mut(0)), minus);
            ["turn", "roll"].into_iter().for_each(|k| change(p.get_mut(k), minus));
        }
        Some("camera") => ["eye", "to"].into_iter().for_each(|k| change(p.get_mut(k).and_then(|v| v.get_mut(0)), minus)),
        Some("level") => {
            change(p.get_mut("eye").and_then(|v| v.get_mut(0)), minus);
            change(p.get_mut("from"), minus);
        }
        // Of the ways along each axis: x itself is turned round, and so is what is to the right in the picture.
        Some("linear") => {
            for (k, n) in [("x", 1), ("y", 0), ("z", 0)] {
                change(p.get_mut(k).and_then(|v| v.get_mut(n)), minus);
            }
        }
        Some("fold") => return Err("a fold has no other side; make another one, around the edge there".into()),
        _ => return Err("by its corners a picture cannot be attached to the other side; make a plain copy and give its places".into()),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "\
# A model.
name = \"m\"

[[picture]]
file = \"a.png\" # the best one
at = [0, 0.5, -1]
filters = [
    # first of all
    { kind = \"mirror\" },
    { kind = \"gain\", color = [1, 1, 1] },
]

[[picture]]
file = \"b.png\"
";

    #[test]
    fn a_number_changes_and_nothing_else() {
        let mut d = Document::new(TEXT).unwrap();
        d.set_number(&path!["picture", 0, "at", 1], 0.300_000_01).unwrap();
        assert_eq!(d.text(), TEXT.replace("0.5, -1", "0.3, -1"));
        d.set_number(&path!["picture", 0, "filters", 1, "color", 2], 2.0).unwrap();
        assert_eq!(d.text(), TEXT.replace("0.5, -1", "0.3, -1").replace("[1, 1, 1]", "[1, 1, 2]"));
        assert!(d.set_number(&path!["picture", 7, "at", 1], 1.0).is_err());
    }

    #[test]
    fn filters_come_go_and_change_places() {
        let mut d = Document::new(TEXT).unwrap();
        assert_eq!(d.add_filter(0, "{ kind = \"gamma\", value = 1.2 }").unwrap(), 2);
        let longer = TEXT.replace("[1, 1, 1] },\n", "[1, 1, 1] },\n    { kind = \"gamma\", value = 1.2 },\n");
        assert_eq!(d.text(), longer);
        d.remove_filter(0, 2).unwrap();
        assert_eq!(d.text(), TEXT);
        d.swap_filters(0, 0).unwrap();
        assert!(
            d.text().contains("# first of all\n    { kind = \"gain\", color = [1, 1, 1] },\n    { kind = \"mirror\" },\n"),
            "{}",
            d.text()
        );
        d.swap_filters(0, 0).unwrap();
        assert_eq!(d.text(), TEXT);
        // The first one of a picture that had none.
        d.add_filter(1, "{ kind = \"mirror\" }").unwrap();
        assert!(d.text().ends_with("file = \"b.png\"\nfilters = [\n    { kind = \"mirror\" },\n]\n"), "{}", d.text());
        assert!(d.swap_filters(1, 0).is_err() && d.remove_filter(1, 1).is_err());
        d.put(&path!["picture", 1, "filters", 0], "off", true).unwrap();
        assert!(d.text().contains("off = true"));
    }

    #[test]
    fn a_line_loses_its_corners_one_by_one() {
        let mut d = Document::new(TEXT).unwrap();
        d.add_anchor(1, r#"{ face = "f", on = [0, 1], at = [5, 6] }"#).unwrap();
        d.add_anchor(1, r#"{ face = "f", on = [[0, 0], [1, 0], [1, 1]], at = [[1, 1], [2, 2], [3, 3]] }"#).unwrap();
        assert!(d.remove_anchor_end(1, 1, 3).is_err());
        d.remove_anchor_end(1, 1, 0).unwrap();
        assert!(d.text().contains(r#"on = [[1, 0], [1, 1]], at = [[2, 2], [3, 3]] }"#), "{}", d.text());
        d.remove_anchor_end(1, 1, 0).unwrap();
        assert!(d.text().contains("[5, 6]") && !d.text().contains("[3, 3]"), "{}", d.text());
        d.remove_anchor_end(1, 0, 0).unwrap();
        assert!(!d.text().contains("face = "), "{}", d.text());
    }

    #[test]
    fn a_picture_is_copied_with_all_that_is_said_of_it() {
        let text = format!("{TEXT}\n[[face]]\nname = \"f\"\nfrom = [\"b\", \"a\"]\n");
        let mut d = Document::new(&text).unwrap();
        assert_eq!(d.duplicate(0, None).unwrap(), 1);
        let copy =
            "\n[[picture]]\nname = \"a-copy\"\nfile = \"a.png\" # the best one\nat = [0, 0.5, -1]\nfilters = [\n    # first of all\n";
        assert!(d.text().contains(copy), "{}", d.text());
        assert!(d.text().contains("from = [\"b\", \"a\", \"a-copy\"]"), "{}", d.text());
        let order: Vec<usize> = ["file = \"a.png\"", "a-copy", "file = \"b.png\"", "[[face]]"].map(|t| d.text().find(t).unwrap()).into();
        assert!(order.is_sorted(), "right after it: {}", d.text());
        d.duplicate(0, None).unwrap();
        assert!(d.text().contains("name = \"a-copy-2\""));
        d.remove_picture(1).unwrap();
        d.remove_picture(1).unwrap();
        assert_eq!(d.text(), text);
    }

    #[test]
    fn pictures_and_wishes_are_added_at_the_end() {
        let mut d = Document::new(TEXT).unwrap();
        assert_eq!(d.add_picture("name = \"dark\"\nweight = 0\n").unwrap(), 2);
        assert_eq!(d.text(), format!("{TEXT}\n[[picture]]\nname = \"dark\"\nweight = 0\n"));
        d.remove_picture(2).unwrap();
        d.put_face("back", "same", Some("front".into())).unwrap();
        assert_eq!(d.text(), format!("{TEXT}\n[[face]]\nname = \"back\"\nsame = \"front\"\n"));
        d.put_face("back", "same", Some("left".into())).unwrap();
        assert!(d.text().ends_with("same = \"left\"\n"));
        d.put_face("back", "same", None).unwrap();
        assert_eq!(d.text(), TEXT);
    }

    #[test]
    fn parts_of_a_copy_stay_with_it() {
        // Written as tables of their own.
        let mut d = Document::new("[[picture]]\nfile = \"a.png\"\n[picture.projection]\nkind = \"flat\"\npixels = 1\n").unwrap();
        d.duplicate(0, None).unwrap();
        let order: Vec<_> = d.text().lines().filter(|l| l.starts_with('[')).map(String::from).collect();
        assert_eq!(order, ["[[picture]]", "[picture.projection]", "[[picture]]", "[picture.projection]"], "{}", d.text());
    }

    #[test]
    fn a_model_can_begin_with_nothing() {
        let mut d = Document::new("").unwrap();
        d.add_part("name = \"box\"\nshape = { kind = \"block\", size = [1, 1, 1] }\n").unwrap();
        d.add_picture("file = \"a.png\"\n").unwrap();
        d.put(&[], "tall", 1.2).unwrap();
        d.add_part("name = \"lid\"\n").unwrap();
        let headings: Vec<_> = d.text().lines().filter(|l| l.starts_with('[') || l.starts_with("tall")).map(String::from).collect();
        assert_eq!(headings[0], "tall = 1.2", "{}", d.text());
        assert_eq!(headings.iter().filter(|h| *h == "[[part]]").count(), 2);
        assert!(toml::from_str::<toml::Table>(&d.text()).is_ok_and(|t| t["part"].as_array().unwrap().len() == 2), "{}", d.text());
        d.remove_part(1).unwrap();
        assert!(!d.text().contains("lid"));
    }
}
