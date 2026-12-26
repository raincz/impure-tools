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

## What not to trust

- **How well a picture agrees with itself.** `redraw` compares it with a model that was made from it. That is best where nothing was done at all.
- **One number alone.** Few pixels apart with a wrong outline is still wrong.
- **A fold**, which `judge` reports: two anchors close to each other pull in different ways. One of them is wrong. If it says `turned` as well, that is why: a line has its places in the other order in `at` than in `on`.
- **Anchors on one flat face** cannot tell from which side it was drawn. `fit` leaves the angles alone then.
