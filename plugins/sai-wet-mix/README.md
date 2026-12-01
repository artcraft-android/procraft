# SAI wet mix

A ProCraft plugin that is a brush engine (see the guide's "Brush engines of its own"): it draws
Paint Tool SAI-style wet-mix brushes the way the studio page in this folder's parent draws them
(`../sai_style_wet_mix_brush_motor_studio.html`), which the maths here follows dab for dab. It
comes with a set of its brushes (Pencil, Brush, Watercolour, Acrylic, Blender, Eraser), and reads
`.saimix` brush files as they are imported. It comes with the app, off.

## What the motor does

- **Linear light, and OKLab.** The colours the app hands over (sRGB) go through the sRGB transfer
  both ways, and the mixing maths — the reservoir, the pickup, the deposit — works on linear RGB,
  mixed in OKLab. This is why SAI's blending stays clean where an sRGB engine turns grey, and why
  blue and red make a vivid purple that a plain linear mix would darken. The mixes keep their
  chroma: each leans a fifth past itself away from grey, so blending two colours never washes
  them out towards grey.
- **A wet reservoir, as SAI's is.** The brush carries a paint of its own — its colour where the
  stroke starts. Where there is paint under the dab, the canvas's paint is taken into the brush:
  its own pigment is replaced by what the canvas holds there, at the pace the **Blending** asks
  and the **Persistence** allows — blending 100 lays the canvas's colour alone, blending 0 lays
  its own, and the higher the persistence the longer what it picked up lasts before it shifts.
  The mixing is immediate, dab by dab: the colour follows the hand. Over blank canvas nothing is
  picked up, so the brush keeps its load and lays it for as long as the stroke goes, so a colour
  mixed at an edge follows the brush out of it.
- **Dilution, as SAI's is.** It holds a brush back over blank canvas alone: 0 lays the brush's
  full ink there, 100 lays nothing at all on it — and over paint it does nothing, the brush lays
  its ink whole whatever it says.
- **Pressure.** A pen's pressure maps the dab's size by `min_size + (1 − min_size) · p^0.85` and
  its ink by `min_density + (1 − min_density) · p^1.15`. A finger's or a mouse's has none, so one
  is made of how fast the hand goes (slow presses full, fast strokes taper thinner), as the studio
  page makes one.
- **The path.** The input is smoothed by a stabiliser (an average leaning towards the hand), then
  walked along a Catmull-Rom spline, laying dabs as far apart as a share of each dab's radius
  carries (16%, held over half a pixel), so the dabs overlap into a ribbon.
- **The tooth.** The paper's grain is a tileable 128-pixel cold-press texture, made once (three
  octaves of value noise) and read where each dab lands, biting in softly (the app's texture rule
  48, the strength taking the texture away, not the paint) as strongly as `Grain` says, less the
  fuller the dab's ink is.
- **Drag, like real paint.** Where the brush drags (its `Drag`), its dabs move the paint: each dab
  carries what the canvas held a little way back along the path as the stroke found it — the paint
  the brush picked up as it came — laid over what is there as much as the deposit says, so what
  it drags travels with it and trails out of the paint it crossed, and its own colour mixes into
  what it carries by how much it drags. What the carry picks up is softened by `Blur`.
- **Wet paint.** Where a dragging brush keeps its paint wet (`Keep wet`), its strokes keep what
  they lay with the layer between strokes, so paint piles up and the strokes after meet it, and
  it dries only when another operation touches the layer.
- **The build.** Where the brush caps its stroke at the dab's ink (`Capped`), the stroke's
  opacity never rises past the dab's density, as SAI's density caps a stroke; otherwise each dab
  builds over the last towards the opacity slider.
- **Paint modes.** Normal lays the reservoir; Vivid lifts its chroma (its luminance kept); Multiply
  lays the stroke with the layer's multiply mode.
- **The eraser.** Takes paint away with the same hardness profile and tooth, its mixing off.

Everything the app does around a stroke works as with any brush: the size and opacity sliders,
the eraser and smudge tools, layers, masks, alpha lock, undo, QuickShape, symmetry.

## The brush studio

The plugin's studio (its action `SAI wet mix brush studio`, which the app opens in place of its
own for a brush this engine draws) shows the brush's settings as four sections of one panel —
**SAI Ink** (what a dab lays, and its edge: min size, density, opacity, min density, hardness,
grain, the paint mode, whether it erases), **SAI Wet** (how the canvas mixes in: blending with
its pressure curve, dilution with its own, persistence with its own, the drag, the blur, and
whether the paint stays wet between strokes), **SAI Path** (the stabiliser, the dab's questions,
how the stroke builds) and **SAI Colour** (how the mixes are corrected: their chroma away from
grey — a mix reaches the chroma of its more saturated colour at most — and how much a mix keeps
the brush's lightness). The curves are drawn and edited as the brush studio's pressure curves
are, the whole curve told back as it is. Each change is written back to the brush and draws from
the next stroke on, and the last row puts the brush back as the studio found it. The dabs' tip is
the brush's own (its hardness profile) unless a picture was picked for it: **Tip picture** on the
plugin's card takes a PNG or JPG whose grey is how much each part of the dab paints, kept with
the one brush the studio is editing, so each brush can have a tip of its own. On the app the
studio opens as a page of the brush studio itself, in its style.

## What the app hands it

The stroke's samples as they come (a pen's through the app's pressure curve, a finger's or a
mouse's not), and the colours under the dabs it asks about (each dab asks with a `tells under` dab,
answered before the stroke's next samples, so the reservoir is a batch late at most, as the app's
guide says). The dabs it answers are laid by the GPU as its own are: each at its tip (the
hardness profile, drawn once), its texture strength (the tooth, by how much the dab's ink is), its
own colour (the reservoir, in sRGB) and how much it lays (the deposit).

## Brush files

A `.saimix` file is text: a `[Name]` section a brush, `key = value` lines. The keys (each with a
default, what is missing kept as it is):

```text
[Watercolour]
size = 46           ; the brush's size at full pressure, canvas pixels across
min_size = 0.20     ; how small a light pen's dab stays, 0..1 of the size
density = 0.52      ; how much ink a full-pressure dab carries, 0..1
min_density = 0.05  ; how much ink a light pen's dab carries at the least, 0..1
hardness = 0.25     ; the dab's edge: 0 soft all the way in, 1 hard at the rim
blending = 0.82     ; how much paint the bristles pick up from the canvas, 0..1
dilution = 0.68     ; how watery the paint lays, 0..1
persistence = 0.85  ; how long the brush holds what it has picked up, 0..1
stabilizer = 5      ; how much the stroke's path is smoothed, 0..10
grain = 0.28        ; how strongly the paper's tooth bites, 0..1
drag = 0.40         ; how much the dabs drag the paint under them, 0..1
blur = 0.12         ; how much what a dragging dab picks up is softened, 0..1
keep_wet = 1        ; 1 to keep the paint wet with the layer between strokes
taps = 3            ; 1 asks a dab's middle, 3 its middle and its two sides
capped = 1          ; 1 to cap the stroke's opacity at the dab's ink, as SAI's density does
paint_mode = normal ; normal, vivid or multiply
eraser = 0          ; 1 to take paint away
```

The three pressure curves are keys of their own, points `across:up` from 0 to 1, comma apart.
SAI keeps them level — the mixing follows the brush over the paint, not the hand's pressure — and
a brush that says nothing of them takes them level; a curve the user draws in the studio bends
any of them:

```text
blending_curve = 0:0.4, 0.5:0.8, 1:1.0
dilution_curve = 0:1.0, 1:0.0
persistence_curve = 0:0.5, 1:1.0
```

A brush's data (`Engine/Data.bin` of its folder in a set, or what an import made) is the same
numbers packed: `SAIMIX`, a version byte (5), the fifteen reals little-endian, then the paint
mode, the eraser, keep wet, taps and capped, bytes, then the three curves, each its count and its
points, a byte across and a byte up a point. Version 1's and 2's brushes read with none of the
newer settings, as they always drew.

## The set it comes with

The presets of the studio page, and the wet ones the motor drags with, as `brushes.brushset`,
written by the core's `write_the_sai_brushes` test (`cargo test -p procraft-core
write_the_sai_brushes -- --ignored`, then `python tools/pack_plugin.py --bundle`):

- **Pencil** — a hard, grainy line that barely mixes, its dilution full at a light pen.
- **Brush** — the studio page's all-rounder: strong pickup, a watery wash at a light pen, a
  quarter of a drag, and its paint staying wet.
- **Watercolour** — the wettest of the mixing ones: it picks most of what it crosses up, holds it,
  and drags it softly, and what it lays stays wet with the layer.
- **Acrylic** — thick and vivid, a hint of a drag, its paint staying wet.
- **Blender** — nearly no pigment of its own: it smears what it finds and softens it, and its
  paint stays wet.
- **Water** — the dragging one: it lays hardly anything, carries what it crosses with it, blurred,
  and its paint stays wet.
- **Gradient** — made for blends: it asks both sides of each dab, holds what it picks up almost
  for good, and drags lightly.

All but the eraser cap their stroke's opacity at the dab's ink, as SAI's density does; the
studio's "How the stroke builds" turns that off per brush.
- **Eraser** — the same hardness and tooth, taking paint away.

Each brush's folder keeps the engine's name and its data in `Engine/`, so the brush comes back as
it was.
