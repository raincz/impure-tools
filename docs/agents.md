# Working without a window

For a program, or an agent that can look at pictures, that is to find how pictures lie on a shape. Everything is done by editing the model's file ([format.md](format.md)) and by these commands; the library has the same as `look`, `judge`, `fit` and `edit`.

    impure look MODEL OUT.png picture NAME [L T R B]    # the file's pixels, with a grid to read `at` off
    impure look MODEL OUT.png face NAME [PICTURE]       # a face's texture from 0 to 1, to read `on` off
    impure look MODEL OUT.png from YAW PITCH            # the model from there
    impure look MODEL OUT.png from 0 35 --step ahead=0.4  # the same in the middle of a movement
    impure look FILE OUT.png eye --step ahead=0.4       # the whole file as who stands in it sees it, or at that moment of a step
    impure judge MODEL                                  # where it does not agree, in numbers
    impure kinds MODEL PICTURE --write                  # is it a plane or a perspective? the best is put into the file
    impure fit MODEL PICTURE --write                    # where the picture was drawn from, put into the file
    impure where MODEL PICTURE X Y                      # a pixel: on which face, and where
    impure where MODEL PICTURE FACE U V                 # a place on a face: from which pixel
    impure duplicate MODEL PICTURE --mirrored           # for the other half of what is even
    impure look MODEL OUT.png --straighten size=2,mix   # as if the model said so, to compare
    impure unfold MODEL FACE OUT.png                    # do lines go on across the edges?
    impure cut MODEL PICTURE PART --from top --within 0.07 --write   # sheets cut along what is dark, as masks
    impure look FILE OUT.png eye 0 0.39 1 --repeat 5x4  # a model of one square, laid all over, from the eye of the game
    impure depth MODEL PICTURE SHEET top X Y --write    # a sheet to where its edge is drawn at that pixel
    impure sides MODEL PICTURE 2                        # from behind as well, for what looks the same there; 4: from all sides
    impure look MODEL OUT.png tiles FACE 3x3 rows       # do the edges of a tile meet, with every other row mirrored?

`look` also prints the corners of every face, with the place in the picture each is taken from now. `--plain` leaves out all that is drawn over the art. Of what has [several frames](format.md#several-frames) it shows the first, or `--frame N`.

A file with several models is worked on one by one: `FILE.toml:NAME` wherever MODEL is said. Without the name `look ... from` shows all of them together, as they are wired.

**Before any long work, say in one sentence what you are about to make**, and show a first picture of it: which picture goes on which shape, which way that faces, and from where it is seen. Whoever knows the game sees at once if that is wrong. Numbers get better with every round; a wrong idea of the thing does not, and most time is lost there.

**Numbers are measures, not verdicts.** `lost`, `density`, `tone` and `worth` say how much, and what is good depends on what one wants. What may be a mistake is said in words.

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

**Either way, first the tile**: a face of 1 x 1, near edge at z = 0, with the square ahead laid on it, and a `density` of 3 or 4 texels to a drawn pixel where these are smallest (more looks the same, and takes time by the square), as its pixels are slanted.

**How large the blocks are** is the one thing to choose, as part of a drawn pixel right ahead. Whole: quite even, but soft. **Half**: sharp, and still even; begin with that. A quarter: sharper, and slants begin to show, which some floors bear well. Always an exact part, and at least two pixels of the real screen, or there is nothing left to be straightened.

### In a shader

Export the tile as it is, without `straighten`, lay it on the floor, and draw it with this (WGSL), with a sampler that takes the nearest texel. It knows nothing of the camera or the game. **It is for one kind of tile, laid all over a floor or a ceiling**, as one size of blocks has to do for all of it. As a filter for everything in view it was tried in a game and did not work out: each face has drawn pixels of another size, that size changes over the face, and where the size of the blocks changes one sees it.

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

- **16 places for each block** and their mean, not only its middle: that is what keeps thin joints whole. It needs a texture that is finer than the art, which is what the `density` of 3 or 4 is for.
- **For dotted art**, such as speckled grass, the mean makes grey out of the dots. The textures are better there: without `mix` they choose a colour that was drawn.
- **`block`**, in pixels of the screen: how wide a drawn pixel right ahead is there, times the part one has chosen, rounded to a whole number. It is the same for all of the view: sizes that change with the distance show a border where they do.
- **Only where it is needed.** What was drawn straight on needs none of this, and most faces do not. `drawn` in the [exported file](format.md#what-comes-out) tells which: if a drawn pixel takes up as many texels across as down it is square on the face. It says how large that is only on the whole, which is too little to choose the size of blocks at each place by it.
- **A square never changes while one walks.** Many originals turn their whole view over on every step, to hide that it is always the same picture. That works from step to step, but not in between: light and dark stones would fade into each other each time. So decide once, by its place on the map, whether a square is turned over, and never by where one stands. In half of all squares that is the other way round than the original has it there, which nobody sees.
- **`uv`** goes on evenly over the face. If the texture repeats, let the sampler do that and not `fract`. If each square is a face of its own, a block at its edge takes a little from the other end of the texture, which is where its joint is as well.
- **If the original lays another floor for each direction**, fade from one to the other in the middle of a turn. A second texture drawn for that direction has more detail, too.

### In the textures

#### First check: the same view twice

Do this before anything is tuned, and again whenever something looks wrong:

    impure look FILE OUT.png eye --angle 47 --size 1280x960

It prints where the eye is in the file, and draws what is seen from there, as *Walk* in the editor does. **Draw the same in the game**, from the same spot with the same angle and size, without darkness, and compare the two pixel by pixel. Where they are the same but for edges, whatever is still ugly is in the file. **Where they differ, the fault is in the game, and no change to the file mends it.** Mostly it is the eye: a little too high or too far back, and all squares still lie in the right place, but the pixels beside one lean. It is easily taken for a question of blocks, filters or mirroring. `--step turn-left=0.4` compares a moment of a movement, and `--mirrored` a spot that is turned over.

**A model of a single square**, which the game lays wherever it belongs, such as sheets of grass or rubble: `impure look FILE OUT.png eye 0 0.39 1 --repeat 5x4` lays it on all squares of the view, five ahead and four to each side, seen from where the eye of the game is in the space of that square. All squares are alike then: what the game turns over, moves forward or cuts at a wall is not in it.

The angle is from the upper edge of the picture to the lower one, and the horizon is in the middle. A game that shows it elsewhere draws a higher picture and cuts it.

#### The recipe

One file with two models: the tile, which is only a [picture for the other](format.md#pictures-from-another-model), and a grid with a face for each place in the view, that [one eye](format.md#one-eye-for-a-whole-model) sees. The example there is a small one.

1. **The tile** has no `straighten`, and is in no `[[show]]`.
2. **The grid** is a mesh with a face of 1 x 1 for each square: up to three ahead and two to each side do, beside the row one stands on. The near edge of the square right ahead is at z = 0. **Call the faces `d.l`**: so many squares ahead, 0 for the one that one stands on, and so many to the right, below 0 to the left, such as `0.-1` or `3.2`. The library does not ask for these names, but games do find their squares by them. **A floor's texture has the far edge at its top, a ceiling's has it at its bottom**; both have the right side to the right. That is so in whatever order the corners are given; `Face::frame` tells it.

        straighten = { eye = [0, high, before], focal = 255, tall = 1.2, size = 2, fine = 3 }

   `high` is how far the eye is above the floor, `before` how far before that edge. `focal` is how many pixels wide a square would be at distance 1: its width in the art at any place, times how far that is away. 170 wide at 1.5 is 255. `size` is the part of a drawn pixel: 1 for whole blocks, 2 for half ones, 4 for quarters. With `mix` it is softer; without, every pixel is a colour that is there. `fine` is how many texels each block has at least: more make its edges cleaner, and take room. `tall` here is that of the screen's pixels. The file itself stays without a `tall`, or 1: then the tile has square texels. Only if its pictures are placed by a law that needs it, such as `steps`, the file has it as well; so a model that is copied into another file has to take that along.
3. **Which squares are turned over** is for the grid to say: the same tile twice, once with the filter `mirror`, each with its `shows`. Look at the art for what goes on across the edges; often it is every other row, or none. Turn over nothing by chance, or two kinds of stone become four.
4. **Export it once**: a texture for each face. Four rows of five take about 6 million texels with half blocks and `fine = 3`, and a second or two. `show` calls most of a far square `lost`: that is what distance does, and no error. If a note says that something is open in a model that only others have pictures from, look at whether the grid is open as well; only then it matters.
5. **Say how the grid lies for the next spot**, once for each movement: a `[[show]]` of the same grid with [`step`](format.md#during-a-step), `at` one square on. A step ahead or back has `mirror = true` if every other row is turned over: then the whole grid is its own mirror image from there. A step aside has not. Nothing is baked twice for it. **A turn** is around the middle of the square one stands on, not around the eye behind it: `turn = 90` with `at = [-0.5, 0, 0.5]` to the left, `-90` with `[0.5, 0, 0.5]` to the right. **It is mirrored as well**, whatever the rows do: the pattern is laid anew for the new direction then, so that is free to choose, and only so does a light stone right in front of one stay light, and a dark one dark. `during = [0.35, 0.65]` is good for a turn. At once one sees a jump if the turn is slow; if it is quick, that does as well. `impure show` tells how many squares come where another one goes; those that do not are at the edges. It also says if entries of one word do not agree about `mirror`: such a floor and ceiling belong into two files.
6. **The game** says the word and how much of the movement is done, and draws each square by how much of it is there: `Scene::much_during`, or `blend_during`, which draws it. It keeps one yes or no for each floor and ceiling, whether all of it is turned over, and changes that with each movement that turns it over, which `Way::mirror` of `object::ways` tells: here those whose `[[show]]` says `mirror`. So each square stays what it is while one walks. While it is yes, all is drawn mirrored, with the word for the other side. **Lay the grid on by two rows** with `scene.endless(2)` when the game loads: it takes no more textures. Without it the farthest row jumps in as a step ahead begins, and corners are empty during a turn. *Walk* in the editor always lays it on, so it does not show that.

**The part at one's feet** is often drawn finer than the far end of the square ahead. In every square it would be a faultline. So make a second tile with it, for the row one stands on only; `fade` and `grain` soften where it begins. As it comes in during the step it is another drawing of the same stone. Later than the middle of the step one sees large blocks for longer, earlier both drawings at once. `late` of the model is for that, such as from 0.6 to 0.95.

A tile that is made in another way, and only has to be straightened for each place, needs no grid: `--straighten 'angle=90,eye=[high,before],focal=255,tall=1.2,size=2,fine=3' --places 3x2`, or `Straighten::places` with `export::resolve_each` in the library. Each place is by itself then, and pixels do not go on across edges.

**Drawing them**: read the nearest texel, one by one, and take the mean of several places of a pixel of the screen if edges are to be smooth. Not the smoothing of the graphics card, also not the anisotropic one: beside one a pixel of the screen lies on the texture as a long slanted sliver, and it smears along that. If all are packed into one picture, use several rows: twenty side by side are soon wider than a card allows.

**What grows over its square**, such as grass over the edge of a road, brings its overhang along: [below](#a-patch-that-grows-over-its-edges).

**A game that shows less of the nearest square than a true camera would** cannot say so by the eye. Make the faces of that row as short in the model as the game shows them; all else is as before.

**A second frame**, as of water, cannot be part of a tile, as only what stands still can be a picture of another model. Make a file for each frame.

**The eye is part of what is baked**: a game with eyes of several heights needs one export for each; keep its numbers in one place, by name, and make the textures anew when the camera changes. A few degrees up or down, or an eye that is a little higher, do not matter much. A texture made for quite another angle does.

**Other floors** change little of this. All of them need the tile and the grid.

- **Slabs**: joints made anew and stones cut out one by one, below. The rows that are turned over are part of the grid.
- **Planks, with another picture for each direction**: two files with the same grid, one for north and south, one for east and west. In a turn the game goes over from one to the other.
- **Rubble, earth, moss**: no joints, and corners from the law of the view, not from the art. Turn over no rows; only turns mirror.

### A patch that grows over its edges

Grass, moss, snow or sand that hangs over the road beside it. **Every square has its overhang on all sides, always**, as the art mostly has it, and nobody works out edges and corners. It is laid in two layers, and **the squares themselves lie over all overhangs**. So a patch of any shape comes out right by itself: where two squares of grass meet the overhang is covered, and at the edge, around corners, in holes and where squares touch only by a corner it is seen.

    [[show]]
    model = "road"
    [[show]]
    model = "overhang"
    [[show]]
    model = "grass"             # the later one is on top, so squares lie over overhangs

    [[model]]
    name = "wide"               # one square with all that hangs over: 0.3 more on each side
    density = 512
    [[model.part]]
    shape = { kind = "mesh", points = [[-0.8, 0, 0.8], [0.8, 0, 0.8], [0.8, 0, -0.8], [-0.8, 0, -0.8]], faces = [
        { name = "top", polygons = [[0, 1, 2, 3]], sheet = true },
    ] }
    [[model.picture]]
    file = "grass.png"
    scene = true
    projection = ...            # of the view, as for any tile

    [[model]]
    name = "square"             # the same picture on just the square, from -0.5 to 0.5, and no sheet
    ...

    [[model]]
    name = "overhang"           # a face of 1.6 x 1.6 around the middle of each square of the view, each a sheet
    density = 512               # and no `straighten`, see below
    ...
    [[model.picture]]
    model = "wide"
    projection = { kind = "face" }

    [[model]]
    name = "grass"              # the grid as always, a face of 1 x 1 for each square
    straighten = { eye = [0, 0.4, 1.8], focal = 200, tall = 1.2, size = 2, fine = 4 }
    ...
    [[model.picture]]
    model = "square"
    projection = { kind = "face" }

- **It is the order of `[[show]]` that decides, not `weight`.** Weights choose between pictures on one face. Here faces of different squares lie on each other.
- **No picture has to be repeated beyond its edge**: the face is larger than the square, and has what the art has there. How much larger: as far as the longest blade reaches. More does no harm.
- **Where the art has no fringe on one side**, mostly the near one, as the window cuts it off, lay the same picture on `wide` and `square` once more with `turn = 180` and `weight = 0`. It fills only what the other leaves open, with the fringe of the far side. Or take the near end of the square one further on, if that is drawn whole: that is a fringe somebody drew for just this side.
- **Turned over** are both layers alike: a square and its overhang always have the same `mirror`. All of [the recipe](#the-recipe) above, with steps and turns, holds for both.
- **In the game**: the grass has a texture for each square of the view, the overhang one for all of them, so of that a single square is enough to export. The map says which squares have grass. Draw the ground, then the overhangs of all these squares, then the squares themselves, all in one plane, by order and not by height, or they flicker. Where two overhangs lie on each other any order will do, if it is always the same for the same two squares of the map. An overhang ends at a wall, which only the game knows. **Or lay only strips**: the part of `overhang` that is beyond the square, side by side and corner by corner, and only on neighbours without grass and without a wall between. Then nothing has to cover anything, and it takes a look at the map for each side.

**How to straighten the overhang.** Its outline is seen against the road, so that has to keep still while one walks. Within grass nobody sees such a thing. In this order:

1. **In the shader, row by row: the best one**, and in use. `overhang` has no `straighten`, so there is one texture for all places. While drawing, the middle of each row of drawn pixels keeps its place on the ground, and the rest of that row is tilted around it, so that its pixels stand upright on the screen:

        x = how far the place on the ground is to the side of the eye, to the right
        here, middle = how far ahead of the eye that place is, and the middle of the drawn row it lies in
        read the texture in the middle of that row, moved to the right by x * (middle / here - 1)

   So the outline stays where it is, nothing crawls, and pixels are upright in all columns. It goes by the eye at that moment, so there is nothing to fade in a step. In a turn the overhang is laid anew for the next quarter and fades, as the grass does. Several places for each pixel of the screen, read one by one, as with the grass. The game has to know where on the texture each drawn row begins: that is where `Texel::pixel[1]` changes from one line to the next in what `remap` makes of `wide`, before anything is exported.
2. **Without such a shader, as it is**: no `straighten` either. The teeth keep still, and pixels lean to the side of the view, as in the art.
3. **With the same `straighten` as the squares**, if the ground beside it is as restless as the grass. Its pixels are even, but it is made for each place, so in every step some of its teeth change their form while one fades into the other: some 5 % of it was measured. Against a plain road that looks like crawling.

To see the last two without a game, make a file with a road straight ahead and grass on both sides: it is the same after a step ahead, so it can have `step = "ahead"`, and *Walk* or `look FILE OUT.png eye --step ahead=0.5` shows it.

### Only if it is needed

- **Joints that do not meet.** Artists seldom kept to one perspective, so drawn joints are often some pixels beside where the law of the view has them. Cut the tile out by its four corners, or each of its stones as a face of its own in one more model, whose faces are then laid side by side as the tile: `{ kind = "corners", face = "top", places = [...] }`, in the order of the face's own, with the places in the middle of the joints. Do not read them off by eye either: take the darkest pixels along a joint, lay a straight line through them, leave out what strays, and look where the lines cross.
- **Joints that vanish** across the view, a square or two ahead: lay a made picture of one colour over the joint, half of it at the near and half at the far edge, with `weight = 9999` and `keep = 0.3`. The same for a joint that is drawn unevenly. Cleanest is to do so on all four sides, and to cut the tile out only within its joints: a drawn joint is thicker at the far end of the tile than at the near one, and would stand out beside the new one, or show the steps it was drawn with as soon as the tile comes near. Then the corners are those of what is within, moved outwards by half a joint.
- **Two pictures joined within a tile**: join them at a line of the art, where one drawn row ends and the next begins, and not at a round number of the square. Otherwise a row is left there that is a third as high as those beside it, and one sees that at once, however alike both pictures are.
- **Combs**, teeth of single blocks along a drawn line: blocks lie about half on one side of it and half on the other, and each decides for itself. `mix` takes them away and is softer; another `size` moves them, such as 1.5 instead of 2.
- **A spot that looks odd**, such as a stone that catches the eye in every square, a smear, or a coarse corner: lay the same file on once more as another picture, moved to where it has something better, with a `crop` around only that piece and a high `weight`. It is a crude way to clone and heal, with nothing but the art's own pixels, and mostly better than another filter. There is no rule for it: make one patch, show the tile laid out several times, and let whoever judges it say whether it is gone.
- **A tile that is brighter at one end**: `gradient`. Darkness with the distance belongs into the game, as a smooth falloff. The `gain` at both ends of the gradient is what was taken out, and so what the game has to put back. One brightness for each square shows as a step at each row.
- **The far end of the tile is coarse** when it lies at one's feet. The art often shows the far part of the square one stands on, much finer. Lay it on as a second picture with corners of its own, most of them below the picture; mirrored with the filter `mirror` if light and dark take turns, with the places counted in the mirrored picture; and as bright as the first, by the `tone` in `show`. Where the two meet, `pick = { margin = 0, patch = 0, fade = 0.07, grain = 1 }` hides the line. A wide fade costs the detail one has the second picture for.

| What one sees | What is wrong |
|---|---|
| slanted pixels that run together | no `eye`, or that of another place; blocks that are too small |
| pixels lean only beside one, and all squares are in the right place | the game's eye is not that of the file: [compare](#first-check-the-same-view-twice) |
| all of it is smeared along slants | the graphics card smooths the texture |
| all of it is blurred | blocks as large as a drawn pixel, or no exact part of one |
| pixels of other sizes from square to square | `focal`; or, place by place, the `eye` of another row |
| two kinds of light stone | mirrored by chance and not by the row |
| the pattern dissolves in the middle of a step, and light and dark have changed places after it | each square is turned over by where one stands. It has to stay as it is in the world |
| moss and speckles become stripes, beside one and at one's feet | the art has few lines in depth. That cannot be helped either |
| grass ends at the road as if cut with a knife | [the overhang](#a-patch-that-grows-over-its-edges) is missing, or on one side the art has none |
| blades of the next square lie across the grass | the overhangs are drawn after the squares: they belong before them in `[[show]]` |
| a second copy that `show` does not list | its corners go round the other way. Use the filter `mirror` |
| a line across a stone, coarse on one side of it | `fade` and `grain` are missing |

**To judge the tile itself**, lay the whole grid out and look at it from above and from far away: every fault is there many times, in two directions, and becomes a pattern. When none springs to the eye it is good enough; darkness hides the rest.

**To check it** in the game, begin with [the same view twice](#first-check-the-same-view-twice). Draw the floor through the camera of the game, one sample in the middle of each pixel, with the horizon on the border between two. Then nearly every pixel lies on one colour only; with `aside` the wrong way round nearly none does. Do not use the projection of the art for that: beyond the first row it may be no camera at all. And keep the way the game had before switchable, to compare the two side by side.

What to choose differs from floor to floor. The numbers here are a place to begin.

## Cut-outs in sheets

For what has no surface: rock, rubble, grass. Flat sheets, one behind the other, each with a piece of the picture, that move against each other when one passes by. This is the part that is most often understood wrong, so first answer three questions, **in words, to whoever asked for it**:

1. **From where is it to be seen like that?** Rock beside a path: walking along it. Rubble on a ceiling, grass: looking ahead, in all four directions.
2. **Which picture was drawn for that?** Always the one from just there. For the wall beside a path it is the narrow piece at the edge of the view, **not** the wall's front.
3. **Which way do the sheets face?** Always towards who looks from there. So they stand **across** the wall and out of it, like pages of a book, **not** parallel to it. From the ceiling they hang across the view.

So for a wall on the left of the path that goes away along -z: the wall lies at x = -0.5, and its sheets are upright, face +z, reach from x = -0.51 to -0.42, and stand at several z behind each other.

Then:

1. **The model**: the wall, ceiling or ground itself, plain behind the sheets, and the sheets as faces with `sheet = true`, the nearest first. Three to five for a square. They stick a little into what they stand on.
2. **The picture** on all of them at once, placed as the game draws it: the projection of the view, `scene = true`. A piece that the game draws at some place of the screen goes there with `frames = [{ file = "piece.png", at = [19, 14] }]`.
3. **Where each sheet stands** is said by the art, and not by even distances: where a stone or a row of stones begins, there is a dark seam, and the place where that meets the floor, the ceiling or the wall is how far away it is. Find that pixel in `look ... picture`, and `impure depth MODEL PICTURE SHEET top X Y --write` puts the sheet there; `bottom` for what stands, `left` or `right` for what is held at a wall.
4. **Cut**, when all of them stand where they should: `impure cut MODEL PICTURE PART --from top --within 0.07 --write`, with the same edge. Each sheet gets a [mask](format.md#a-mask) along what is dark. **Do not spend time on exact cuts, and do not write masks by hand**: standing still any cut looks like the picture. One round, then show it, and say that whoever asked can correct it with the brush in the editor, in both directions. If a line is told to be straight, let it reach further once, and leave the rest to them. **Never take out a mask that is there** to make it anew without asking: somebody may have worked on it.
5. **From where it is shown**, with `[[show]]`. A wall: the sheets for who looks along it, its front picture for who faces it, changing at about 60 degrees from the front. For the wall on the other side the same model with `mirror`. Ceiling and ground: four times, a quarter further each, with a `fade`.
6. **Look at it** from the picture's own place: it has to be the picture. That says nothing about the depths. So then from aside, `look FILE OUT.png from 20 5` and `from 40 5`, and in the game, walking past it. A still picture from the front shows nothing of what this is for.

| What one sees | What is wrong |
|---|---|
| facing the wall it is in layers, and along it one sees spikes and thin edges | the front picture on sheets parallel to the wall: begin again with question 2 |
| straight lines through the middle of stones | sheets at even distances, not where the art has its seams; or no mask on them |
| bands of the plain ceiling between two rows | the nearer row hangs too little for how far the next one is behind it, see [shapes.md](shapes.md#rubble-on-a-ceiling) |
| it flickers where two squares meet | sheets wider than their square lie in one plane with those of the next. Every other square has to have them a little further forward, which is for the game to do |
| a sheet hangs in the air before one, or in one's face | the copy of it in the nearest square. A model that is laid in every square has to be looked at there as well, and behind one |
| sheets stick out of a wall, or past the end of the grass | they reach over the edge of their square to hide the seam, and there the neighbour is something else. The game cuts them there |
| a slant at the upper or lower end of a sheet | the drawn piece ends there. The same file once more with `weight = 0`, moved some pixels, fills it |
| the near wall is coarse bands | the piece from aside has few pixels along the wall; show the front picture sooner |
| the game complains about open textures | a sheet is open where nothing is, and that is meant: `Face::sheet` |

## What not to trust

- **How well a picture agrees with itself.** `redraw` compares it with a model that was made from it. That is best where nothing was done at all.
- **One number alone.** Few pixels apart with a wrong outline is still wrong.
- **A fold**, which `judge` reports: two anchors close to each other pull in different ways. One of them is wrong. If it says `turned` as well, that is why: a line has its places in the other order in `at` than in `on`.
- **Anchors on one flat face** cannot tell from which side it was drawn. `fit` leaves the angles alone then.
