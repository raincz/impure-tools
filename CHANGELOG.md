# Changes

The version is that of all three crates together. Before 1.0 the second number goes up when something has to be changed in what uses the library, the third one otherwise. The [format of the files](docs/format.md) has a number of its own, which changes far more rarely; `impure --version` tells both.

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
