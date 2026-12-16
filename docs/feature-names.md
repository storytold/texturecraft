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

## Built-in studio setups

The environment picker lists ten studio light setups we generate ourselves:
**Three-Point Studio**, **Light Tent**, **Twin Strips**, **Overhead Panel**,
**Raking Spot**, **Rim Backlight**, **Gradient Sweep**, **Ring Light**,
**Window Grid** and **Beauty Dish**. Each names the lighting layout it shows, in
ordinary studio-photography words.

On 2026-12-03 the ten names were checked against Adobe's published trademark
list (none appear) and the USPTO register through the tmsearch.uspto.gov search
service, with obvious variants. No live software (class 9 or 42) mark was found;
the hits were dead marks or other classes (a live RING LIGHT in class 3,
cosmetics). EUIPO eSearch, TMview and the WIPO Global Brand Database could not
be queried from the review environment, so that part remains open. Each name, or
each of its parts for the compound ones, is used descriptively by unrelated
products and guides, for example:

- Light Tent, Beauty Dish, Raking light: [Light tent](https://en.wikipedia.org/wiki/Light_tent), [Beauty dish](https://en.wikipedia.org/wiki/Beauty_dish), [Raking light](https://en.wikipedia.org/wiki/Raking_light)
- Ring Light, Twin Strips: [Procedural Studio HDRI presets](https://superhivemarket.com/products/procedural-studio-hdri/docs), [Onshape Render Studio environments](https://cad.onshape.com/help/Content/RenderStudio/render_studio_interface_environment_panel.htm), [two strip softboxes (Elinchrom)](https://us.elinchrom.com/blog/studio-photography-with-the-rotalux-go-two-rotalux-go-strip-sofboxes-in-a-studio/)
- Three-Point Studio: [KeyShot three-point lighting](https://keyshot.com/blog/how-to-create-three-point-lighting-in-keyshot), [Arnold studio lighting](https://forums.autodesk.com/t5/community-blog-m-e-english/studio-lighting-in-arnold/ba-p/13890691)
- Rim Backlight, Overhead Panel, Gradient Sweep, Window Grid: [rim lighting](https://petapixel.com/rim-lighting/), [backlight](https://www.studiobinder.com/blog/what-is-backlight/), [overhead lighting](https://www.adorama.com/lists/portable-overhead-lighting), [gradient backdrops](https://fstoppers.com/lighting/fstoppers-lighting-diagrams-creating-gradient-backdrops-3614), [window light composite](https://help.lightmap.co.uk/hdrlightstudio/composite-example-2.html)

Decision: the names are kept as descriptive. The setups are generated in code
(`xtask/src/studio_rigs`); the saved name is the English label.

## Zoom axis

**Zoom axis** describes the direction of the drag that controls zoom. On
2026-12-14, the review checked the phrase against Adobe's published trademark
list and found descriptive uses in three independent products' documentation.
The USPTO, TMview and WIPO interfaces did not expose searchable results in
this review environment.

- [Adobe's published trademark list](https://www.adobe.com/cc-shared/assets/pdf/legal/documents/adobe-trademark-database-external.pdf)
- [NWH Vehicle Physics camera controls](https://nwhcoding.com/VehiclePhysics/manual/InputSystemSceneInputProvider.html)
- [Air Electronics U-See joystick settings](https://airelectronics.es/wp-content/uploads/2025/08/airelectronics_u_see_manual.pdf#page=114)
- [Central Control camera controls](https://help.centralcontrol.io/modules/category/camera-control-ptz/panasonic-ue-ptz-control/)
