# Changes

The version is that of all three crates together. Before 1.0 the second number goes up when something has to be changed in what uses the library, the third one otherwise. The [format of the files](docs/format.md) has a number of its own, which changes far more rarely; `impure --version` tells both.

## Not released yet

- Pictures with several frames that take turns in the same place, and animations that say in which order and how fast. In the library `Look` has a new field, `frame`, and `Spec`, `Picture` and `Impure` have some as well.

- `impure export` writes a finished impure, `impure.toml` with its textures, which everything here reads like any other, instead of `impure.json`, `model.json` and pictures of source and density. In the library `export::bake` takes the place of `export` and `object`, and `mesh` takes what was baked.
- Which picture gives what: `margin` in `pick` is now a part of the density there is, and no longer a fixed number that pictures with few lines in depth could never reach. It only decides whether a picture takes over; where, is where both are equally dense.
- `least` in `pick` is measured against the finest picture of the face, no longer in texels: with a high `density` nothing was left on it.
- A large picture laid straight on a face no longer gets one texel too many.
- In the editor `margin` and `patch` can be set, and *Put it in place* finds the perspective of a single flat face if it has one. *From all sides* puts a picture on from the other three as well.
- `fold`, a projection: what lies on a face once more around one of its edges, for sides that nobody drew.
- A fold without an `edge` goes along wherever faces meet, also within an opening and around a curve, and may be of several faces. In the library `Projection::Fold` has an optional `edge`.
- `size` at a `[[show]]`. In the library `Show` has a new field, which whoever places models by themselves has to heed.
- Textures of floors in perspective have about half the rows, as many as their pictures. What is aslant was counted twice. This changes the size of large textures. Which picture gives what no longer depends on the form of a texel.
- Large textures are made on several threads.
- `flood`, a filter: takes out a colour where it hangs together with the outside or with places one says, such as a background, a gap, or a drawn shadow. `scene`, at a picture: it shows more than the model.
- `export::resolve`: the finished thing in memory. `Baked::notes` are data, `Note`, and no longer text, though they can be printed; there are more of them, about what is open or filled and about pictures that give nothing. New: `Model::picture_of`, `Face::frame`, `Impure::scene_with`, `object::much`. `Remap::warnings` have the number of their face.
- On the command line `show` and `judge` say which model they speak of, give better advice about floors, and end quietly when nobody listens.
- *From behind too* in the editor, and `impure sides` on the command line: a picture once more from the other side, or from all four, around the middle of the model. In the library `Document::all_sides` needs to know how many and the faces.
- `impure look ... tiles` shows a face as a tile, and how well its edges meet.
- `Impure::parse` and `load` return a `Trouble`, with a `kind`, whose text is one line. `export::REVISION` says when something would be baked differently.
- A sheet that is no rectangle keeps its outline when it is baked.
- `mesh`, a shape: geometry of the model's own, as points, polygons and their places on the texture. `impure own` and *Make it its own* in the editor write any other shape like that, so that a model no longer depends on it. What is exported is written like that too; older exports are read as before. In the library `Shape::faces` can fail, `Shape::mesh` and `Document::own_shape` are new. The shapes there are can be copied from `samples/shapes`.
- `straighten`, at a model: its finished textures get square texels, all alike, instead of slivers and diamonds; chosen or mixed, as large as the art or larger. *Straight pixels* in the editor. Without it nothing changes. In the library `Texel`, `Model` and `Spec` have a new field.
- Of two pictures that are equally good for a face the first in the file is taken, and no longer whichever the arithmetic favours.
- `stretch`, at a part: its shape longer or shorter along any direction, as often as one likes, before pictures are laid on. In the editor under *Shape*; `fit` can find how much. In the library `Part` has a new field, and `Shape::mesh` takes them.
- **The built-in shapes will go**, from `plane` to `sheets`. Models that use one are told so; `impure own FILE` now does all models of a file. In the library `Remark::BuiltIn` is new, and `Remark` may get more.
- `vary` no longer finds that best where the picture shows nothing, and says so if nothing can tell.
- `--straighten` on the command line, to try it without changing the file. All commands say what they have done, `judge` also if there is nothing to complain about.
- `resolve` returns a `Trouble` as well; `Trouble::message` is without the file, `Remark::is_hole`. `Remark::Open` and `Filled` are said however little it is, `Remark::is_little`. The revision is in `--version` and in what is exported.
- *From a file* in the editor, under *Add shape* and for a new model: copies the shape of any other model into this one. In the library `Document::add_parts_of`.
- `minus`, a filter: what is in one picture and not in another. `hides`, at a picture: sheets that cover what is behind them there. Both are for bars and gates.
- `open`, at a face: what is empty in its main picture stays so. In the library `Source` has a new value for that, `Empty`, and `Picture`, `PictureSpec`, `FaceSpec` and `Wish` have new fields.
- `show` and `judge` say why a picture has nothing for a face it is meant for, such as that it sees it from behind.
- While anchors are set the editor shows in red where they fold the picture over. A line clicked the other way round than on the model is found, by `judge` as well, and can be turned round. In the library `Verdict` has a new field, `turned`.
- `faces` may say `up` and `sheet`. There may be more than 200 pictures in a model.

## 0.1.0, format 1

The first version with a number.

- A file is an impure: one model or several, and what is seen from where.
- Models: shapes with flat and bent faces, sheets; pictures with projections, filters and anchors; textures out of these.
- Found from anchors: where a picture was drawn from, and in which kind of projection.
- An editor, `impurer`, a command line that does the same without a window, `impure`, and the library both are made of.
