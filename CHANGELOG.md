# Changes

The version is that of all three crates together. Before 1.0 the second number goes up when something has to be changed in what uses the library, the third one otherwise. The [format of the files](docs/format.md) has a number of its own, which changes far more rarely; `impure --version` tells both.

## Not released yet

- **What fades is blended**, in the editor and in `look`: the models that take turns are mixed by how much of each is there, 100 % together, and nothing behind them shines through. Until now each texel was of one or the other. For who draws with the library: `Scene::blend` and `object::mixed`.

- **`straighten` into a projection**: `angle`, `eye`, `aside` and `focal`, for pixels that are square on the screen and not on the face. For flat floors in games that move by squares. See [format.md](docs/format.md#into-a-projection), and [agents.md](docs/agents.md#flat-floors-in-perspective) for how to make a floor with it.
- **A picture from another model** of the same file: `model = "tile"` in place of `file`. A tile is cut out once and laid many times, also mirrored; nobody sees it by itself, and how large the pixels of the art are on it stays known. See [format.md](docs/format.md#pictures-from-another-model). For who draws or changes models one by one: `object::Cutouts`, `Picture::cutout` and `Picture::made`.
- **One eye for a whole model**: an `eye` of three numbers is a place in the model. All its floors and ceilings are straightened as seen from there, and a pixel that lies across the edge of two squares has one colour on both. See [format.md](docs/format.md#one-eye-for-a-whole-model). In the library it is `Straighten::eye_at`. `judge` calls no face thin any more that is straightened into a projection.
- **What is there during a step**: a `[[show]]` with `step = "ahead"`, or any other word, is there only while one moves on, and says how the same model lies for the next spot; `during` says when it comes, and `late` of a model which of its faces have a time of their own. See [format.md](docs/format.md#during-a-step). For games: `Movement`, `Scene::much_during`, `Scene::blend_during` and `Impure::scene_mirrored`; as plain numbers `object::comes`, `Scene::places` and `Model::late`. `show` and `export` name the words, and say if entries of one do not agree about `mirror`; `look` has `--step ahead=0.4`. `Show` has two more fields, and `Show::much` is 0 for what is only there during a step.
- **Walking in the editor**: *Walk*, on the page *Impure* of a file with movements. One stands on a floor without end, steps and turns with the keys, holds any moment of that, and looks at it from anywhere. See [format.md](docs/format.md#during-a-step). For games: `Scene::endless`, `Scene::pictures` and `object::ways`. `impurer --shot` has `--key`.
- **All places of a view at once**: `Straighten::places` and `export::resolve_each`, and `--places 3x2` on the command line. What does not depend on the place is done only once.
- **`keep` for a picture**: a joint that gets thinner than a pixel in a projection gets fainter, but is never gone.
- `tone` compares with the art, and no longer with a picture that is made up. `Impure` and `Model` can be cloned.
- **`drawn` for each exported texture**: how many texels a pixel of the art takes up, across and down, so that a renderer knows which faces to straighten while drawing. Revision 4: all is baked anew.
- With an `eye`, `size` is what it is without: how many times as fine as the art the outcome is. 2 is a good start.
- **`fade` and `grain` for `pick`**: where two pictures meet on a face they may go over into each other, and the coarser one may get the fine detail of the other.
- Models with large textures and many pictures are worked out in half the time or less, with the same outcome. Floors that one eye sees take about a third of the work they took after that, again the same to the byte. The editor leaves out models that nothing shows.

## 0.1.1, format 1, revision 3

- **`straighten` can do isometric tiles**: `tall` for texels that are not square on the face. See [format.md](docs/format.md#tiles-with-teeth).
- **`overhang` for a face**: texels are not cut at its edge, but stand out over it as the art does, so that tiles fit into each other like teeth. With `straighten` or without.
- **`each` for `straighten`**: every pixel of the art gets one texel, none twice and none lost, such as on tiles turned by a quarter.

## 0.1.0, format 1, revision 3

The first version.

- **A file is an impure**: one model or several, and what is seen from where, how large and how it stands. Animations that play in step.
- **A model has geometry of its own**: points, polygons and their places on the texture. Shapes to begin with are in `samples/shapes`; they can be stretched along any direction. Faces are flat, or bent one way; stacks of sheets for what has no surface.
- **Pictures** with the projection they were drawn in: floating planes, true cameras, level ones, steps as in dungeon crawlers, isometric, straight onto a face, or folded around an edge. Frames, filters, and what two pictures have in common taken out.
- **Found from anchors**: where a picture was drawn from, in which kind of projection, and how large the shape is.
- **Textures** out of these: from each place the picture that shows it best, never a mixture, filled and painted over where one says so. If asked in square pixels, all alike.
- **Baked** into a finished impure, in memory or as files, with notes about what may be a mistake. `export::REVISION` goes up whenever something would be baked differently.
- An editor, `impurer`, a command line that does the same without a window, `impure`, and the library both are made of.

**Will go in a later version:** the built-in kinds of shapes, `plane`, `block`, `gable`, `cross-gable`, `arch` and `sheets`. Models that use one are told so, and `impure own FILE` writes them as geometry.
