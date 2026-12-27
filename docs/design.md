# Design

What is built is marked as such. The rest is open to be picked apart.

## The goal

Take apart the pictures of a game with a fixed perspective, by a description in a file, into new faces that can be put on real geometry as they are. And see whether that worked here, without going through the game each time.

In the end this should give a new kind of thing to draw, an **impure**: more than a texture, less than a full model. It is described, not programmed: its parts, what is on them, and when each is seen. A game gets it with functions that make it easy to use. Being able to make the parts came first: each is a model of its own. The object says which is seen from where.

The tool remaps everything as well as the pictures allow, and says how well that is: where each texel is from, and how dense it was there. Whether that is good enough for some place in some game is for that game to judge. So where something will be looked at from never has a say in what is on it. Rules for when a part is seen will be described beside it and handed on.

What no picture shows stays open, unless the model says what goes there. Nothing is made up without being marked.

## The idea

1. Define a shape.
2. Give all pictures of it there are, each with its projection: which point of the shape is drawn where.
3. For every texel of the shape's faces, work out from the projection which pictures show it, and how well.
4. Take the best ones, by a rule that avoids seams; fill what none shows, if asked; lay corrections by hand on top.
5. Give out textures, and draw the result through the pictures' own projections to compare.

Every picture goes in, not only the ones that look best. One that ends up contributing nothing does no harm.

## Words

| Word | Meaning |
|---|---|
| shape | flat faces in space, each with a rectangle of texture |
| picture | what the game has: pixels, some see-through |
| projection | for a point of the shape its place in a picture. Need not be a true perspective |
| density | how many pixels of a picture there are to a texel, in the direction where there are fewest |
| model | the file that says all of this for one thing: [format.md](format.md) |
| patch | what was painted by hand, kept by itself and laid on top last |
| impure | see the README |

## Projections

The library needs only two things of a projection: the place of a point in the picture, and which of two points at the same place is in front. Density and whether a face is seen from outside follow from the places. Built:

- **Plane**: the picture floats beside the model, turned as one likes, and its pixels go straight from it onto whatever they meet. The simplest to understand, and the first to try.
- **Flat**: a front view, one pixel to a texel.
- **Steps**: each step further away everything is smaller, by one factor or by a list of sizes. Common in dungeon crawlers and not a true perspective; formula in [shapes.md](shapes.md#floors).
- **Isometric**: the same linear map everywhere.
- **Perspective**: a true camera.
- **By corners**: four points of a face and where they are in the picture. For everything irregular; a plane in true perspective is fully given by it.

## Density

With J the change of the place in the picture for one step along the texture's u and v (a 2 x 2 matrix), the density is the **smaller singular value** of J: 1 is one pixel to a texel, 0.1 is a pixel smeared over ten.

Not the area (the determinant). A floor seen flat has many pixels across and few in depth; its area says "fine" while it turns into streaks. That is the most common fault there is.

A hidden or see-through point has density 0. Hidden by the shape itself counts too: a roof behind a gable.

## Picking

**Settled: one picture per texel, never a blend**, unless a file asks for it where two of them meet (`fade` and `grain`, built). Two pixel grids laid over one another give neither.

Taken alone, "the densest wins" switches back and forth, and puts pixels of two sizes side by side. So, for each face (built):

1. A picture is worth the sum of its density over the face, no texel counting more than 1, times its `weight`. The one worth most is the base.
2. Then the one that adds most to what is there, and so on. What is still open it may always fill.
3. What another picture shows already it takes only if that is worth a seam: in one piece of at least `patch` of the face it has to be denser by `margin`, 0.25 being a quarter more. The seam then lies where both are equally dense. So a tile that is drawn once and put on from all four sides has the near part of each, and the seams run along its diagonals.

4. What has weight 0 fills what is left, among it pictures that are made up.

The weight is the slider: borders between pictures follow from the shape and the densities, and move as it is changed.

How fine the texture is decides much: with texels as large as the pixels of a middling picture that shows nearly all, that one wins alone; with finer ones a closer picture becomes worth a seam. Without a wish, a texture is as fine as the pictures it is made of are where they are finest, across and down each by itself. So no pixel that is taken is lost, also on a long face in perspective, and a floor, which has many pixels across and few in depth, does not get more texels in depth than it can use. A picture that gives less than a twentieth of a face has no say in it. What is lost is measured and said for each picture (`lost`).

That does not make a coarse place any finer: there a pixel fills several texels. Smoothing those, and averaging where a texture is made coarser than its picture, is not built yet.

Still to come: seams that run along what is dark in both, as such lines hide a change: joints, outlines, shadows (the cheapest way through a cost, as `imposter::cut` does).

## Filters

Most of what a person has to set right belongs to the picture, not to the face: how bright it is, what of it counts, where a line lies. So each picture has a list of filters ([format.md](format.md#filters)), and what is said there holds for all faces it gives to, and also when the shape is changed. The projection meets the picture as its filters leave it, and so does the comparison when the model is drawn back.

Only what does not exist before pictures are put together belongs to the face: which picture to prefer, how gaps are filled, patches.

**Two pictures may not agree.** The densest one wins on each face by itself, so neighbouring faces often come from different ones: the same number of stones, but not of the same size. No measure we have sees it, neither density nor the outline. It is a matter for the eye and the hand: the face with its neighbours folded flat, and a joint dragged to where it belongs. What a drag does is a line moved square to itself, with a reach on both sides. That is simple, can be turned round exactly, and says what it does. Something cleverer may come when this turns out to be too little.

**Anchors** do the same for many places at once, and more: a place on the model tied to one in the picture first tells where the picture was drawn from, and what then still does not meet is what the picture has in the wrong place. Which of the two it is, the tool cannot know: a wrong click and a wrong shape leave a distance as well. So it says how far off each anchor is, and bends only when asked.

Later: a proposal by the tool, from lines [found in the picture](#wished-for).

## Shading

Old art is shaded in the picture. To put two pictures on one shape that has to come out first.

- **Corrections by hand**, as filters: gain, gamma, a gradient along a direction (built). By depth, or by distance from a point: when needed.
- **A first proposal by the tool** (built, as one factor for each colour, called tone): where two pictures show the same texels, their ratio is the difference in shading. Fit a smooth gradient through it, not the ratio itself, or the detail of the art goes with it.
- **Joining tiles**: often a tile is shaded so that its near edge, one step darker by the game's palette, meets the far edge of the one before. Such a tile needs the gradient that makes both edges equal.
- **Palettes**: a game may darken by a table instead of a factor. Then the table is the exact way back, as far as it can be undone; several colours may have become one. Keep colour numbers next to RGB as long as possible.

## Gaps

What no picture covers well enough is shown, not hidden, and filled in a way chosen for it. Built: leave open, move along and repeat (both are `step`), nearest. The general way is another picture with weight 0, taken from elsewhere or made here.

| Way | For |
|---|---|
| leave open | gaps that are meant: under a door, between bars. `open` keeps other pictures out of them as well |
| move along | an edge that goes on as it was, such as a rake up to the tip |
| repeat | bricks, tiles |
| strew | rough ground without shapes, from a sample; never where there are shapes |
| nearest | a few texels at an edge |

## Checking

Draw the finished model through each picture's own projection and compare with that picture (built). This finds a wrong **shape**, which no mapping can repair and which costs the most time: a vault taken for a flat ceiling, a roof's slope for an upright face.

**A picture always fits what was taken from it, also on a wrong shape.** So the real test is to leave it out, and see whether the others can stand in for it. That, and whether the shape covers what is drawn and no more, makes one number, the misfit.

The other way round, `impure vary` tries values for one number of the model and says where the misfit is least. For the sample, whose shape is known, it finds the ridge again.

## Results

- One texture per face, or one sheet for all, and the mesh with its texture coordinates.
- For every texel: which picture, from where, how dense. For the user interface, and for finding faults.
- Sheets, as faces of their own.
- Impures: several models in one, with the angles where one takes the place of another (built, see [format.md](format.md#several-models-in-one)).

Plain data. How a renderer shows it is not our business, but [lessons.md](lessons.md) says what it has to mind.

## The model file

One readable file per thing, and the only truth: a text editor changes it and the impurer shows it at once; the impurer changes it too. Paths to pictures begin where the model is, or in a folder given from outside, so models can be published where art cannot. See [format.md](format.md).

## Shapes

First, with sizes to set: a plane, a block, a slanted block, a prism (gable), an outline pulled into depth, and several of these put together, such as an arch. Later: meshes from other programs. This is not to become a modelling program.

**A model carries its own geometry.** The shapes above are ways to begin, not something to rely on: if one were made in another way, every model that names it would have to be looked at again. So a finished model has its points and polygons written in it (`mesh`, built), and shapes may change freely. That it is there twice does no harm. The form of it is that of all 3D programs, and says more than can have a texture so far; what is still missing (holes, surfaces that are bent in two ways) comes when something needs it, without a change to any file.

## Editor

One main view: the model as it is, on its right the textures of its faces, unfolded, with what each picture gives; on its left the pictures, each with its filters. The chosen picture can float beside the model.

A filter is changed in a view of its own, which opens when it is clicked: the picture large beside the model, all other filters as they are, and only what this filter has to pull at. So there are no modes to know about, and a new kind of filter brings its own tools along.

Point at a place in one and it lights up in the other two. That alone answers most questions of "where does this come from". Shown over them: which picture won, seams, density, gaps.

Every number of a picture, a filter or a shape can be changed beside it, and places also by handles in the picture. The model follows at once. All can be undone; the file is written only when asked, and not over somebody else's changes. Still missing: painting never and always, a patch by hand, more than one line at a time.

*Walk*, on the page *Impure* of a file with [movements](format.md#during-a-step), puts one into the scene as the game would: with the eye where the textures are made for, on a floor or below a ceiling that goes on without end. W, S, A, D, Q and E and the arrows play the movements, any moment of one can be held, and from there one may look and go anywhere, to see where it breaks down. What is changed meanwhile is seen at once.

The library does all of it without the editor as well, so that a model can be worked on by someone, or something, that only has a command line.

## Sheets

Rock, and foliage, as flat sheets parallel to the picture, one behind the other, each with its depth (built, see [format.md](format.md#something-uneven-in-sheets)). For all else they are faces like any other. Only one rule differs: in a solid thing the nearest face hides what is behind it, sheets hide nothing while a picture is laid on them.

What makes them different is what cannot be known. From the picture's own place a stack looks right with any depths, so drawing it back proves the cuts but not where the sheets stand. The foot on the ground tells it, where one sees it; the rest is for a person.

Still open: trees. What stands behind the first ones may have to come from elsewhere, or one sees the same trunk twice.

## Order of work

1. *Done:* flat faces, projections, density, picking, patches, export. Test: a block made up in code, drawn through known projections and won back.
2. *Done:* drawing back, comparing, varying a number. Test: the ridge of the sample's roof.
3. *Done:* the editor, at first only to look at.
4. *Done:* faces with corners that go inwards; bent faces with one texture; an arch, fitted to a front view and a view past it.
5. *Done:* filters; values changed in the editor, joints dragged, all saved.
6. *Done:* sheets, with a first proposal for the cuts. Test: a wall of rock, against one taken apart by hand.
7. *Done:* impures. A model stays what it was, and an object wires several together. Test: a figure from eight sides, a floor by quarters.
8. More models, and what they turn out to need: seams along dark lines, other shapes. A chest with four pictures.

## Wished for

**Lines found in the picture**, as a method of the library and in the editor. Hunting for the pixel of a corner or a joint with the mouse is the most tedious part of making a model, and the least exact. Simple image processing can propose a wireframe that mostly matches the outline of the model already; what is left are a few clicks that snap to it.

- **By colour**, within a tolerance: a joint is a dark line between two slopes of brightness, and its place is the middle between them, finer than a pixel.
- **By edges**: where something ends. On an edge drawn as a sawtooth the line may run along the inner corners, the outer ones, or balanced between both, as one chooses.
- **Straight lines through all of it**, not pixel by pixel: what strays, such as a vein as dark as the joint or light that spills into it, must not pull the line aside, and how many pixels agree with it is to be told. Tried on the joints of a floor: such a line was within a pixel of the art all along, where corners read off by eye were up to three beside it.
- **Where lines cross** are the corners. These are what [anchors](format.md#anchors) and `corners` snap to, and a proposal could tie the wireframe to the edges of the model by itself.
- It proposes and does not decide: what is a joint and what a vein is for a person to say.

## Open

- Tiles between two quarters. The same picture laid a quarter further has its stones in other places, so two of them at once look double. Perhaps tied together by anchors, stones could wander from one to the other.
- Walking past an object in the editor, as one can on floors: what is wrong with an impure is seen in motion.
- Which numbers can be found together: how high the eye is, the vanishing point and how high the model stands in a picture can stand in for each other. A fit then ends somewhere, and looks right.
- Two pictures drawn from different art, not only from different places: can the tool tell, by the difference left after shading?
- Pixels are taken by the nearest. Where one asks for a texture coarser than its picture, some are lost, unless it is [straightened](format.md#straight-pixels).
- Colour numbers of the game's palette are not kept, only RGB. But they can be [handed over as grey](format.md#what-comes-out), and come back exactly.
- The licence: GPL-3.0-or-later for now, as the code carried over. Decide before others use it.
