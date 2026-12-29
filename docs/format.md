# The file

One TOML file says everything about one object, an **impure**: the models it is made of and which of them is seen from where; and of each model its shape, its pictures, how each was projected, and what to do about gaps. The editor, the command line and the library all read the same file. The editor also writes it, and leaves comments and everything it did not change as they were. [samples/cottage.toml](../samples/cottage.toml) is a whole one.

**Its format is number 1**, which every file says at its top. The number goes up only when files as they are would be read wrongly or not at all, and then the older ones are still told apart. What is merely added leaves it. If it ever does go up, older files are still read, or there is a way to bring them over. A file of a later format is refused, with the advice to get a newer version. The library has a [version](../CHANGELOG.md) of its own.

Very often there is one model, and nothing to say about where it is seen from:

    format = 1
    name = "cottage"

    [[model]]
    name = "cottage"

    [[model.part]]
    shape = { kind = "block", size = [1, 0.7, 1] }

    [[model.picture]]
    file = "cottage-near.png"
    projection = { kind = "flat", pixels = 80, origin = [80, 100] }

Each `[[model.part]]`, `[[model.picture]]` and so on belongs to the `[[model]]` above it. With several models `[[show]]` says [which is seen from where](#several-models-in-one).

A new model: give the editor the name of a file that does not exist yet, and choose a shape. *From a file* copies that of any other model into this one, such as [one to copy](#geometry-of-its-own); a TOML file dropped on the window does the same. *Add picture* takes one or several from any folder, beginning where the model is, or drop files on the window; it then floats beside the model, before the side you look at, and is drawn from there onto all it meets. More shapes are under *Shape*. A picture is taken out again with the x beside it, and its file stays. Nothing is written before it is saved.

**Changing a filter.** Click it in the list. Its picture is then shown large beside the model, all other filters as they are, with what this one has to pull at. *Back* or Esc leads to the whole model again.

**Moving a picture.** The chosen picture is shown floating, with thin lines from it to where its pixels land. Yellow slides it, orange pushes it nearer or pulls it away, green turns it around the model and tilts it, blue turns it in itself, pink makes it larger. Right angles and halves of them catch. Above the model are buttons for the six sides, and to put it where you look from. A picture that is projected in another way can be made to float with *Let it float*. This is the way for art without perspective; where a game draws in perspective, one of the other projections fits better, found by [anchors](#anchors).

A picture is never tied to a face. It lands on what is before it, unless `shows` says which faces it may be on.

**Space**: x to the right, y up, z towards who looks at the front. A unit is what you like, such as a square of the game's map.
**Pictures**: places are in pixels from the upper left corner. PNG files; a path begins where the model is, such as `../art/wall.png`. If they were moved, `--art FOLDER` says where paths begin instead.

| At the top | |
|---|---|
| `format` | 1; has to be there |
| `name` | the file's name if left out |
| `tall` | how many times as high as wide a pixel is, for all models; 1.2 for 320 x 200 on an old screen |
| `resolved` | true: it is [finished](#what-comes-out). Written by `impure export`, not by hand |

| `[[model]]` | |
|---|---|
| `name` | has to be there: a folder is called like it when it is exported |
| `tall` | if it is another one for this model |
| `density` | texels to a unit, across; down there are as many divided by `tall`, so that each is square on such a screen. Left out, each face has as many as it takes, across and down, to keep every pixel of the pictures it is made of |
| `straighten` | all pixels square and alike: [below](#straight-pixels) |
| `pick` | `{ margin = 0.25, patch = 0.05, least = 0.05, fade = 0, grain = 0 }`: when one picture takes over from another, and [how](#where-two-pictures-meet). `margin`: it must be so much finer, here a quarter; 0 is always the finest, with a seam wherever that changes. `patch`: on such a part of the face at least, in one piece. `least`: where a picture has less than this part of the pixels to a unit that the finest one of the face has, it counts as not there, however fine the texture is; 0 leaves nothing out. In the editor the first two are above the textures, where several pictures show the chosen face. See [picking](design.md#picking) |
| `late` | `{ faces = ["0.*"], during = [0.6, 0.95] }`: faces that come at a time of their own [during a step](#during-a-step). Names may end in `*` |

### Where two pictures meet

    pick = { fade = 0.07, grain = 1 }

Usually one picture ends where the next begins, and each texel is of one of them. On a flat surface without joints to hide it that may be seen as a line. Both of these make up colours that nobody drew, so they are only done if a file asks for it:

- **`fade`**: the pictures go over into each other, so wide, in units of space, and as far as both show the place. It costs detail, as two patterns lie over each other there. Keep it narrow.
- **`grain`**: the coarser one gets the fine detail of the finer one beside it, so much of what it lacks: 1 is all of it. Its own pattern and brightness stay. The nearer both are in how fine they are, the less there is of it.

A picture with another `weight` than its neighbour is meant to end where it ends, and has no part in it. Nor has one with several frames.

### Straight pixels

    straighten = { size = 1, fine = 4, mix = false }

What was drawn squashed or aslant lies on its face as slivers and diamonds, each of another form, and that looks wrong even if every one is in its place. This lays each finished texture out anew: **square texels, all alike, and about as many as the art has pixels there.** On the model they may well be seen aslant, but that is as one expects. It is said of a `[[model]]`; `{}` is enough. In the editor it is *Straight pixels*, above the textures.

| | |
|---|---|
| `size` | so many times as large as the art the texture gets, across and down; 1. With 2 fewer pixels are lost, and it takes four times the room |
| `fine` | supersampling: so many times as fine as the art the face is looked at first; 4. With `size = 2` that leaves 2 x 2 places for each texel. 1: only what is at its middle |
| `mix` | false: each takes one of the colours it covers, the one there is most of, or a thin line that would be gone otherwise. No colour is made up. true: their mean, which is smoother |
| `each` | false: each texel looks at the art under it, and takes what is most of it. So a pixel may be there twice, and another one not at all. true: the other way round, each pixel of the art is dealt out to one texel, whatever its colour, [none twice and none lost](#tiles-with-teeth) as long as there are as many texels. Those that are left over are decided as with false. Of no use with `mix` |
| `tall` | a texel is so many times as high as wide on the face, instead of the model's `tall`; [for tiles](#tiles-with-teeth). Hardly any game has less than 0.4 or more than 2.5, so with others `show`, `judge` and `export` ask whether that is meant |
| `off` | as if it were not said |

- **It costs pixels.** Every pixel, and all of one form, cannot both be had: with `size = 1` a quarter to 40 % of what was drawn aslant is gone, on floors up to half, as `lost` in `show` says. That counts what was looked at before anything is mixed. It is a measure and no fault: whether a number is much depends on what was asked for.
- **With `size = 2`** nearly nothing is, but there is room again to draw a slanted pixel as steps, and unmixed one sees that. So it suits `mix`; for straight pixels without mixing stay near 1. Which is best depends on the art, and is for the game to find: `impure look MODEL OUT.png --straighten size=2,mix` shows it without a change to the file.
- **The size is that of the art**, by itself for each face. `density` sets another one, which `size` multiplies as well.
- **It is about the face**, and not about how one sees it in the end. A texel is `tall` times as high as wide on every face, also on one that lies, unless `straighten` has a `tall` of its own. Art that is fine across and coarse in depth stays so, and may look like streaks from aside. How a renderer samples it is its own business.
- **What is straight already** is left alone, such as a wall seen from the front.
- **Before it** comes all that is about pictures; `fill` and patches come after it, on the texels one sees. So a patch that was painted without it does not fit any more. What moves is never mixed.

#### Into a projection

    straighten = { size = 2, fine = 3, angle = 90, eye = [0.39, 1.5], focal = 255 }

What is square on a face is not so on a screen that shows it aslant. On a flat floor in perspective that is hard to bear: pixels that are squashed and run together with the distance, beside others that are not. This makes them **square on the screen**, for one place of the eye. It is for games in which one stands on squares and turns by quarters.

| | |
|---|---|
| `angle` | between the face and the screen, in degrees. 0: seen straight on, as without it. 60: the ground of isometric art, the same as `tall = 2`. 90: a floor before somebody who looks level. The upper edge of the texture is the far one; below 0 the lower one is, as on a ceiling |
| `eye` | two numbers: how far it is above the near edge of the face, and how far before it; 0 or less if that edge is below or behind the eye, as with the square one stands on. It is said of each face by itself. Without it there is no perspective, and the angle has to stay below 85. Three numbers: [one eye for the whole model](#one-eye-for-a-whole-model) |
| `aside` | how far to the right of the middle of the face the eye is; 0 |
| `focal` | how many pixels wide something of width 1 is at distance 1, as with a camera. It makes the pixels larger or smaller, and not less even. Take what the art was drawn with, and choose by `size` |
| `size` | as without it, a multiplier: the pixels are so many times as small as those of the art. 1: quite even, but soft; 2: sharp and still even; 4: slants begin to show |
| `tall` | a pixel of that screen is so many times as high as wide |

- **The texture is as large as it takes there**: `fine` texels, across and down, for the smallest pixel it has. So what is far away is small, and a floor may go on as far as one likes. It is looked at much more finely first, and each pixel then gets one colour out of all it covers: without that thin lines fall to pieces. By itself that is at least 4 places across and down for each pixel; `density` says something else, as texels to a unit. `each` is of no use here.
- **One texture is for one place.** A square further ahead or to the side needs its own, with another `eye` and `aside`. The mirror image of one is the same square on the other side, turned over.
- **On the way** from one spot to the next a game fades from the textures for the one into those for the other. All of it, step by step: [agents.md](agents.md#flat-floors-in-perspective).
- **Each pixel gets a colour that was drawn**: the one there is most of, if it covers more than a third, so that a joint does not close up in the distance; or else the one nearest to the mean of all; with `mix` the mean itself.
- **A joint stays**, if its picture says `keep = 0.3`: where it is thinner than a pixel it gets fainter, but never less than that. With 1 it is a whole dark pixel at any distance, as pixel art often has it. Without it, joints across the view are gone a square or two ahead, as distance presses depth together much more than width.
- **It is about one face**, laid out flat, and not about the whole object as seen from there. Unless one eye sees all of them:

#### One eye for a whole model

    straighten = { eye = [0, 0.39, 1.5], focal = 255, size = 2, fine = 3 }

With three numbers `eye` is a place in the model's own space, x, y and z, for somebody who looks level along -z, as with the projection `level`. So a floor of many squares, each a face of the model, is straightened at once, for all the places they have in the view.

- **Each flat face that lies on a floor or a ceiling** is seen from there, however its texture is turned, and is as large as its own place takes; one that lies to the side gets more rows, as pixels lean there. `angle` is always 90 then and may be left out, and `aside` is refused, as the first number says how far to the right the eye is. All else is as above.
- **Pixels go on across edges.** A pixel of the screen that lies on two faces beside each other gets one colour on both, out of all it covers on either. Faces of different heights have nothing to do with each other. Nor is anything shared that moves.
- **All other pixels** are the same as if each square were alone, with an `eye` of two numbers and an `aside` for where it is, if both are looked at equally finely: say the same `density` for both. Without one, squares near the eye are looked at more finely here, as much as their pixels need.
- **Walls and whatever is bent** are straightened as if nothing were said of an eye.
- **What is behind the eye** is not seen by it, and only keeps its colours, about as fine as they were drawn. A floor or a ceiling just as high as the eye is refused.
- A face cannot be the `same` as another one, as each is seen from another place. Lay the same picture on both. Squares that are equally large and have the same picture, straight onto the `face`, are looked at only once for each distance, so many of them take little longer than a few.
- `impure judge` is of use for the tile. `show` calls most pixels of a far square `lost`, often 90 % and more. **That is no error and nothing to be mended**: a square far away has only so many pixels on the screen, and the art has more. More texels do not bring them back.
- **To see it from that eye**: `impure look FILE OUT.png eye`, the first thing to lay beside a picture of the game. [agents.md](agents.md#first-check-the-same-view-twice) has how.

#### Tiles with teeth

    straighten = { tall = 2, each = true }      # [[model]]
    overhang = true                             # [[model.face]]

A floor tile drawn in the usual isometric way, 32 x 16, is a diamond whose edges are steps, and those of its neighbours fit into them. Turned by a quarter its pixels lie the wrong way round. Two models give each view pixels that are square on the screen there, one as it was drawn, which needs `overhang` only, and one for the views from its sides, and `[[show]]` says [which is seen when](#several-models-in-one):

    [[model]]
    name = "from-aside"
    straighten = { tall = 2, each = true }

    [[model.part]]
    turn = 45                   # -45 in the model for the view it was drawn in
    shape = { kind = "mesh", points = [
        [0, 0, 0.70710678], [0.70710678, 0, 0], [0, 0, -0.70710678], [-0.70710678, 0, 0],
    ], faces = [{ name = "top", polygons = [[0, 1, 2, 3]] }] }

    [[model.picture]]
    file = "tile.png"
    projection = { kind = "linear", origin = [16, 8], x = [16, -8], y = [0, -19.596], z = [16, 8] }

    [[model.face]]
    name = "top"
    overhang = true

- **The shape** is a square that stands on its corner, turned back by the part's `turn`. So the texture goes along the diagonals, as the pixels on the screen do, and its upper end is away from who looks.
- **`tall = 2`**, as the floor is seen half as deep as it is.
- **`each`** is what makes it a turned tile and not another one. From aside a pixel is four times as wide as high: it has half of two texels, and the other half of both belongs to the pixel below it. No majority can decide that. So the upper one gets the left texel and the lower one the right one, everywhere alike. All pixels are there, once each, at most half a texel from their place. What it costs: lines in one of the two directions may come out dotted. Without `each` they are whole, but twice as thick.
- **The corners of the face have to be at corners of pixels**, here by `origin = [16, 8]`. Half a pixel beside that each texel has half of two pixels, also in the view it was drawn in. Placed like this, that view gives back the picture pixel for pixel.
- **[`overhang`](#modelface-wishes)** keeps the steps of the edge. Where the pictures of neighbours fit together, the textures do as well, without a gap and without a texel that both have.
- **When exported** such a face is the rectangle of its texture, a [sheet](#something-uneven-in-sheets) one looks through where nothing is. Draw it with a test for alpha. Neighbours lie in the same plane, but never both have something in one place.

## `[[model.part]]`: the shape

`name`, `shape`, `at = [x, y, z]`, and how it stands, in degrees, turned around that place: `turn` around the upright axis, `tilt` raised, `roll` turned in itself. As with a floating picture `turn` 90 looks to the right and `tilt` 90 straight up. The texture turns with the shape: what is up on it stays up on it.

### Stretching a shape

    stretch = [
        { along = [1, 0, 0], by = 1.2 },
        { along = [0, 1, 0], by = 0.9, from = [0, 1, 0] },
    ]

Said of a part, for a shape that is nearly right: a copied one, or one that has no sizes any more. Everything gets `by` times as long in the direction `along`, one after the other as they stand there. **What stays where it is** is the plane through `from`, square to `along`: the origin of the shape if left out, so what stands on its foot grows upwards, and what is around its middle to both sides.

It is done to the points themselves, in the shape's own space, before the part is turned and moved and before any picture is laid on. So nothing is stretched on the textures: they are made for the shape as it is then. That is the difference to `size` in `[[show]]`, which makes a finished model larger.

`along` may be any direction, also aslant. Only what is bent, such as a lid or the inside of an arch, can be stretched just along its bends or square to them. Less than 1 presses it together; a mirror it is not, so `by` is more than 0. `impure fit MODEL PICTURE "stretch 1"` finds the first of them from anchors (`"PART stretch 1"` if the part has a name), and `vary MODEL part.0.stretch.0.by 0.8 1.2 0.05` tries values. *Make it its own* puts what is stretched into the geometry.

| `kind` | Sizes | Faces |
|---|---|---|
| `plane` | `size = [w, h]`, `facing` = front, right, back, left, up or down; around its middle | named like the side; `top`, `bottom` for up, down |
| `block` | `size = [w, h, d]`, around the middle of its foot | `front` `right` `back` `left` `top` `bottom` |
| `gable` | `size = [w, d]`, `eaves`, `ridge` (heights) | `front` `back`, slopes `left` `right`, `left-side` `right-side` below the eaves |
| `cross-gable` | `size`, `eaves`, `ridge` | `front` and so on, and for each side `front-roof-left` `front-roof-right` |
| `arch` | `size = [w, h]` of the wall, `depth`, `opening = [w, h]`, `rise` = how much of that height is curved, `steps` = pieces of the curve (16). Around the middle of its front's foot; it goes back from z = 0 | `front` `back` `left` `right` `top`, and `lining`: the inside of the opening as one sheet, from the left foot over to the right one, its upper edge at the front |
| `sheets` | `size = [w, h]` of each, around the middle of its foot; `depths` = how far back each stands, the nearest first. For [what is uneven](#something-uneven-in-sheets) | `1`, `2` and so on |
| `faces` | `faces = [{ name, corners = [[x, y, z], ...] }]`, or for a bent one, such as a lid, `{ name, line = [[x, y, z], ...], across = [x, y, z] }`: the points it is bent at, from left to right as seen from outside, and the way down to its other edge. A flat one may have `up = [x, y, z]`, where the upper end of its texture is, if not as usual, and `sheet = true` | as named |

| `mesh` | geometry of the model's own: [below](#geometry-of-its-own) | as named |

Faces are flat, except linings and those with a `line`, which are bent like a sheet of paper. They may have corners that go inwards, but no holes yet. Corners go counter-clockwise as seen from outside. A face is called `part.face`, or only `face` if the part has no name.

**How textures lie**, which a game has to know: upright, as seen from outside. On what lies flat the upper end is the far one (-z), on a ceiling the near one. The library has the place of every corner on the texture, from 0 to 1 when divided by the face's size (`Face::outline`), and the triangles. Both begin at the upper left: texture coordinates are `outline / size`, with the second one going down. For who wants only the rectangle in space, `Face::frame` has its corner and two sides.

### Geometry of its own

    shape = { kind = "mesh", points = [
        [0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0], [1, 0, -0.5], [1, 1, -0.5],
    ], faces = [
        { name = "front", polygons = [[0, 1, 2, 3]] },
        { name = "right", polygons = [[1, 4, 5, 2]] },
    ] }

**The built-in kinds, from `plane` to `sheets`, will go.** A model has to have its own geometry, so that nothing that happens to the library can change it. Whatever still uses one is told so, by the commands, the editor and the notes of an export. So keep its shape as geometry: *Make it its own* in the editor, or `impure own MODEL`. That does all models of a file. Nothing looks different, except that what lies just between two pixels may become the other one. The sizes are gone then, and with them all that can be found by `fit` or `vary`, so do that first. What is exported is always written like this.

| | |
|---|---|
| `points` | in space. What meets shares its points |
| `faces` | each has a texture of its own |
| `name` | as pictures and wishes call it |
| `polygons` | one or several, each by the numbers of its points, from 0, counter-clockwise as seen from outside |
| `layout` | for each corner of each polygon its place on the texture: to the right and down, as long as it is in space. May be left out for a single polygon, whose texture then is upright |
| `sheet` | true for a [sheet](#something-uneven-in-sheets) |

These are the same three things every program for 3D models has: in an OBJ file `v`, `f` and `vt`, with the axes as they are here. They can say more than the library can do. **So far a face is one flat polygon, or a strip of rectangles side by side that is bent one way**, like a lid or the inside of an arch, and its layout does not stretch it. Anything else is refused with a word about why. When more becomes possible, what is written today stays as it is.

**Shapes to copy** are in [samples/shapes](../samples/shapes), each a file of its own: the built-in ones in this form, and whatever is added to them. Copy the `shape` into a part of your model, by hand or in the editor with *Add shape*, *From a file*; also in place of one of the built-in kinds: the faces are called the same, but for a plane, whose one face is `front` there however it lies (`tilt = 90` for a floor, `-90` for a ceiling). For a model that has a built-in shape already `impure own` is easier: names, sizes and place stay. The copy is yours, and nothing that happens to the sample changes it. They have the sizes their first line says; for others [stretch](#stretching-a-shape) them, or begin with the kind, set its sizes, and make it your own.

## `[[model.picture]]`

| | |
|---|---|
| `file`, `name` | the name is the file's without its ending if left out |
| `frames` | instead of `file`, several that take turns: [below](#several-frames). It then needs a `name` |
| `make` | instead of `file`, a picture made here: [below](#pictures-that-are-made) |
| `model` | instead of `file`, the finished texture of another model of this file: [below](#pictures-from-another-model). The name is that of the model if left out |
| `projection` | below |
| `turn`, `at` | where the model stands in this picture: first turned, then moved. One picture from each side is one projection with four values of `turn`. It turns around the origin of the model, and not around its middle: if that is at x, z, a half `turn` needs `at = [2x, 0, 2z]` as well |
| `filters` | what is done to it before it is used: [below](#filters) |
| `scene` | true: it shows more than the model, such as a whole view of which the model is one tile. What is drawn beside the model then is not held against its shape by `judge`, `vary` and `redraw` |
| `piece` | true: a piece cut out by itself. Where it is see-through it says nothing; otherwise, that nothing is there |
| `shows` | only these faces, such as `["wall.*"]` |
| `anchors` | places on the model tied to places in the picture: [below](#anchors) |
| `keep` | from 0 to 1; 0. For joints and other thin lines when the model is straightened [into a projection](#into-a-projection): at least so much of its colour is left where it is thinner than a pixel |
| `weight` | its density counts so many times before it is compared with that of the others: a slider between them. 1 for all, if nothing is said; 9999 takes all it shows; 0 is only used where no other picture shows anything |
| `hides` | sheets that cover something in this picture, such as `["bars.*"]`: what is behind them gets nothing from it, [below](#bars-before-something) |
| `off` | as if it were not there |

Projections:

| `kind` | |
|---|---|
| `plane` | the picture floats beside the model as a flat plane, and its pixels go from there square to it onto whatever they meet first, on as many faces as that is. `at` = where its middle is, `pixels` to a unit; in degrees `turn` = around the upright axis (0 before the front, 90 on the right), `tilt` = raised (90 straight above), `roll` = turned in itself. What is behind the plane gets nothing, so one that stands within a model leaves out what is before it |
| `flat` | `pixels` to a unit, `origin` = place of the model's origin, `from` = front, above or below |
| `steps` | `sizes` = pixels to a unit, 0, 1, 2... units away, with `factor` for what comes after them; `middle` = vanishing point, `eye` = height of the horizon. z = 0 is where the first size holds; nearer than that it goes on by the same law, with `perspective` as in a true one, so the square one stands on can be taken from the same picture. `between` = geometric (by the same factor all the way) or perspective; art may well shrink by a factor from step to step and still be drawn in true perspective within one. For dungeon crawlers |
| `linear` | place = `origin` + x * `x` + y * `y` + z * `z`. For isometric art |
| `camera` | `eye`, `to`, `focal` (pixels to a unit at distance 1), `middle`. A true perspective |
| `level` | the same, looking level: `from` = the side it looks from, in degrees: 0 the front, 90 the right, 180 behind; `eye`, `focal`, and `middle` = where all that goes straight away meets. That may well lie outside the picture, as sprites are cut out of a larger scene. Most things in games with a first person view are drawn like this |
| `face` | straight onto each face it is for: the whole picture on the whole texture. `turn` turns it by quarters, against the clock; `at` has no meaning |
| `corners` | `face` and `places` = where its four corners are, in their order. For whatever follows no law |
| `fold` | `of` = a face or several, `edge` = top, right, bottom or left, or left out: what lies there, once more around its edge. [Below](#a-front-folded-around-its-edge) |

### Anchors

    anchors = [
        { face = "front", on = [0, 1], at = [48, 37] },
        { face = "lining", on = [[0.93, 0], [0.93, 1]], at = [[93.7, 115.1], [83.1, 115.1]] },
    ]

"This place on the model is that one in the picture", as a point or as a line: two ends, and as many corners between them as one likes. Both sides have the same number of places, in the same order, and each piece from one place to the next is a line of its own. `on` is on the face's texture, from 0 to 1 from the upper left corner, `at` in the picture's file in pixels, whatever its filters do. By themselves anchors change nothing. They are for two things, best in this order:

1. **To find where the picture was drawn from.** *Put it in place* in the editor, or `impure fit MODEL PICTURE`, changes numbers until the anchors are as near to each other as can be. When the game's law is known (`steps`) that is only `at`, and two or three points will do. For a `camera` it takes four or more, not all on one flat face. The same holds for the angles of a floating picture (`plane`): with such anchors they are found as well, otherwise only its place and size, as something flat looks the same turned to either side. How far before the model it floats stays as it was. Art is never quite right, so with enough anchors what is further off than most counts little, and a single wrong click does no harm. Other numbers can be asked for, among them the sizes of a shape. Of a line only how far the model's lies beside the drawn one counts, not where on it its ends are. What remains is said for each anchor: one that is far off is a wrong click, or the shape is wrong.
2. **To bend the picture** where it is not drawn as the shape is. The filter `anchors` brings each to where the model has it, all at once.

In the editor both are one thing, the filter *anchors*: add it, or press *Anchors* above the model. The picture lies flat beside the model. Click a place in one and the same in the other; corners of the model catch the mouse. With *Lines* one clicks on, place after place, until Enter or *End the line*. A point that is there already can be clicked for the next anchor: they then share that place, and move together when it is dragged. A click on the first place closes a line. An anchor is on one face, so a line that goes on over a corner to another face becomes several. The right button takes one place away. The model shows at once what comes of it, unless the filter is off. *Put it in place* is the fit. It also tries whether the picture is no flat plane but drawn in perspective, or the other way round, and changes the `projection` if that is clearly better; points on one flat face can only tell if what is parallel on it is not so in the picture, as with a floor tile that gets narrower; *may change* has a tick for it. Taking the filter out takes its points with it.

**What goes wrong** is told above the picture. Where anchors that are close to each other pull in different ways the picture is folded over: that is red, in the picture and on the model, with the two nearest anchors. A line whose ends were clicked in the other order than on the model is named, and *Turn it round* mends it. How far apart it is does not show that, as only what is beside a line counts.

**What is right already** can be held where it is, so that nothing else warps it: click places on the model only, and press *Keep it as it is*. Such a guard is an anchor like any other, whose place in the picture is the one the model has there now. It also holds against stretches before and after the filter, along the whole of its line, unless these are for some `faces` only. Between guards the picture still gives way.

### Pictures that are made

    [[model.picture]]
    name = "dark"
    make = { kind = "gradient", from = [60, 50, 40], to = [20, 16, 12], size = [16, 32], steps = 8 }
    projection = { kind = "face" }
    shows = ["lid"]
    weight = 0

A gradient from one colour at the upper edge to another at the lower one, as large as `size`; in so many bands as `steps` says, or smooth with 0. Beside pixel art bands look better. The same colour twice is a plain one. *Add gradient* in the editor makes one for the chosen face.

It is a picture like any other, with filters, a projection and a weight. With weight 0 it fills what is in no picture: the top of a lid, the back of a frame. If several do, the first in the file comes first. A picture that shows such a place nearly edge-on still goes before it; keep that one to its own faces with `shows`. 

### Pictures from another model

    format = 1
    name = "floor"

    [[show]]
    model = "floor"

    [[model]]
    name = "tile"
    density = 1024
    [[model.part]]
    shape = { kind = "mesh", points = [[-0.5, 0, 0], [0.5, 0, 0], [0.5, 0, -1], [-0.5, 0, -1]], faces = [
        { name = "top", polygons = [[0, 1, 2, 3]] },
    ] }
    [[model.picture]]
    file = "view.png"
    scene = true
    projection = { kind = "corners", face = "top", places = [[18, 123], [190, 123], [154, 101], [52, 101]] }

    [[model]]
    name = "floor"
    straighten = { eye = [0, 0.39, 1.5], focal = 255, size = 2, fine = 3 }
    [[model.part]]
    shape = { kind = "mesh", points = [
        [-0.5, 0, 0], [0.5, 0, 0], [0.5, 0, -1], [-0.5, 0, -1], [0.5, 0, -2], [-0.5, 0, -2],
    ], faces = [
        { name = "1", polygons = [[0, 1, 2, 3]] },
        { name = "2", polygons = [[3, 2, 4, 5]] },
    ] }
    [[model.picture]]
    model = "tile"
    projection = { kind = "face" }
    shows = ["1"]
    [[model.picture]]
    name = "tile-over"
    model = "tile"
    projection = { kind = "face" }
    filters = [{ kind = "mirror" }]
    shows = ["2"]

A tile that is cut out once, with all it takes, and laid down many times. The picture is the finished texture of that model's face, and otherwise one like any other, with a projection, filters and a weight. If the model has several faces, `model = "tile.top"` says which.

- **It is hidden by not being shown.** Say with `[[show]]` what is; without any, all models are shown, and the tile as well. An export leaves out a model that nothing shows and that others have pictures from. What there is to note about it is still told.
- **It is worked out once**, however often it is used, and before the others, wherever it stands in the file. It may itself have pictures from another model. If that goes round in a circle it is refused, with the names.
- **What is known of the art stays known.** The texture has mostly many more texels than the art had pixels. How large a drawn pixel is (`drawn`), which picture is the finer one, and how large straight pixels become goes by the pixels of the art, and `keep` still holds for the joints it was said of. Only how many texels a face gets, if neither `density` nor `straighten` says it, goes by the texels of the picture, so that none is lost.
- **Give the tile a `density`** of 3 or 4 texels to a drawn pixel where these are smallest, if it is to be straightened where it is used, and no `straighten` of its own: that comes last, and once. `--straighten` on the command line leaves such models alone as well.
- What has several frames cannot be such a picture, so far.

In the library `Impure::parse` does all of it. Who makes single models of a file uses `object::Cutouts`, as `Model::of` knows only the one.

## Filters

    filters = [
        { kind = "crop", rect = [72, 33, 104, 143] },
        { kind = "stretch", line = [[83, 70], [94, 70]], by = 1.7, reach = [10, 10] },
    ]

They work from the first to the last, each on what the one before made, and places are those of the picture at that point. The file is never changed. Moves are put together and pixels are taken from the file only once, so many of them do no harm. Any filter may have `off = true`, and `faces = ["wall.*"]` to be for some faces only.

| `kind` | |
|---|---|
| `crop` | `rect = [left, top, right, bottom]`: what there is of it. Beyond, nothing is known |
| `cut` | `rect`: a part that is not to be used |
| `trim` | `line = [[x, y], ...]`, with as many corners as one likes, going on straight beyond its ends. What is to the right hand of who goes along it is taken away. Going up: what is right of it; down: what is left of it. Going from left to right: what is below it, for something that hangs; from right to left: what is above it, for something that stands |
| `mask` | any shape, with as many holes as one likes: [below](#a-mask) |
| `mirror` | turned over, left and right, around the middle of the picture. The projection does not change with it; for the other half of an even thing there is *Duplicate mirrored* |
| `flood` | `color`, `near`: see-through where it is of this colour and hangs together with the outside, or with places one says: [below](#filling-from-somewhere) |
| `stretch` | see below |
| `anchors` | only one for each picture: brings what the picture's [anchors](#anchors) tie together to the same place, and what lies between evenly with it, like a thin sheet held there. One point moves all of it, two stretch it along the way between them, three turn and shear it, more bend it. `reach`: only so many pixels around them, fading over as many again; 0 is the whole picture. Anchors that are close and pull in different ways can fold the picture over; nothing prevents that, but the editor shows it in red and `judge` tells it |
| `gain` | `color = [r, g, b]`: colours times this. *Match brightness* in the editor adds one that makes the picture as bright as the first one of the chosen face |
| `gamma` | `value`: above 1 brighter in the middle, below 1 darker |
| `gradient` | `from`, `to`: two places; `gain = [a, b]`: brightness there, changing between them; `curve`: 1 evenly, above 1 most of it near the second place, below 1 near the first. Beyond both places it stays as it is there |
| `key` | `color`, `near`: see-through where it is of this colour, or so near to it |
| `minus` | `file`, `near`: see-through where that picture has the same colour, or so near to it. What is left is only in this one, [below](#bars-before-something). It has to be as large; both are compared as they are in their files, pixel for pixel, whatever other filters do |

A **stretch** moves a `line` with two ends square to itself, `by` so many pixels: to the right hand of who goes along it, so down for a line from left to right. What is beside it gives way as far as `reach` says, on the side it comes from and on the side it goes to. A far reach stretches much a little, a near one little and much. It has to be longer than the move, or the picture would be folded over. Beyond its ends it comes to nothing within `fade` pixels (8). `soft = true`: most of it beside the line and hardly any at the end of its reach.

### A mask

    { kind = "mask", faces = ["layer.2"], rows = [
        [0, 0, 208],
        [24, 0, 15, 19, 34, 41, 208],
        [27, 55, 84, 111, 123],
        [31],
    ] }

What stays of a picture, pixel by pixel. It is a part of the model like any other, so nothing has to come along with the file. **Mostly nobody writes it**: `impure cut` makes one, and the brush of the editor corrects it.

- **`rows`**: each begins with the number of a row of pixels, from 0. After it come pairs, from where to where pixels stay, as with the edges of a `crop`: `0, 15` are the pixels 0 to 14. It holds for all rows below as well, until the next one that is listed. Here row 24 to 26 are alike, and from row 31 on nothing stays. Above the first one nothing does either.
- **`file`** instead of `rows`: a picture as large as this one, made in any other program. What is see-through in it goes, so a copy of the art with parts erased will do. If nothing in it is see-through and all is grey, it is a map in black and white, and the dark goes. From SVG, export a PNG. With the first stroke of the editor's brush it becomes `rows`, and the file is not needed any more.
- **A pixel is there or not.** Nothing is half see-through.
- **Its places are those of the picture where the mask stands among the filters**, as with `trim`. What it takes away is not known, so another picture may still fill it.
- **For what**: sheets of any form, such as stones, stalagmites, leaves; a layer over all of the view with holes in it, to walk through; a stain in the art. For a straight edge or a rectangle `trim`, `crop` and `cut` are shorter.

**In the editor**: *Add*, *Mask* at the filters of a picture. If a sheet is chosen, it is for that one. *Erase* and *Put back* go over the picture with a brush, *X* changes between both, *[* and *]* make it smaller and larger. What is gone is shown dark red, and the model beside it changes at once; *all models* shows the whole object there. *Depth* moves the sheet to where one of its edges is drawn at the mouse. It changes this mask only: a picture with `weight = 0` that fills a margin has one of its own, which has to be changed as well.

## Several frames

    [[animation]]
    name = "walk"
    fps = 8
    frames = [1, 2, 3, 2]

    [[model]]
    name = "front"
    ...
    [[model.picture]]
    name = "front"
    frames = [
        "walk-1.png",
        "walk-2.png",
        { file = "walk-3.png", at = [3, 0] },
    ]
    projection = { kind = "flat", pixels = 80, origin = [80, 100] }

A picture may have several files that take turns in the same place ([sample](../samples/torch.toml)). All that is said of it, its projection, filters and anchors, is said once and holds for each. They are taken to be of the same size and to lie in the same way. One that was cut out smaller to save space, or is a little off, says how far it is moved, `at` so many pixels to the right and down; there is nothing else to align. They all lie on a sheet as large as the largest file, which grows to the right and down if something would be cut off. What is moved beyond its left or upper edge is lost.

**A single piece that the game draws at some place of the screen** is put there in the same way, without composing a whole view first: `frames = [{ file = "piece.png", at = [19, 14] }]` with `scene = true` and the projection of the view.

**A phase without a picture is empty.** Nothing checks that all pictures and models have the same number of frames, or files the same size, as one sees that, and it is so for a while whenever frames are added or change places. A picture with only a `file` or `make` stands still and is always there.

| `[[animation]]` | |
|---|---|
| `name` | for the game to choose by |
| `fps` | 8 if left out |
| `frames` | which ones, one after the other, counted from 1; then it begins again. The same number twice in a row holds it for longer. All in their order if left out |

It is said once for the whole file, so that all models keep in step: a figure that is drawn from eight sides goes on walking when one passes from one side to the next. Without any all frames are played in their order. Timing that is left to chance is for the game.

**How the frames lie on the model is worked out for all of them together**: a pixel counts as there if it is in any of them. So it is the same picture that gives a texel in every frame, and only the colour changes. Where a frame has nothing one sees the best picture that stands still, such as the wall behind a flame, or else nothing. A [patch](#modelpatch-by-hand) lies on all frames, and what is below it stands still. `fill` takes what is filled along with each frame.

In the editor there is a line for playing above everything else as soon as something moves; space does the same as *Play*. *Frames*, at the chosen picture, has them in their order, to be moved up and down, taken out, and shifted by pulling at x and y. While it stands still, *File* shows the other frames faintly behind the chosen one. *Add pictures* makes several files into frames of one picture, or into more frames of the chosen one. On the command line `look` has `--frame N`.

In the library, `Animation::at` says which frame there is after so many seconds, and `Remap::frame` gives the textures in it.

## `[[model.face]]`: wishes

`name` (may end in `*`), and any of `density`, `from` (only these pictures), `fill`: a list of ways, one after the other, to fill what no picture shows: `"nearest"`, `{ step = [dx, dy] }` (as so many texels further that way). Without it gaps stay open.

`open = true`: **gaps that are meant.** Where the main picture of the face, the one with * in `show`, is see-through, the face is empty, whatever others have there, and `fill` leaves it alone: under a door one sees the floor, and not the stones that a view from aside has in that place. It is only about what is empty in the picture. Beyond its edges, where a filter took something away, or where it is a `piece`, others may still give something. *Gaps stay open* in the editor.

`overhang = true`: **the edge as it was drawn.** Texels are not cut at the edge of the face. Each belongs to it whole or not at all, and that goes by the picture: what it has past the edge is kept, and where it has nothing, near the edge, neither has the face. It is for whatever fits into its neighbours, such as [tiles](#tiles-with-teeth), with `straighten` or without. The picture has to be cut out for that; of one with `scene = true` a texel belongs to the face if its middle is on it. Nothing stands out past the rectangle of the texture, so a face that fills it has nothing to gain, nor has a bent one: it does nothing there, and `show`, `judge` and `export` say so.

`same = "wall.front"`: this face has the texture of that one, with all that is done to it. Both have to be as large. It is written once, for both.

## Several models in one

One object that is something else from each side. What it consists of are models, each complete in itself; the object only says which of them is shown from where:

    format = 1
    name = "grass"

    [[show]]
    model = "ground"

    [[show]]
    model = "blades"
    around = [-45, 45]
    fade = 20

    [[show]]
    model = "blades"
    turn = 90
    around = [45, 135]
    fade = 20

    [[model]]
    name = "ground"
    [[model.part]]
    shape = { kind = "plane", size = [1, 1], facing = "up" }

    [[model]]
    name = "blades"
    [[model.part]]
    ...

| `[[show]]` | |
|---|---|
| `model` | which one, by its name. The same may be shown several times |
| `around` | from where to where it is seen, in degrees around the upright axis: 0 is before the front (+z), 90 on the right, 180 behind. Behind it is `[135, 225]`. If the second one is the smaller, the shorter way round is meant, so `[135, -135]` is the same. All around if left out |
| `above` | the same for how high: 0 level, 90 straight from above. All heights if left out |
| `fade` | so many degrees it takes to come or go, half on each side of where the range ends. Give two that follow each other the same, and they add up to a whole. 0, as if left out: at once |
| `size`, `mirror`, `turn`, `at` | how it stands in the object: first made so many times as large, 1 if left out, from its own origin; then turned over, left and right, then turned around the upright axis, then moved |
| `step`, `during` | it is there only [during a step](#during-a-step) of that name, and from when to when it comes |

- **Always there** is what has no angles. Those whose ranges only touch **take turns**; those whose ranges overlap are there **together**.
- **The order** matters only where two lie in the same place: the later one is on top, like moss on a floor. Everywhere else the nearer one is seen.
- **Models know nothing of each other.** None hides another when pictures are laid on. What covers something else within one picture belongs into the same model.
- Without any `[[show]]` all models are shown, always, also one that is only meant as a [picture of others](#pictures-from-another-model).

**The angle is always that to the object's own front.** What is taken for it is for the game to say: where the player stands, for a single thing; which way they look, for what has to change everywhere at once, such as the tiles of a floor; and how the object itself is turned.

| For | How |
|---|---|
| a floor drawn flat, with few lines in depth ([sample](../samples/floor.toml)) | one tile, shown four times, each a quarter further: what is squashed always goes away from who looks |
| ground that grows over the edge of the next square, such as grass over a road | two layers, all overhangs first and then all squares: [agents.md](agents.md#a-patch-that-grows-over-its-edges) |
| grass, a wood ([sample](../samples/grass.toml)) | `sheets`, as one sees nothing of them from their side, again for each quarter, with a `fade` |
| the same, if the game has a picture of its own for the other direction | a second model for those two quarters |
| a figure drawn from eight sides | an upright plane for each, 45 degrees each, turned to its side. Where only five were drawn, the others are `mirror`ed |
| a thing on a wall | the front picture, and one that stands out from the wall for who looks along it; at once, where both have their main feature in the same place |

In the editor *Impure*, above everything else, is for what is shown from where. Beside it is each model, to be changed by itself, and + for another one. A model can be duplicated there, to give it another picture. What was drawn from one side only needs no copy for the other: *repeat*, *mirrored, on the other side*, shows the same model once more, turned over. On the command line `FILE.toml:NAME` is one of them.

In the library, `object::angles` gives the angles for the way from the object to the eye, and `Show::much` how much of a model is there. Where two that take turns lie in the same place, mix their colours by that. Laid over each other with that much opacity, they would let what is behind shine through.

### During a step

A floor that is [made for one eye](#one-eye-for-a-whole-model) lies right for the spot one stands on. While one goes on to the next, it goes over to the same floor as it lies there:

    [[show]]                  # where one stands
    model = "floor"

    [[show]]                  # the same, as it lies one square on; every other row is turned over, so all of it is
    model = "floor"
    step = "ahead"
    at = [0, 0, -1]
    mirror = true

    [[show]]
    model = "floor"
    step = "left"
    at = [-1, 0, 0]

    [[show]]
    model = "floor"
    step = "turn-left"        # around the middle of the square one stands on, which is at z = 0.5
    turn = 90
    at = [-0.5, 0, 0.5]
    mirror = true
    during = [0.35, 0.65]

    [[model]]
    name = "floor"
    late = { faces = ["0.*"], during = [0.6, 0.95] }

- **`step`** is any word, for any movement: the game says it, and how much of the movement is done, from 0 to 1. What has a `step` is there only then. What has none is where one stands, and goes as those with the word come. When the movement is done, the game stands on the next spot, and all begins anew.
- **`during`**: from which part of the movement to which it comes, slowly at both ends. `[0.25, 0.75]` if left out; twice the same is at once. Whatever comes in one place comes at one time: if several entries of a word lie there, that of the first one that says any.
- **`late`**, said of a model: these of its faces come at a time of their own, here the row at one's feet, which is drawn finer. They belong to the spot they are seen from, so on the way back they go as early as they came late. With `[0.6, 0.95]` that is from 0.05 to 0.4, so between 0.4 and 0.6 neither fine row is there, and the two nearest squares are both coarse. If that is seen, begin before the middle, such as `[0.3, 0.7]`: then one goes as the other comes. Where such a face takes the place of another one like it, and in a `[[show]]` that has a `during` of its own, they are as all others.
- **Faces take turns if they lie in the same place**: with the same corners, and looking the same way. How much is there of both is always a whole. A face without another one in its place is there as a whole, all the time. That is also so for faces that lie on each other only in part, the later one on top. So cut a floor into the same squares wherever it lies, and let it reach one square further than one sees, or have the game lay it on with `Scene::endless`. Otherwise its last row jumps in as a step ahead begins, and corners are empty during a turn.
- **They do so whatever model they are of.** So ground without an entry for that word goes when a mat comes onto the same square, and is back at once when the step is done. What is to stay needs an entry of its own with the word, in the same place.
- **`around`, `above` and `fade`** hold beside it, also for what comes, but as seen from the spot one leaves. At the end of the movement that need not be what one sees from the next spot, and then it jumps. For a turn other angles can be written there. For a step that does not help, as it depends on how far away one is; so leave them out where one walks.
- **All entries of a word say `mirror`, or none.** The game turns over all of an object or nothing. A floor that is turned over on a step ahead, and a ceiling that is not, belong into two files. `impure show` and `impure export` say so if they do not agree.
- **A word that no game says, or no file has, is no error.** Then nothing changes. `impure show` and `impure export` name all words of a file, and how many faces come where another one goes, which tells whether `at` and `turn` are right. `impure look FILE OUT.png from 0 35 --step ahead=0.4` looks into the movement from outside, and `impure look FILE OUT.png eye --step ahead=0.4` as who walks sees it.

**A spot may be turned over itself**: after one step ahead this floor is its own mirror image. The game keeps that as one yes or no for each object, which changes with every movement that turns it over: if what comes says `mirror` and what goes does not, or the other way round. `object::ways` tells it for each word, as `Way::mirror`. While it is yes, all of the object is drawn as in a mirror, and the game says `right` for a step to the left, and `turn-right` for a turn to the left.

**To try it, *Walk* in the editor**, on the page *Impure*: W, S, A, D, Q and E or the arrows go by the movements `ahead`, `back`, `left`, `right`, `turn-left` and `turn-right`; with *Keys* any other word is tied to one. The eye goes the way that `at` and `turn` say, and the floor goes on beyond its edge, as `Scene::endless` lays it. Walk in the file with the pictures and not in its export: that no longer says where the eye belongs. Pull at the slider to hold any moment, with how much is there of each entry below it. Look and go anywhere else with the mouse and the other sliders; it always says how far that is from the place the textures were made for.

In the library:

    let scene = if over { impure.scene_mirrored() } else { impure.scene() };       // to be kept, both of them, for a floor with .endless(2)
    let step = Some(Movement { word: "ahead", part: 0.4 });
    let much = scene.much_during(from, step);                                      // for each of scene.faces, from 0 to 1
    let seen = scene.blend_during(&textures, &view, from, step, true, w, h);       // or drawn, for object::mixed

The eye is where it is on the way, in the space of the spot one leaves. `object::steps` gives the words. Who keeps faces in a way of their own finds in `Scene::places` which of them lie in the same place, in `Model::late` which are late, and gets from `object::comes` how much of one that comes is there. As with angles, mix the two by that, and do not lay them over each other. `Scene::endless` lays all of it on beyond its edge, by the movements that only move. With `endless(2)`, made once when the game loads, there are two more rows ahead and to the sides and one behind, for hardly any work and with the textures that are there; ask for more if one sees further. **It counts movements, not distance**: two ahead is reached with 2, but two ahead and two to the side takes 4, so corners stay empty before that. Faces that are `late` belong to the spot and are not laid again; where they would be, behind one, lies another row. `Scene::pictures` is for who draws in a way of their own, and `object::ways` says where a movement leads.

**Without the library**, all a game needs to know is in the exported `impure.toml`, as plain numbers that stay what they are as long as the format does: for each word the `[[show]]` with that `step`, its `at`, `turn`, `mirror` and `during`, and `late` with the names of its faces. What to do with them, for a movement of which the `part` from 0 to 1 is done:

    eased(part, [from, to]) = t * t * (3 - 2 * t), with t = (part - from) / (to - from), but not below 0 or above 1

| What comes, in a place where something goes | How much of it is there; of what goes, the rest |
|---|---|
| its `[[show]]` has a `during` | `eased(part, during)`, also for late faces |
| none, or both, of the two faces are late | `eased(part, [0.25, 0.75])` |
| only the one that comes is late | `eased(part, late)` |
| only the one that goes is late | `1 - eased(1 - part, late)` |

Mix the two colours by that. When the movement is done, all is turned over if the `[[show]]` of that word says `mirror` and the one without a `step` does not, or the other way round. These are `object::comes` and `object::ways`.

## `[[model.patch]]`: by hand

`face`, `file`, `made_for`. Laid on top of everything else, last. It is as large as the texture; see-through pixels change nothing, those with an opacity of 1 of 255 make a hole. `made_for` stands for the face and the size of its texture: if either changes, the patch is left out with a warning, instead of landing in the wrong place.

Without a `density` the size follows the pictures and their filters, so give the face one before painting much by hand.

To make one, export, paint in the texture, which is in a folder called like the model, and let the tool take out what you changed:

    impure export MODEL out
    impure patch MODEL wall.front out/NAME/wall.front.png patches/wall.front.png

## Two common cases

### Filling from somewhere

    filters = [{ kind = "flood", color = [255, 0, 255] }]                                 # a background
    filters = [{ kind = "flood", color = [0, 0, 0], from = [[31, 40]] }]                  # a gap in the thing
    filters = [{ kind = "flood", color = [[0, 0, 0], [0, 30, 40]], outline = 1 }]         # a drawn shadow with a soft edge

`key` takes out a colour wherever it is. This takes only what hangs together, as the bucket of a paint program does, so the same colour elsewhere stays.

| | |
|---|---|
| `color` | one, or a list of several, which then count as one |
| `near` | so far from it at most in each of red, green and blue; 0 |
| `from` | where it begins: `"outside"`, if left out, is the picture's edge and all that is see-through already. Or a list of places in the file |
| `outline` | so many pixels beside anything of another colour stay; 0 |
| `bridge` | what is no higher than so many pixels, with something that stays right above and below, stays as well; 0 |

**A drawn shadow** is mostly in the same black as the outlines of the thing, and touches them, so without `outline = 1` they would go too. Dark within the thing, such as the groove of a handle, is not connected with the outside and stays. A leg that stands in the dark is lost, unless `bridge = 3` keeps it.

It works on the file as it is, before all other filters wherever it stands in the list, for all faces, and on each frame by itself. Several floods work one after the other. Who hands over numbers of a palette instead of colours, and looks at the model in colour, names both.

In the editor click the colour that is to go; with *From where I click* each click fills from there.

### Bars before something

A gate or a window, drawn over what is behind it. The bars are a sheet of their own, and there are two things to do:

    [[model.picture]]
    file = "gate-closed.png"
    projection = { kind = "flat", pixels = 80, origin = [40, 80] }
    filters = [{ kind = "minus", file = "gate-open.png", near = 0 }]
    shows = ["bars.*"]

    [[model.picture]]
    file = "past-the-gate.png"
    projection = ...
    shows = ["wall.*"]
    hides = ["bars.*"]

1. **To get the bars alone**, if there is the same picture without them: `minus` leaves only what differs. A pixel of a bar that has by chance the colour of what is behind it becomes a hole; `near` above 0 makes more of these. A [patch](#modelpatch-by-hand) mends them.
2. **To keep them off what is behind them.** Seen from aside the bars are painted over the wall, and would be on it for good. Sheets hide nothing while pictures are laid on, but those in `hides` do so in this picture, wherever something is on them. What they cover is then taken from another picture, or filled, or open.

The bars have to be where the picture has them, or a thin line of them stays on the wall. What is on them has to come from elsewhere, so keep this picture off them with `shows`. In a picture that is laid straight onto a face (`face`, `corners`) nothing hides anything.

**Only one side of a lining is drawn**, as one sees when walking past an opening. If you know that the thing is even, set up the picture for that side, and then choose *Duplicate mirrored* in the editor, or `impure duplicate MODEL PICTURE --mirrored`. That gives the same `file` a second time, with a `name` of its own, all the same filters and `{ kind = "mirror" }` after them, so that they go on working as they do. It is attached from the other side of the model's middle, x = 0: `turn` and the first number of `at` change their sign, the projection is turned over, and `left` and `right` in the names of faces change places. Where a face lists the pictures it may be made `from`, the new one is added. From then on it is a picture like any other, to be changed by itself. The tool never assumes that anything is even.

*Duplicate* makes a plain copy. The original is not looked at again by either of them.

### Two pictures that do not agree

Two pictures of one thing may have the same stones in different sizes. Where faces from both meet, the joints then do not go on around the corner. In the editor choose one of the faces and press *Unfold*: it is shown large, with its neighbours folded flat around it. Drag a joint to where it belongs, on the face or on a neighbour. That adds a `stretch` to the picture it is from, whose line lies across the drag. Click it in the list of filters, and its handles are drawn in the picture: the ends of the line, where it goes, and how far the picture gives way.

`impure unfold MODEL FACE OUT.png` gives the same view as a picture.

### Something uneven, in sheets

Rock, rubble, grass or a wood has no surface to put a picture on. Taken apart into flat sheets, one behind the other, it still moves as it should when one passes by. How to go about it step by step, and what is easily understood wrong: [agents.md](agents.md#cut-outs-in-sheets).

**Sheets stand across the way one looks, and face who looks.** Their picture is the one that was drawn for just that way of looking. That is the whole rule, and it is not about the front of the thing:

| | Picture | Sheets | Shown |
|---|---|---|---|
| rock beside a path, the wall of a cave | the wall **as seen along it**, the narrow piece from aside | stand **out of** the wall, across the path, like pages of a book | looking along the wall. Who faces the wall sees its front picture, flat, and no sheet |
| rubble on a ceiling | the ceiling as seen ahead | hang from it, across the view | from each quarter, turned |
| grass, a wood | the field or wood as seen ahead | stand on the ground, across the view | from each quarter, turned |

**Not** the front picture of a wall on sheets parallel to it: along the wall, where one would see them stand out, there is nothing of them but their edges.

**A picture goes through all sheets of a stack**, as if the others were not there; only solid things hide something from them. So without any cut each sheet has the whole picture. A `trim` for one sheet (`faces = ["rock.2"]`) says where it ends. If that is all, each sheet has its own piece and also all that stands before it, and there is no hole behind the nearer ones when one looks from aside. If the same thing should not be seen twice, trim the other side as well; what is then open can be filled or left open.

**To cut them**, in any direction:

    impure cut MODEL PICTURE PART --from top --within 0.07 --write

`--from` is the edge the sheets are held at, as one sees them from outside: `top` for what hangs, `bottom` for what stands on the ground, `left` or `right` for what stands out of a wall. Each sheet keeps what is between that edge and the darkest line beside it, no further away than `--within`, in units of space. It goes by where the sheets stand, so put them there first. The outcome is a [mask](#a-mask) for each, to be corrected with the brush of the editor. If each sheet has a picture of its own, `'s*'` in place of PICTURE takes all whose names begin like that. Pictures that lie in the same place, such as those with `weight = 0` that fill a margin, get the same mask. A mask that is there already is never written over. It says how much of a line is as far out as it may be: there it found no gap, and is straight.

`impure depth MODEL PICTURE SHEET top X Y --write` moves a sheet to where that edge of it is drawn at this pixel of the file: where a stone meets the ceiling, or the floor. In the editor it is *Depth*.

There is an older way for what stands on the ground beside a path: *Cut up*, in the shape of a chosen sheet, or `impure cut MODEL PICTURE PART` without more. It cuts from top to bottom with `trim`, and proposes how far back each sheet stands by its foot; with *turned* the near end is on the right.

**Cuts need not be exact.** Standing still the stack looks like the picture it was cut from, wherever the lines run, and in motion the movement hides the rest. A mask that is only roughly right is enough. What one does see is a long straight edge.

**Nothing can check the depths.** From the picture's own place the stack looks like the picture, however far apart the sheets stand. Look at it from aside, and in motion.

**Make a sheet exactly as large as its picture**, pixels divided by `pixels` of the projection. With a margin around it the texels do not lie on the pixels, and edges move by up to one. That is for a `flat` picture. In a view in perspective a sheet may be larger than what is drawn, and then has nothing at its margin: put the same file there once more with `weight = 0`, moved by `at` of its frame, so that it only fills what no other shows.

**A sheet has few texels**, as many as the art has pixels there: blades 4 pixels high give a texture 4 or 5 high.

Sheets are seen from their front only. When to show something else instead is for the game to know; `Face::sheet` says which faces are sheets.

### A front folded around its edge

    [[model.picture]]
    name = "under"
    projection = { kind = "fold", of = "beam.front", edge = "bottom" }

The side of a beam, a frame or a sill that nobody drew shows the same wood or stones as its front. The picture that lies on the face `of` is laid on once more, from that `edge` of it (`top`, `right`, `bottom` or `left`, as one sees the face from outside) onto what meets it there: right beside the edge both have the same pixels, and further away the side has those further in, as in a mirror. At whatever angle the two meet, and as large as on the front.

**Without an `edge`** it is wherever other faces meet that one, also within an opening and around a curve:

    [[model.picture]]
    name = "inside"
    projection = { kind = "fold", of = "wall.*" }
    shows = ["window.lining"]

`of` may name several faces, such as the pieces a wall is cut into around a window. They need the same picture on them; those without it are passed over. Where a face meets several edges, each of its places belongs to the nearest. Along a curve the stones spread evenly, and at a corner of more than about 40 degrees one edge ends and the next begins.

- **It is for** all faces that meet the edge, bent ones as well, or those of them in `shows`. What it is folded from has to be flat.
- **It takes everything from the picture it is folded from**: file, frames, where it lies, filters, anchors. If several are there, `file` says which one. Filters of its own come after those, such as a `gain` that makes the lower side darker; their places are those of the picture as it was, not turned over.
- **It is as fine as the front**, so it goes before a picture that shows the side aslant. With `weight = 0` it only fills what no other shows.

### One tile from four sides

A piece of floor that was drawn once, narrower at its far edge, is fine there where it is near and coarse where it is far. Put on from all four sides each gives its near part, with seams along the diagonals:

1. Add it as a floating plane, tie the four corners of the tile to those in the picture with a line, and *Put it in place*. It becomes a `level` camera, as nothing flat could be drawn like that. A floating plane will not do: without perspective it is equally fine everywhere, and one of the four has it all.
2. Press *From all sides* at the picture. That adds it three times more, with `turn` 90, 180 and 270, which turns the model before the camera. The filter `anchors` has to be off, as the points are about the first one only.

**What is longer than wide**, such as a table, only looks the same from behind: *From behind too* adds one, half a turn further. Either way the model is turned around the middle of its shapes and not around its origin, `at` is set to suit that, and faces named in `shows` become those of the other side. Without the editor: `impure sides MODEL PICTURE 2`, or 4.

### A row of tiles

Whether the edges of a tile meet shows `impure look MODEL OUT.png tiles FACE 3x3`, with `rows`, `columns` or `checker` for a game that turns every other one over. It also says how far the colours at the seams are apart, beside how far they are within the tile: a seam that is no worse is not seen.

Tiles of a floor that were drawn one by one have jagged edges, which fit only into those of their neighbours. One of them alone has gaps along its seams. Make the model a whole row instead: a plane as wide as there are tiles, and each of them as a picture of its own in the same projection, as it was drawn for that place. A gap of one is filled by the pixels of the next, as in the game. From the baked row the game shows as much as it needs: cut at the seams, or anywhere, by texture coordinates. Of a picture that shows a whole view it takes only that one.

## What comes out

`impure export MODEL FOLDER` bakes a model: all that has to be found out is found out, and what is left is the finished thing. That is an impure as well, `impure.toml`, with a folder of pictures for each model beside it:

    format = 1
    name = "torch"
    resolved = true

    [[model]]
    name = "flame"

    [[model.part]]
    shape = { kind = "mesh", points = [
        [-0.2, 0.45, 0.0],
        [0.2, 0.45, 0.0],
        [0.2, 1.05, 0.0],
        [-0.2, 1.05, 0.0],
    ], faces = [
        { name = "front", polygons = [[0, 1, 2, 3]] },
    ] }

    [[model.picture]]
    name = "front"
    file = "flame/front.png"
    projection = { kind = "face" }
    shows = ["front"]
    drawn = { across = [1.0, 1.0, 1.0], down = [1.0, 1.0, 1.0] }

- **It looks the same** from everywhere and in every frame. `[[show]]` and `[[animation]]` are as they were, and so is `late`, with all names written out.
- **Nothing is left of what it was made from**: no models that were only there as [pictures of others](#pictures-from-another-model), no pictures, projections, filters, anchors or patches. A game can bake from the player's own copy when it is installed, and keep only this. It is no less made from that game's art, though.
- **`resolved = true`** says that each picture is the texture of the faces in its `shows`, pixel for pixel. The library takes it as it is, without the work of finding that out. A file that says so and still has something to do is refused.
- **It is never changed, but made anew** from the file it came from. Painting by hand belongs there, as a [patch](#modelpatch-by-hand).
- **All commands and the editor read it**, so anybody can look into it: `impure show`, `impure look`, `impurer`. What each picture gave, and what was lost, `show` and `judge` tell of the file it was made from.
- To bake it again changes nothing.
- **The same comes out every time**, to the byte.
- **No colour is made up.** Every texel is one pixel of one picture, never a mixture. As long as nothing changes colours (`gain`, `gamma`, `gradient`, `make`, `straighten` with `mix`, `pick` with `fade` or `grain`), a game can hand over numbers of its palette as grey and gets them back exactly. This is a promise.
- **`drawn` says how large the pixels of the art are on the texture**: how many texels one takes up, across and down, each the least, the mean and the most. On a wall seen straight it is 1. On a floor in perspective it may be 1.3 across and 8 down, and then its pixels lie there as slivers. A renderer can tell by it which faces are worth [straightening while drawing](agents.md#in-a-shader), and how far: the coarser the blocks, the more even it is, and the finer, the more of the art is left. It is missing where nothing was drawn, or where the texture is made for a projection already. In the library it is `Picture::drawn`, and `remap::drawn` before anything is baked.
- **It says what may be a mistake**: faces that nothing is on, or that are partly open or filled, and pictures that have nothing for a face they are meant for. What is an error is for the game to say.

Each texture is as fine as it takes to keep the pixels it is made of, see `density`. Faces with nothing on them are left out, and named. Of a sheet only the part with something on it is kept. Faces that are the `same` share a picture. See-through pixels have the colour of the nearest one that is there, so that smoothed edges stay clean. Of a face that moves `NAME.png` is the first frame and the others are `NAME.frame2.png` and so on; one that looks like an earlier one is not written again. `--mesh` adds an OBJ file for each model.

In the library `export::bake` does this in memory, so that neither what goes in nor what comes out has to be a file: `Impure::parse` asks a function of yours for each picture, and `Baked` has the text and the pictures, to `save` them or to keep them your own way. `Impure::load` reads the finished thing from its folder, `remap` gives the textures, and `Impure::scene` all faces in their places, or `scene_with` in others.

`export::resolve` is for a game that keeps the result in its own way: the finished impure at once, with nothing written. `Model::picture_of` is the texture of a face, and `Note` says as data what is said above, `Remark::is_hole` whether one could look through it. `object::much` tells how much of something is there from an angle, for engines that do it themselves.

The function that gives the pictures gets each path exactly as it is written in the model, also of patches and of what filters compare with. It may be anything a game can find a picture by.

`export::REVISION` goes up whenever the same file and pictures would be baked to something else. Keep it with what was baked, and make that anew when it is another number.

What `Impure::parse` and `load` have to complain about is a `Trouble`: one line as text, several with `{:#}`, which show the place in the file. Its `kind` says whether the file is wrong, a picture could not be had, or what the model says does not go together.

One model is worked on by up to eight threads. Who bakes many at a time may as well do them one after the other.
