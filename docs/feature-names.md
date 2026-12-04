# Feature names

## Generator picker

The picker uses **Worn Metal Edges** for metal edge wear, **Exposed Glass Fibers**
for exposed fibers in a worn coating, and **Rust Runoff** for rust that streaks
along a selected mesh axis. The labels describe the rendered patterns.
Commands, saved generator kinds, and searches using former labels remain
compatible.

On 2026-11-25, the three names were compared with the published generator
documentation and Adobe's trademark list. None appeared in that list. Exact
phrase software searches found no matching generator. The USPTO and WIPO search
interfaces did not expose searchable results in this review environment.

- [Adobe's published trademark list](https://www.adobe.com/cc-shared/assets/pdf/legal/documents/adobe-trademark-database-external.pdf)
- [Painter generator documentation](https://experienceleague.adobe.com/en/docs/substance-3d-painter/using/effects/generators/dripping-rust)
- [Designer fiberglass wear documentation](https://experienceleague.adobe.com/en/docs/substance-3d-designer/using/substance-graphs/nodes-reference-for-substance-graphs/node-library/mesh-based-generators/mask-generators/fiber-glass-edge-wear)

## Brush stamp overlap

The Brush panel uses **Stamp Overlap** and **Coverage Rule** for how stamps
combine within one stroke. **Build coverage** uses the existing default
accumulation rule, **Keep strongest** uses the larger coverage, and **Sum
coverage** adds coverage up to the full range. The command and saved presets
still use `normal`, `lighten`, and `add`.

The labels describe TextureCraft's behavior in independent wording. The review
compared them with the wording recorded in [#663](https://github.com/storytold/texturecraft/issues/663)
and looked for exact phrase matches in painting software on 2026-12-01.
Trademark registry coverage remains open.

## Brush alpha shapes

The alpha shelf adds plain descriptive labels: **Pointed star**, **Faceted
star**, outlines (**Circle outline** and similar), arrows (**Flat arrow**,
**Rounded arrow**, **Double arrow**, **Bent arrow**, **Chevron arrow**), height
profiles (**Bell**, **Cone**, **Pyramid**, **Dome**), screw heads named by head
and drive (**Round head, slot**, **Hex head, star socket** and similar), **Vent
dots**, **Vent holes**, **Slotted vent plate** and bevelled solids
(**Bevelled hexagon** and similar). Drives are described by their shape
(slot, cross, hex, star and square socket) rather than by fastener brand names.
Each label differs from every existing alpha id and label after the shelf
search ignores case, spaces, `_` and `-`, so saved brushes and scripts that
name an older alpha still find it.

Checked 2026-12-04, for every shape label above. Sources: web searches for
each label as an exact phrase, alone and with "trademark" or "registered
trademark", and for the drive shapes with "screw drive". Findings: no
product, feature or word mark by any of these names; the nearest records were
design marks of a star in a hexagon, a pair of chevrons and nested hexagons
for unrelated goods (fixtures, sign holders, doors), which register a drawing,
not these words. The six-point star drive is sold under a registered brand
name, and the generic description of it is "star", so **star socket** keeps
to the generic word and the brand name is not used anywhere a user sees. The
USPTO, EUIPO/TMview and WIPO Global Brand Database searches could not be run
from the review session (the registry sites refused automated access), so
registry coverage remains open. Decision: keep every shape label as it is,
each a plain description of the shape.

Their controls are **Points** (the star's rays), **Drive size**, **Rings**
(vent dots and holes) and **Bevel width**. Checked 2026-12-04: web searches
for each label as an exact phrase, alone and with "trademark", found only
plain descriptive uses of the words and no product, feature or mark by that
name. The USPTO, EUIPO/TMview and WIPO Global Brand Database searches could
not be run from the review session (the registry sites refused automated
access), so registry coverage remains open. Decision: keep all four, as plain
words for what each control changes.

## Brush alpha stamps

The grunge, organic and seam stamps use plain descriptive labels that say what
each one is for: **Paint chips**, **Dirt blots**, **Fur tuft**; the scratches
**Scratch field**, **Deep gouges**, **Rubbed wear patch** and **Sparse
hairlines**; the cracks **Crack plates**, **Shattered facets**, **Hairline crack
web** and **Pebbled grain**; the splashes **Round
splash**, **Flicked droplets**, **Running splash** and **Heavy blob**; and
**Seam stitches**. Count controls name what they count (**Chip count**, **Blot
count**, **Strand count**, **Gouge count**, **Line count**,
**Drop count**, **Stitch count**), and the cell-network cracks size their cells
with **Cell size**, the grain its pebbles with **Pebble size**. As with the
shapes, each label differs from every existing alpha id and label after the
shelf search ignores case, spaces, `_` and `-`, so saved brushes and scripts
that name the alphas these replace (Chips, Grunge spots, Fur strands,
Scratches, Cracks, Splatter, Stitches) still find them. The chips and blots
size themselves with **Chip size** and **Blot size**.

Checked 2026-12-04, for every stamp label and control label above. Sources:
web searches for each label as an exact phrase, alone and with "trademark" or
"registered trademark". Findings: no product, feature or mark by any of these
names; the words turn up only in plain descriptive use (paint and leather
finishes, wear and damage descriptions, brush packs listing what they hold),
and the nearest mark found shares a single ordinary word with a label
("scratch") for unrelated goods. The USPTO, EUIPO/TMview and WIPO Global Brand
Database searches could not be run from the review session (the registry
sites refused automated access), so registry coverage remains open. Decision:
keep every label as it is, each a plain description of what the stamp or
control is.
