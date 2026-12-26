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
    impure = { git = "https://github.com/raincz/impure-tools", tag = "v0.1.1" }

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

## Game art

None in this repository, ever: it belongs to those who made it.

- Whatever is from a game stays on your own computer, in `private/`, which git ignores: pictures, and also models and notes made from them. Files, documentation and commit messages here do not refer to it.
- Samples are made by our own code: [tests/samples.rs](crates/impure/tests/samples.rs) paints them, and fails if any other file that is no text is about to get in.

## Licence

[GPL-3.0-or-later](LICENSE).
