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

## Brush alpha resolution and variation

The Alpha tab uses **Resolution** (mode **Auto**, **Texture Set** or **Custom**,
with a **Size** for Custom) for the side a library alpha renders at, and
**Variation** for a brush whose alpha changes along a stroke: **Along stroke**
picks **Single**, **Random per stroke**, **Random per stamp**, **In order per
stroke** or **In order per stamp**, and **Alphas** lists the alphas it takes.
The labels describe the settings in independent wording.

On 2026-12-16, the review checked these labels against Adobe's published
trademark list and found none of them there. Trademark registry coverage
remains open.

- [Adobe's published trademark list](https://www.adobe.com/cc-shared/assets/pdf/legal/documents/adobe-trademark-database-external.pdf)

## Tool and material presets

The Assets panel lists saved **tool presets** (a whole tool) under **My tools**
and **material presets** (only the brush material) under **My materials**,
next to **My brushes**. The brush's right-click menu has **Create tool
preset…** and asks for a **Tool preset name** or **Material preset name**; a
row's menu has **Replace with the current tool** or **Replace with the current
material**. The labels describe what is saved in ordinary words.

On 2026-12-16, the review checked "tool preset", "material preset", "My tools"
and "My materials" against Adobe's published trademark list and found none of
them there. Two unrelated image editors use "tool preset" for their own saved
tool settings (GIMP, Pixelmator Pro); Adobe Photoshop uses it too. A third
unrelated product and the trademark registry searches remain open, so the pull
request asks a Craft owner whether the label may stay.

- [Adobe's published trademark list](https://www.adobe.com/cc-shared/assets/pdf/legal/documents/adobe-trademark-database-external.pdf)
- [GIMP Tool Presets dialog](https://docs.gimp.org/3.0/en/gimp-tool-preset-dialog.html)
- [Pixelmator Pro custom tool presets](https://support.apple.com/guide/pixelmator-pro/aside/fdlnyvpkz4j4/ipados)
