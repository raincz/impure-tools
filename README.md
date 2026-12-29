# impure-tools

A toolkit and library for reprojecting textures and assembling them into composite objects: *impures* (imposter textures). Its purpose is the declarative construction of complex 3D geometry from the flat textures of vintage games, which used drawn perspective and isometric projection in place of native 3D, and whose textures are therefore difficult to bring into a 3D world. It supports many kinds of assemblies: stitching images together, projecting them onto 3D shapes, and slicing them into proper faces that game remakes can use for a more natural look.

An impure combines flat input textures into a set of surfaces assembled around a 3D model. Which of them are shown can change with the viewing angle. For things without a clear shape, such as woods, foliage or ragged rock, it can also be a stack of flat layers, which gives depth to what used to be a single flat picture.

It is game-agnostic. The library is written in Rust, and the tooling supports modelling both in a UI and on the command line, including agentic workflows. The source of an impure is a file in a [documented format](docs/format.md). It is fully declarative: it describes the geometry, the pictures, and the transformations needed to produce the output faces. The result is exported as plain images together with the geometry to place them on, usable by any software. The UI creates, edits and previews these files; exporting is done on the command line or by the library.

**Disclaimer**: built with heavy use of AI.

## Using it

A file that does not exist yet begins a new model. Try a sample first, `cottage.toml` with one model, `grass.toml` and `floor.toml` with others from other sides: `cargo run --release -p impure-edit -- samples/cottage.toml`

    cargo run --release -p impure-edit -- MODEL.toml       # look at a model and change it
    cargo run --release -p impure-cli -- show MODEL.toml   # what each picture gives to each face
    cargo run --release -p impure-cli -- export MODEL.toml OUT   # the finished thing, for a game

Once built, the editor is `impurer` and the command line `impure`. The command line can also draw a model back through its pictures (`redraw`), find a number of the shape that fits best (`vary`) and take what was painted by hand out of an exported texture (`patch`). Pictures are found from where the model is.

- [samples/shapes](samples/shapes): shapes to copy into a model.
- [docs/format.md](docs/format.md): the file that describes a model.
- [docs/agents.md](docs/agents.md): the same without a window, by commands: for scripts and agents.
- [CHANGELOG.md](CHANGELOG.md): versions, and what they changed.
- [docs/design.md](docs/design.md): the idea, how it works, what comes next.
- [docs/shapes.md](docs/shapes.md): shapes and cut-outs that old pictures show, and ways to make them solid.
- [docs/lessons.md](docs/lessons.md): what went wrong on the way, and the rules that came out of it.

## As a library

    [dependencies]
    impure = { git = "https://github.com/raincz/impure-tools", tag = "v0.2.0" }

A game's converter gives it a model and a function that finds pictures by the names in it, and gets back faces with finished textures:

    let model = Impure::parse(&text, "door.toml".as_ref(), |path| my_picture(path))?;
    let done = impure::export::resolve(&model)?;
    for note in &done.notes { println!("{note}"); }
    for m in &done.impure.models {
        for (n, face) in m.faces.iter().enumerate() {
            let picture = m.picture_of(n);   // its texture; face.at(), face.triangles and face.outline() say where it is
        }
    }

More about that is in [docs/format.md](docs/format.md#what-comes-out). Vectors are those of `impure::glam`. Keep `impure::export::REVISION` with what you bake, and bake again when it is another. Only the library is built for this, not the editor. It needs Rust 1.96.

## State

In use for several games, and still young: before 1.0 the library may change with every second number of its version, see [CHANGELOG.md](CHANGELOG.md). The [format of the files](docs/format.md) has a number of its own. Files of an older format will still be read, or there will be a way to bring them over.

What cannot be done yet: faces with holes, surfaces that are bent in two ways, and shapes straight from other 3D programs. The form in which geometry is written is ready for them.

    cargo test

## Examples

### Isometric texture reprojection

Classic isometric art shows the ground 2:1, twice as wide as high. Laid onto a flat floor as it is, each square pixel becomes twice as deep as it is wide. That does not show from where it was drawn, but it does as soon as the view turns: after 45 degrees each pixel is a slanted 2:1 bar, and after 90 degrees a thin strip, four times as wide as high. While technically the most correct, it looks distinctly uncanny and "stretched".

The library can make a second tile for the view turned by 90 degrees. It resamples the pixels, each of them used exactly once, into a tile of the same size that still fits the original grid exactly. It shows the same thing, but looks as natural as the original:

| As drawn | Turned by 90 degrees, stretched | Turned by 90 degrees, resampled |
|---|---|---|
| ![The tile as it was drawn](docs/media/floor-0deg.png) | ![The same tile turned, each pixel a thin strip](docs/media/floor-90deg-naive.png) | ![The tile the library makes for that view, its pixels square](docs/media/floor-90deg.png) |

In a smooth rotation one tile takes over from the other halfway, at 45 degrees, so pixels never get more stretched than 2:1. The moment they change would be visible as a blip, which blending the two around it (`fade`) hides.

| The original tile alone, stretched | Both tiles, blended where they change |
|---|---|
| ![A floor turning, its pixels stretched to strips and back](docs/media/floor-naive.webp) | ![The same floor turning, its pixels keeping their shape](docs/media/floor-impure.webp) |

How to do it is in [docs/format.md](docs/format.md#tiles-with-teeth).

### 3D projection mapping

Classic games are full of flat, pre-drawn art of low resolution, in all kinds of faked perspective. An object is usually there as several such pictures, one for each direction it can be seen from. The library and its editor put the solid object back together from these: each picture is projected onto a mesh the way it was once drawn, and every place on the surface takes its pixels from the picture that shows it most densely. That keeps as much as possible of what was drawn.

On the left is one of the original pictures with the outline of the mesh laid over it, on the right the finished object from a side nobody ever drew:

A chest from four pictures, one for each side:

![A treasure chest: its picture from the front, and the solid chest from an angle](docs/media/chest.png)

A table from a single one, which also does for the two sides it does not show, as these look the same:

![A wooden table: its isometric picture, and the solid table from lower down](docs/media/ttable.png)

### Depth profile mapped corridors

Any naive 3D conversion of drawn textures runs into the classic problem of depth. Take the front view of the walls, use it as their texture, and the result looks like a painted box viewed from the inside. Trees and forests are the classic instance: they look natural only from the direction they were drawn from, and like a smeared hedge from any other, above all to an observer who moves.

Depth profile mapping is 3D projection mapping with faces that overlap in layers. Each layer captures a cutout of the art, including the profile views, so that what was drawn for every direction is used. The impure describes declaratively how they fit together: the faces, their textures, and what is shown from which angle. With layers that stand where the trees do, the same pictures become a forest with depth, from every side and at every step in between:

![The same forest path three times: as the original draws it, square by square, as pictures on flat walls, and in layers](docs/media/forest-walk.webp)

## Game art

None in this repository, ever, aside from the short fair use demos in `docs/media/`: it belongs to those who made it.

Samples are made by our own code: [tests/samples.rs](crates/impure/tests/samples.rs) paints them, and fails if any other file that is no text is about to get in, except for the demos in `docs/media/`.

## Licence

[GPL-3.0-or-later](LICENSE).
