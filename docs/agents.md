# Working without a window

For a program, or an agent that can look at pictures, that is to find how pictures lie on a shape. Everything is done by editing the model's file ([format.md](format.md)) and by these commands; the library has the same as `look`, `judge`, `fit` and `edit`.

    impure look MODEL OUT.png picture NAME [L T R B]    # the file's pixels, with a grid to read `at` off
    impure look MODEL OUT.png face NAME [PICTURE]       # a face's texture from 0 to 1, to read `on` off
    impure look MODEL OUT.png from YAW PITCH            # the model from there
    impure judge MODEL                                  # where it does not agree, in numbers
    impure kinds MODEL PICTURE --write                  # is it a plane or a perspective? the best is put into the file
    impure fit MODEL PICTURE --write                    # where the picture was drawn from, put into the file
    impure where MODEL PICTURE X Y                      # a pixel: on which face, and where
    impure where MODEL PICTURE FACE U V                 # a place on a face: from which pixel
    impure duplicate MODEL PICTURE --mirrored           # for the other half of what is even
    impure look MODEL OUT.png --straighten size=2,mix   # as if the model said so, to compare
    impure unfold MODEL FACE OUT.png                    # do lines go on across the edges?
    impure sides MODEL PICTURE 2                        # from behind as well, for what looks the same there; 4: from all sides
    impure look MODEL OUT.png tiles FACE 3x3 rows       # do the edges of a tile meet, with every other row mirrored?

`look` also prints the corners of every face, with the place in the picture each is taken from now. `--plain` leaves out all that is drawn over the art. Of what has [several frames](format.md#several-frames) it shows the first, or `--frame N`.

A file with several models is worked on one by one: `FILE.toml:NAME` wherever MODEL is said. Without the name `look ... from` shows all of them together, as they are wired.

## A way that works

1. **Look at each picture**, plain and enlarged, and at the model from the same side. Which corners of the shape are to be seen, and where exactly? Places are measured from the upper left corner of the first pixel, so the middle of pixel 7 is 7.5, and an outline runs between pixels.
2. **Set the first [anchors](format.md#anchors)**: around each face one sees, as one line with corners. Take what is the same on the model and in the picture: corners of the shape, edges, bends.
3. **Ask which kind of projection it is**, with `kinds`. Is what is further away drawn smaller, or do level edges run towards one point? Then it is a camera, however flat it looks. Often it is a `level` one, and its `middle`, where these edges meet, lies outside the picture, as sprites are cut out of a larger scene. Believe a clear difference only, and none from anchors on one flat face. The exception is one that no picture without perspective could have, such as a tile that gets narrower; it says so then. **Fit** again with `--write` when anchors have changed, and read what remains for each anchor. One that is far off alone is a wrong place: look again. If a whole face is far off, or many, the art is in no true projection, and the anchors have to stay.
   **If the game's law is known**, such as `steps` or the axes of an isometric view, `kinds` has nothing to say, and the numbers of the projection should stay as they are. Set them, and check with `look ... picture` whether the corners lie where they should. Then fit only where the model stands, `fit MODEL PICTURE at`, or how large it is, `fit MODEL PICTURE at size` (`"PART size"` with several parts). A plain `fit` would bend the law a little to suit the art.
4. If something remains, **add the filter** `{ kind = "anchors" }`. It bends the picture to the anchors. It holds them exactly at their places and along straight lines, and does what is smoothest between. So two that are close to each other must agree, to a few tenths of a pixel; and one on the very edge of the picture leaves holes beside it, so stay 0.3 pixels inside.
5. **Look at the faces and at the model.** What should be straight, even or in the middle, and is not, needs another anchor there. Hold what is right already with anchors on places that are right.
6. **A face no picture sees well** is smeared from those that see it aslant; `judge` calls it thin. If you know that the thing is even, finish the picture of the opposite face first, and then `duplicate` it with `--mirrored`: anchors, filters and projection come along. If you do not know it, say so instead.
7. Again from 3, until `judge` and the eye find nothing more.
8. When its sizes are found, or if it has a built-in shape from earlier, `impure own MODEL` keeps the shape as geometry of the model's own, so that nothing depends on the kind of shape it was made from.

If a true projection was found, the anchors and their filter can be taken out again, and nothing should change.

**`nothing: PICTURE is meant for FACE, but ...`** in `show` and `judge` is about a face in the picture's `shows`, or a picture in the face's `from`, that got nothing at all. If it is seen from behind, a sign in the projection is wrong, or it has to be mirrored; for a front around its edge there is [`fold`](format.md#a-front-folded-around-its-edge).

**`tone` in `show`** is the `gain` that would make this picture as bright as the first one of the face, by red, green and blue. Where a colour is nearly black in both its number means nothing. And it is one number for all of the face: if one picture gets darker with the distance, it takes a `gradient`.

**`others` in `judge`** also settles how a game lays its tiles. Add the neighbouring cell with `weight = 0`, once as it is and once with `mirror`: the smaller number is right.

**A bar, a post, a beam** takes two pictures: the front, and a `fold` without `edge`, which is on all sides around it.

## Isometric floor tiles, for all four sides

A tile drawn for one view looks wrong when the floor is turned by a quarter: each pixel, square before, is then four times as wide as high. There is nothing to match here and no anchor to set, as the projection is known. The model is written once, and all tiles of a game go through it. [Tiles with teeth](format.md#tiles-with-teeth) has it to copy, and says why it is so.

1. **Look at the picture**: is it cut out along the steps of its edge, with nothing around it? The steps have to be those of the art, as they are what fits into the neighbours.
2. **Two models of one square that stands on its corner.** One for the view it was drawn in, with the part's `turn = -45`, and one from aside, with `turn = 45` and `straighten = { tall = 2, each = true }`. Both have the same picture and projection, and `overhang = true` for their face.
3. **Put the corners of the face on corners of pixels**, by `origin`: for 32 x 16 that is `[16, 8]`, though the art itself may lie half a pixel lower.
4. **`[[show]]`** has each model twice: as drawn `around = [-90, 0]` and `[90, 180]`, from aside `[0, 90]` and `[180, 270]`.
5. **Check it in numbers**, with `show` and `judge`. For a tile of 32 x 16 both textures are 32 x 16 as well, nothing is open, `lost` is 0 %, and both `outline` numbers are 0.0 %. The density is 1.00 as drawn and 0.50 from aside.

| What one sees | What is wrong |
|---|---|
| `lost` about 50 % from aside, and dashes two pixels wide | `each` is missing |
| `open` about 19 %, along the edges | `overhang` is missing |
| `outline` some percent as it was drawn, on both sides | `origin` is half a pixel off |
| a texture of 23 x 23 from aside | `tall = 2` is missing |
| a density of 1.00 from aside | the part is turned as in the other model |

Then export one and lay it beside itself, each 16 to the side and 8 down from the one before: every place has to belong to one tile and one only. A thin line may come out dotted in one of its two directions. That is the price of having every pixel once, and no mistake.

## Flat floors in perspective

For games in which one stands on squares and turns by quarters. **Try the simple way first**: one tile, shown four times, each a quarter further ([sample](../samples/floor.toml)). For grass, earth and rough stone that is all it takes. What follows is for floors on which one sees that pixels are squashed and run together with the distance, such as slabs, planks and marble.

The best picture of a floor is the square right ahead. So take that one, or whatever stands for the floor, and lay it everywhere, as far as one likes. The rows the art has further away are of no use: they have too few lines, and are seldom in the same perspective. What is left to do is to make its pixels even on the screen, at any distance: while drawing, in a shader, or before, in the textures. Both look alike.

| | In a shader | In the textures |
|---|---|---|
| The engine | needs a shader of its own for such faces | any |
| Textures | one for each tile | one for each place in the view |
| Moving | anywhere, turning too, sharp all the time | from square to square, by quarters; fading on the way |
| When the camera changes | nothing | all are made anew |

**Either way, first the tile**: a face of 1 x 1, near edge at z = 0, with the square ahead laid on it, and a `density` of about 8 texels to a drawn pixel, as its pixels are slanted.

**How large the blocks are** is the one thing to choose, as part of a drawn pixel right ahead. Whole: quite even, but soft. **Half**: sharp, and still even; begin with that. A quarter: sharper, and slants begin to show, which some floors bear well. Always an exact part, and at least two pixels of the real screen, or there is nothing left to be straightened.

### In a shader

Export the tile as it is, without `straighten`, lay it on the floor, and draw it with this (WGSL). It knows nothing of the camera or the game, and does for any flat face, such as walls and ceilings:

    // One colour for each square block of the screen, `block` pixels wide: the mean of what lies under it on this face.
    // `at` is the builtin position, `uv` the place on the texture. The face has to be flat; nothing else has to be known.
    fn straightened(tex: texture_2d<f32>, smp: sampler, at: vec4<f32>, uv: vec2<f32>, block: f32) -> vec4<f32> {
        // These change evenly over the screen, in perspective as well, so they are known at any place around.
        let here = vec3(uv * at.w, at.w);
        let across = dpdx(here);
        let down = dpdy(here);
        let corner = floor(at.xy / block) * block;
        var sum = vec4(0.0);
        for (var i = 0; i < 16; i++) {
            let there = corner + (vec2(f32(i % 4), f32(i / 4)) + 0.5) / 4.0 * block - at.xy;
            let p = here + across * there.x + down * there.y;
            sum += textureSampleLevel(tex, smp, p.xy / p.z, 0.0);
        }
        return sum / 16.0;
    }

- **16 places for each block** and their mean, not only its middle: that is what keeps thin joints whole. It needs a texture that is finer than the art, which is what the `density` of about 8 is for.
- **`block`**, in pixels of the screen: how wide a drawn pixel right ahead is there, times the part one has chosen, rounded to a whole number. It is the same for all of the view: sizes that change with the distance show a border where they do.
- **`uv`** goes on evenly over the face. If the texture repeats, let the sampler do that and not `fract`. If each square is a face of its own, a block at its edge takes a little from the other end of the texture, which is where its joint is as well.
- **If the original lays another floor for each direction**, fade from one to the other in the middle of a turn. A second texture drawn for that direction has more detail, too.

### In the textures

1. **Straighten it for all places** in the view, [into a projection](format.md#into-a-projection):

        impure export floor.toml OUT --straighten 'angle=90,eye=[high,before],focal=255,tall=1.2,size=2,fine=3' --places 3x2

   Here that is up to three squares ahead and two to each side, each in a folder such as `OUT/2_-1`. `eye` is how high it is above the floor, and how far before the near edge of the square right ahead. `focal` is how many pixels wide a square would be at distance 1: its width in the art at any place, times how far that is away. 170 wide at 1.5 is 255. `size` is the part of a drawn pixel: 1 for whole blocks, 2 for half ones, 4 for quarters. All of a row are equally large, and only as large as it takes there.
2. **The game lays them out**: for each square the texture for where it is, seen from the spot one stands on. If the original turns every other row over, that is the texture for the other side, mirrored. Turn over nothing by chance, or two kinds of stone become four.
3. **During a step** it fades from the textures for one spot to those for the next, in the middle half of the step. On a turn it lays them anew for the new direction, at 45 degrees and quickly.

In the library:

    let ahead = Straighten { angle: 90.0, eye: Some([high, before]), focal: Some(255.0), tall: Some(1.2), size: 2.0, fine: 3, ..Default::default() };
    let places = ahead.places(3, 2);
    let ways: Vec<Straighten> = places.iter().map(|p| p.how).collect();
    let textures = impure::export::resolve_each(&Impure::of(model), &ways)?;    // one for each of `places`

**The eye is part of what is baked**: keep its numbers in one place, by name, and make the textures anew when the camera changes. A few degrees up or down, or an eye that is a little higher, do not matter much. A texture made for quite another angle does.

With `mix` it is softer; without, every pixel is a colour that is there. `fine` is how many texels each block has at least: more make its edges cleaner, and take room. A floor of five squares by five takes about 5 million texels with half blocks and `fine = 3`.

### Only if it is needed

- **Joints that do not meet.** Artists seldom kept to one perspective, so drawn joints are often some pixels beside where the law of the view has them. Cut the tile out by its four corners, or each of its stones, as a model of its own whose `aside` begins at how far the eye is to the right of its middle: `{ kind = "corners", face = "top", places = [...] }`, in the order of the face's own, with the places in the middle of the joints. Do not read them off by eye either: take the darkest pixels along a joint, lay a straight line through them, leave out what strays, and look where the lines cross.
- **Joints that vanish** across the view, a square or two ahead: lay a made picture of one colour over the joint, half of it at the near and half at the far edge, with `weight = 9999` and `keep = 0.3`. The same for a joint that is drawn unevenly. Cleanest is to do so on all four sides, and to cut the tile out only within its joints: a drawn joint is thicker at the far end of the tile than at the near one, and would stand out beside the new one, or show the steps it was drawn with as soon as the tile comes near. Then the corners are those of what is within, moved outwards by half a joint.
- **A tile that is brighter at one end**: `gradient`. Darkness with the distance belongs into the game, as a smooth falloff. One brightness for each square shows as a step at each row.
- **The far end of the tile is coarse** when it lies at one's feet. The art often shows the far part of the square one stands on, much finer. Lay it on as a second picture with corners of its own, most of them below the picture; mirrored with the filter `mirror` if light and dark take turns, with the places counted in the mirrored picture; and as bright as the first, by the `tone` in `show`. Where the two meet, `pick = { margin = 0, patch = 0, fade = 0.07, grain = 1 }` hides the line. A wide fade costs the detail one has the second picture for.

| What one sees | What is wrong |
|---|---|
| slanted pixels that run together | no `eye`, or that of another place; blocks that are too small |
| all of it is blurred | blocks as large as a drawn pixel, or no exact part of one |
| pixels of other sizes from square to square | `focal`, or the `eye` of another row |
| two kinds of light stone | mirrored by chance and not by the row |
| each square faintly twice during a step | the game turns the whole view over on every step, and the tile is not even within itself. That cannot be helped |
| moss and speckles become stripes, beside one and at one's feet | the art has few lines in depth. That cannot be helped either |
| a second copy that `show` does not list | its corners go round the other way. Use the filter `mirror` |
| a line across a stone, coarse on one side of it | `fade` and `grain` are missing |

**To check it**, draw the floor through the camera of the game, one sample in the middle of each pixel, with the horizon on the border between two. Then nearly every pixel lies on one colour only; with `aside` the wrong way round nearly none does. Do not use the projection of the art for that: beyond the first row it may be no camera at all. And keep the way the game had before switchable, to compare the two side by side.

What to choose differs from floor to floor. The numbers here are a place to begin.

## What not to trust

- **How well a picture agrees with itself.** `redraw` compares it with a model that was made from it. That is best where nothing was done at all.
- **One number alone.** Few pixels apart with a wrong outline is still wrong.
- **A fold**, which `judge` reports: two anchors close to each other pull in different ways. One of them is wrong. If it says `turned` as well, that is why: a line has its places in the other order in `at` than in `on`.
- **Anchors on one flat face** cannot tell from which side it was drawn. `fit` leaves the angles alone then.
