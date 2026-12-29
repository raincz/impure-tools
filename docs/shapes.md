# Shapes and cut-outs

What the pictures of old games turn out to show, and ways that worked to make it solid. The library should come to do all of them. "Hand" says what a person has to find out; that is what the tool should make easy.

| Thing | Shape | Pictures | Way | |
|---|---|---|---|---|
| [floors](#floors) | plane | one or two, in perspective | straightened | built |
| [gable roofs](#gable-roofs) | prisms, crossing | several, from different distances | flat, one completes the other | built |
| [arches, doors, windows](#arches-doors-windows) | frame of blocks | front | front folded around the edge | `relief.rs` |
| [linings](#linings) | bent sheet | from aside | unrolled; the same picture turned over for the other half | built |
| [metal frames](#metal-frames) | frame of blocks | front and side | inside from the side view | |
| [holes](#holes) | rim and shaft | one, in perspective | cut apart | |
| [ladders](#ladders) | posts and rungs | front and side | solid | `solid.rs` |
| [trees](#trees) | sheets | front and side | later | |
| [ragged rock](#ragged-rock) | sheets across the wall | the wall seen along it | cut along what is dark, as masks | built |
| [rubble on a ceiling](#rubble-on-a-ceiling) | sheets across the view | the ceiling ahead | the same, held at the top | built |
| [things on a wall](#things-on-a-wall) | none | front and side | by direction | |
| [chests](#chests) | block | four sides | one each | next |

## Floors

In many games everything is smaller by one factor *s* with each step. With *d* steps ahead, *a* units aside, *p* pixels to a unit at the first step, the eye *e* units above the floor, and pixels *t* times as high as wide:

    size = p * s ^ d
    x    = middle  + a * size
    y    = horizon + e * size / t

This is not a true perspective, in which size goes with 1 / distance. Turn it round and every point of the floor has its place in the picture. Measured sizes often keep to no factor exactly; then a list of them is better.

- **Density**: several times fewer pixels in depth than across, always. A floor often still works with that; a ceiling, seen flatter, becomes streaks.
- The window may cut off the near part of one's own square; the same tile one step further on is whole. *Two pictures, one shape.*
- Pixels upright in the picture come out slanted beside the middle.

## Gable roofs

Two gable roofs of the same height that cross over a square. With u and v from 0 to 1 over it:

    tent(t) = 1 - |2t - 1|
    height  = eaves + (ridge - eaves) * max(tent(u), tent(v))

- The nearest picture is the finest, but the window cuts off its tip. One from further away has it.
- **Hand**: a dark box beside a gable is not a face but the slope of the crossing roof. Test: a ridge half a step further back must be drawn at s ^ 0.5 of its height above the horizon.
- Measure the slope in the art, not at the model's edge.

## Arches, doors, windows

The front picture has no depth: a frame of stones around an opening.

- **Frame**: the ring around the opening, as wide as where brightness changes most.
- **Depth**: less than drawn, as the front of a stone has only so many pixels for its side.
- **Sides**: the pixels of the front, folded over the edge. So stones go around the corner, joints in line. Lit by direction, darkest from below.
- The picture may have the inner side painted in, as a dark band. That is not a part of the front; it only tells how dark the side has to be.
- Outlines of pixels go in steps. Light and joints have to follow the even line below them, or each step shows.
- The front is made of rectangles, not cut out by what is see-through, or a line of the background shows at a slant.
- Gaps under doors and between bars stay open.

## Linings

The inside of an arch is drawn only in the view past it, and only its further half. An arch of the right size, its edges where the picture has them, is all it takes; the lining is then one sheet with every stone in its place, and the nearer half comes from the same picture, turned over and attached from the other side, if the thing is known to be even.

- In the view past it the nearer post hides the back of the further lining. So that view says how thick the wall is at least; for more, ask the front view. What is hidden stays open or is filled.
- If a drawn edge lies beside the model's although the sizes fit, suspect the projection within a step before the shape: by a factor or in true perspective makes a large difference close by.
- Fit with the empty parts of the pictures counting as empty (a `crop`, not `piece`), or nothing says where the shape ends.

## Metal frames

The same frame, but the inner side is a picture of its own: a strip of the view from aside, straightened. Bars in it are the difference between two pictures, with and without; every pixel of a bar gets thickness.

## Holes

Drawn in perspective: a rim, and walls of a shaft. Rim and one wall are cut out and put on a model: a flat rim, four walls going down, black at the end. Laid on the floor as drawn it would have its perspective twice.

## Ladders

Front and side view with the same lines. The front says where there is wood, the side how thick it is at each height. Runs of equal lines become blocks. *A shape read out of two outlines.*

## Trees

Slices parallel to the picture, see [design.md](design.md#sheets).

- From the front the row, flat. Along it single trees across the row, alternating, so that each covers the gap behind the one before.
- What the picture has below the foot of the trees, roots drawn as lying before them, is folded onto the ground, as deep as the perspective says.
- Edges are ragged; where a window cut a crown off straight, it needs a new edge.

## Ragged rock

A wall of rock beside the path, such as in a cave: not the rock seen from its front, but **what one sees of it walking along it**. How to do it: [agents.md](agents.md#cut-outs-in-sheets).

- **The picture is the wall seen along it**, the piece the game draws at the left or right edge of the view. The sheets stand across the wall and out of it, and face who walks along. Facing the wall one sees its front picture and no sheet at all.
- Cut from top to bottom along what is dark: there one feature ends and the next begins.
- The nearest slice has only what is before the first cut, each further one also all before it. So behind each is more of the same, not a hole.
- How deep a slice stands says the place of its foot on the floor, by the law of perspective.
- How far it stands out says how far the picture draws its seam beyond the line of the wall. Little is enough: a twentieth of a square.
- The cuts need not be exact: standing still any of them looks like the picture, and in motion nobody sees it.
- Each is seen only from its own side of the wall. The flat picture takes over while one turns. The piece from aside has few pixels along the wall, often 30 for a square, so change to the front rather late, at 60 degrees and not at 45, or near walls are coarse bands.

## Rubble on a ceiling

The same, hanging. In such pictures stones hang in rows across the view, a dark seam behind each.

- **One sheet for each row of stones**, where the upper edge of that row lies on the ceiling. Sheets at even distances cut through the middle of stones.
- Cut across, along the seam below the row: `impure cut ... --from top`.
- **Between two sheets one sees the ceiling itself**, unless the nearer one hangs low enough: `high * apart / (away + apart)`, with `high` for the ceiling above the eye, `away` for how far the nearer sheet is and `apart` for how far the next one is behind it. Give the ceiling the colour of the gaps, and put another row where a gap opens in motion.
- The first row in a picture often hangs in the square one stands on. As a model is laid in every square, that row is the last one of its square, with a picture that has another `at`.

## Things on a wall

Front picture on the wall; from aside the game's picture for that, on one layer standing aslant from the wall outwards. A wall of rock is [the same](#ragged-rock), with several layers. Which one is seen depends on where the eye stands, not where it looks, and changes at once, where both have their main feature at the same place for the eye.

## Chests

Front, back, a side and its mirror image: a block with four pictures, one from each side.
