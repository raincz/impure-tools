# The model file

One TOML file says everything about a model: its shape, its pictures, how each was projected, and what to do about gaps. The viewer, the command line and the library all read the same file. [samples/cottage.toml](../samples/cottage.toml) is a whole one.

Not settled yet; it will change as more is built with it.

**Space**: x to the right, y up, z towards who looks at the front. A unit is what you like, such as a square of the game's map.
**Pictures**: places are in pixels from the upper left corner. PNG files, looked for in the folder given with `--art`, or else beside the model.

| At the top | |
|---|---|
| `name` | the file's name if left out |
| `tall` | how many times as high as wide a pixel is; 1.2 for 320 x 200 on an old screen |
| `density` | texels to a unit, across. Left out, each face is as fine as the finest picture of it |
| `pick` | `{ margin = 0.25, patch = 0.05, least = 0.05 }`, see [picking](design.md#picking) |

## `[[part]]`: the shape

`name`, `at = [x, y, z]`, `turn` (degrees around the upright axis) and `shape`:

| `kind` | Sizes | Faces |
|---|---|---|
| `plane` | `size = [w, h]`, `facing` = front, right, back, left, up or down; around its middle | named like the side; `top`, `bottom` for up, down |
| `block` | `size = [w, h, d]`, around the middle of its foot | `front` `right` `back` `left` `top` `bottom` |
| `gable` | `size = [w, d]`, `eaves`, `ridge` (heights) | `front` `back`, slopes `left` `right`, `left-side` `right-side` below the eaves |
| `cross-gable` | `size`, `eaves`, `ridge` | `front` and so on, and for each side `front-roof-left` `front-roof-right` |
| `arch` | `size = [w, h]` of the wall, `depth`, `opening = [w, h]`, `rise` = how much of that height is curved, `steps` = pieces of the curve (16). Around the middle of its front's foot; it goes back from z = 0 | `front` `back` `left` `right` `top`, and `lining`: the inside of the opening as one sheet, from the left foot over to the right one, its upper edge at the front |
| `faces` | `faces = [{ name, corners = [[x, y, z], ...] }]` | as named |

Faces are flat, except linings, which are bent like a sheet of paper. They may have corners that go inwards, but no holes yet. Corners go counter-clockwise as seen from outside. A face is called `part.face`, or only `face` if the part has no name.

**How textures lie**, which a game has to know: upright, as seen from outside. On what lies flat the upper end is the far one (-z), on a ceiling the near one. `model.json` has the texture coordinates of every corner.

## `[[picture]]`

| | |
|---|---|
| `file`, `name` | the name is the file's without its ending if left out |
| `projection` | below |
| `turn`, `at` | where the model stands in this picture: first turned, then moved. One picture from each side is one projection with four values of `turn` |
| `window` | `[left, top, right, bottom]`: what there is of it. Beyond, nothing is known |
| `piece` | true: a piece cut out by itself. Where it is see-through it says nothing; otherwise, that nothing is there |
| `shows` | only these faces, such as `["wall.*"]` |
| `never` | rectangles that must not be used |
| `mirror` | the picture is mirrored, and is turned back first |
| `gain` | `[r, g, b]`: colours times this. `tone` in the viewer and in `impure show` says which values make it equal to the first picture |
| `align` | where what is drawn does not lie where it belongs: see [below](#two-pictures-that-do-not-agree) |
| `weight` | its density counts so many times |
| `off` | as if it were not there |

Projections:

| `kind` | |
|---|---|
| `flat` | `pixels` to a unit, `origin` = place of the model's origin, `from` = front, above or below |
| `steps` | `sizes` = pixels to a unit, 0, 1, 2... units away, with `factor` for what comes after them; `middle` = vanishing point, `eye` = height of the horizon. z = 0 is where the first size holds. `between` = geometric (by the same factor all the way) or perspective; art may well shrink by a factor from step to step and still be drawn in true perspective within one. For dungeon crawlers |
| `linear` | place = `origin` + x * `x` + y * `y` + z * `z`. For isometric art |
| `camera` | `eye`, `to`, `focal` (pixels to a unit at distance 1), `middle`. A true perspective |
| `corners` | `face` and `places` = where its four corners are, in their order. For whatever follows no law |

## `[[face]]`: wishes

`name` (may end in `*`), and any of `density`, `base` (the picture to begin with), `from` (only these pictures), `fill`: a list of ways, one after the other, to fill what no picture shows: `"nearest"`, `{ step = [dx, dy] }` (as so many texels further that way). Without it gaps stay open.

## `[[patch]]`: by hand

`face`, `file`, `made_for`. Laid on top of everything else, last. It is as large as the texture; see-through pixels change nothing, those with an opacity of 1 of 255 make a hole. `made_for` stands for the face and the size of its texture: if either changes, the patch is left out with a warning, instead of landing in the wrong place.

To make one, export, paint in the texture, and let the tool take out what you changed:

    impure export MODEL out
    impure patch MODEL wall.front out/wall.front.png patches/wall.front.png

## Two common cases

**Only one side of a lining is drawn**, as one sees when walking past an opening. If you know that the thing is even, give the same `file` a second time, with a `name` of its own, `mirror = true`, and `turn` and `at` for the opposite side. `middle` and `window` are then places in the picture as turned over. The tool never assumes that anything is even.

### Two pictures that do not agree

Two pictures of one thing may have the same stones in different sizes. Where faces from both meet, the joints then do not go on around the corner. Say where they belong, for the picture that is to give way:

    align = [{ face = "lining", along = "right", pairs = [[0.37, 0.35], [0.42, 0.38]] }]

Each pair: where this picture has something on the face, and where it belongs, from 0 to 1, along `right` or `down`. Between two pairs it is stretched evenly; the ends stay in place unless said otherwise. To find the numbers, turn on *Neighbours* in the viewer: around each texture it shows what lies beyond its edges, folded flat. Point at a joint on one side of the edge and at the same one on the other; the place is in the line at the foot of the window. `impure unfold MODEL FACE OUT.png` gives the same as a picture.

**A front folded around its edge**, so that the side shows the same stones. For a side that looks to the right (+x), with the front at `x = X`: the same picture again, with `mirror = true`, `shows` for that side only, and a sheared projection: `{ kind = "linear", origin = [W - ox, oy], x = [-p, 0], y = [0, -p / tall], z = [-k, 0] }`, where W is how wide the picture is, `ox`, `oy` and `p` are the front's origin and pixels, and `k` how many pixels of the front go to a unit of depth. It has to be mirrored, as a fold turns the picture over. This should become simpler.

## What comes out

`impure export` writes for each face `NAME.png`, `NAME.source.png` (0 open, 1 and up the pictures in the order of `model.json`, 253 filled, 254 by hand, 255 not on the face), `NAME.density.png` (100 is one pixel to a texel), and `model.json` with all numbers. `--mesh` adds `model.obj`.
