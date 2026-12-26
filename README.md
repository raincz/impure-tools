# impure-tools

Old games drew their worlds as pictures in a fixed perspective: walls seen aslant, floors as trapezoids, a roof from two distances. Put on a real 3D shape as they are, such pictures warp, blur or show their perspective twice.

This project turns them into what a renderer needs. You give a **shape** and **pictures** of it, each with the perspective it was drawn in. You get the **textures** of the shape's faces, or an **impure**.

*Impure*, for imposter-texture: something that counts as one surface but is shown by different pictures depending on where one stands, or by several flat pictures one behind the other. For things that have no clear shape, such as woods or ragged rock.

It knows no game. Any game's converter can use it, for faux 3D as well as for isometric art.

## Using it

A file that does not exist yet begins a new model. Try a sample first, `cottage.toml` with one model, `grass.toml` and `floor.toml` with others from other sides: `cargo run --release -p impure-edit -- samples/cottage.toml`

    cargo run --release -p impure-edit -- MODEL.toml       # look at a model and change it
    cargo run --release -p impure-cli -- show MODEL.toml   # what each picture gives to each face
    cargo run --release -p impure-cli -- export MODEL.toml OUT   # the finished thing, for a game

Once built, the editor is `impurer` and the command line `impure`. The command line can also draw a model back through its pictures (`redraw`), find a number of the shape that fits best (`vary`) and take what was painted by hand out of an exported texture (`patch`). Pictures are found from where the model is.

- [samples/shapes](samples/shapes): shapes to copy into a model.
- As a library, `impure` in [crates/impure](crates/impure): `Impure::parse` with a function that gives the pictures, then `export::resolve`. Vectors are those of `impure::glam`.
- [docs/format.md](docs/format.md): the file that describes a model.
- [docs/agents.md](docs/agents.md): the same without a window, by commands: for scripts and agents.
- [CHANGELOG.md](CHANGELOG.md): versions, and what they changed.
- [docs/design.md](docs/design.md): the idea, how it works, what comes next.
- [docs/shapes.md](docs/shapes.md): shapes and cut-outs that old pictures show, and ways to make them solid.
- [docs/lessons.md](docs/lessons.md): what went wrong on the way, and the rules that came out of it.

## State

Shapes with flat faces work, from the model file to textures, with an editor in which values can be changed and what is drawn in the wrong place dragged to the right one. A file is an impure: one model, or several that are [wired together](docs/format.md#several-models-in-one), to show others from other sides. `relief`, `solid` and `imposter` are pieces from earlier work, to be built upon.

    cargo test

## Game art

None in this repository, ever: it belongs to those who made it.

- Whatever is from a game stays on your own computer, in `private/`, which git ignores: pictures, and also models and notes made from them. Files, documentation and commit messages here do not refer to it.
- Samples are made by our own code: [tests/samples.rs](crates/impure/tests/samples.rs) paints them, and fails if any other file that is no text is about to get in.
