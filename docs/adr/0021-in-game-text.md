# 21. Text in the game: vector letters from EB Garamond

## Status

Accepted. Tested on macOS with the `menu` example and in the browser, with WebGPU and, while it existed, with WebGL 2 (ADR 0023), also in iPhone emulation. Extends ADRs 0006, 0010, 0013, 0016 and 0020.

## Context

The menu spoke only through pictures (ADR 0013, ADR 0020). Trying it out, the player asked for text, in English: a picture alone does not say what is being chosen, nor which value is chosen.

The game did not draw letters: the score digits are seven brushed segments (`digits.rs`). ADR 0006 allows no new dependencies in the game, so no libraries to read or draw fonts. The text must:

- fit the style of the scroll (ADR 0016): ink on washi paper, elegant, no standard-interface look;
- be sharp at every size and on Retina screens, because the menu grows with the window and on a phone in portrait it has larger cells than those of the field;
- work in the browser, back then with WebGPU and with WebGL 2; since 15 December 2026 only with WebGPU (ADR 0023).

## Decision

- **The font.** EB Garamond Regular, by Georg Duffner and Octavio Pardo, under the SIL Open Font License 1.1. It is a classic Garamond, close to the Palatino and Iowan Old Style of the site. The other candidate was Cormorant Garamond: it is a display typeface, with very thin hairlines and a small x-height. At 15 points on a phone the hairlines would be lost. EB Garamond has a normal x-height and thin but solid strokes, and it reads even when small.
- **In the repository.** There are the font, `assets/fonts/EBGaramond-Regular.ttf`, the static version of the EBGaramond12 project at commit `106a4a6`, and its licence, `assets/fonts/OFL.txt`.
- **Generation.** The font is read only when the data is generated. `scripts/glyphs.py` does it, with fontTools 4.60.2 pinned in the script header, and it is run with `uv run scripts/glyphs.py`. The script writes `crates/hirahira_render/src/font.rs` with:
  - the glyphs of printable ASCII, plus ‹ and › for the menu signs: 97 glyphs, with the advance and the outlines as TrueType points (on-curve or control) in font units;
  - the 442 kerning pairs of the GPOS `kern` feature between these characters.

  The generated file is data, like the blossom catalogue (ADR 0012). Regenerating it from the same font gives the same file, and rustfmt does not touch it.
- **The letters in the game.** At startup the renderer tessellates all the glyphs, in about 4 ms on a Mac:
  1. every quadratic curve is split into straight segments, within a thousandth of an em;
  2. the fill is cut by ear clipping (`fill.rs`). The depth of the outlines says which are solid and which are holes, every hole is joined to its outline with a bridge, and then the triangles are clipped off. The petal tessellator (ADR 0010) works only for star-shaped forms, and an "o" or an "s" is not one;
  3. around every outline there is a fringe one pixel wide. The `glyph.wgsl` shader moves the inner vertices half a pixel towards the solid and the outer ones half a pixel outwards, along the bisector of the angle, and the coverage fades from 1 to 0. The edge is soft and precise at every size, without multisampling and without a glyph texture. A test checks that the triangles of every glyph cover exactly the area of its outlines.

  Every letter is an instance (`Print`): origin, size of the em and of a pixel, ink. The vertices of all the letters are in a single buffer with 32-bit indices.
- **The look.** The ink is that of the scroll's marks (`INK`) and lets a little of the paper's texture show through: the brush-stroke texture (ADR 0010) lightens it by a quarter at most. The line of text (`Line`) follows the advances and the kerning of the font, with extra space between the letters if needed, as in the title; it aligns to the start or the centre.
- **The menu.** Every row has the name on the left and the value on the right, in English; the pictures stay below the text, as an illustration of the value (ADR 0013, ADR 0020).

## Alternatives discarded

- **A signed distance field (SDF) atlas.** It is a texture: above the size it was made for it rounds the corners and blurs, and it must be generated and loaded like an image.
- **Reading the font in the game.** It would need a library, and 600 KB of font would be downloaded for about a hundred glyphs.
- **Loop and Blinn curves.** They are more complex: the edge fade applies to the curves, not to the straight sides.
- **Multisampling.** It would change all the pipelines, and also the drawing of petals and scroll, which already fade on their own.

## Consequences

- **Size.** The optimised wasm goes from 2 134 347 to 2 211 379 bytes: 77 KB more (+3.6%), 37 KB with gzip and 29 KB with brotli. Almost two thirds are the outline points, the rest is the code for ear clipping and the fringe, and the shader.
- **The licence.** The OFL allows the font to be included in a program, even a proprietary one, as long as the program does not sell the font on its own and the licence goes with it. The game contains a modified version of it, only the outlines of 97 glyphs. The generated file carries the copyright and the licence at its top, and the web package publishes `licenses/EBGaramond-OFL.txt` next to the game. EB Garamond has no reserved names, so the reduced version can keep the original name. When there is a macOS package, the licence will have to go into it.
- **Other characters.** The text is ASCII only. For other languages it is enough to add the characters to the script and regenerate. The menu words are in the menu model and in `Pace::name`: a translation will move them into a table.
- **The score.** The score digits remain the brushed ones of ADR 0016: they are a mark on the tablet, not text.
