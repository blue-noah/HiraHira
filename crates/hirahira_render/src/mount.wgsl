// The mounting of the field and the tablet of the panel (ADR 0016), and the menu paper: one quad per
// part, filled by distance fields in pixels. Everything is faint: inside the field and around the
// blossoms nothing must have more contrast than the blossoms.

struct Ornament {
    @location(0) centre: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) size: vec2<f32>,
    // The kind and the side of a cell in pixels.
    @location(3) kind_cell: vec2<f32>,
    @location(4) shape: vec4<f32>,
    @location(5) extra: vec4<f32>,
    @location(6) colour: vec4<f32>,
    @location(7) accent: vec4<f32>,
    // How much to fade the colour towards the greys: when paused.
    // How much to fade the colour towards the greys, when paused, and how visible everything is.
    @location(8) grey_opacity: vec2<f32>,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    // The position in pixels from the centre, y downwards.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) kind_cell: vec2<f32>,
    @location(2) @interpolate(flat) shape: vec4<f32>,
    @location(3) @interpolate(flat) extra: vec4<f32>,
    @location(4) @interpolate(flat) colour: vec4<f32>,
    @location(5) @interpolate(flat) accent: vec4<f32>,
    @location(6) @interpolate(flat) grey: vec2<f32>,
};

@vertex
fn vertex_main(@builtin(vertex_index) index: u32, ornament: Ornament) -> Varying {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let side = corner * 2.0 - 1.0;
    var out: Varying;
    out.position = vec4<f32>(ornament.centre + side * ornament.half, 0.0, 1.0);
    out.local = vec2<f32>(side.x, -side.y) * ornament.size;
    out.kind_cell = ornament.kind_cell;
    out.shape = ornament.shape;
    out.extra = ornament.extra;
    out.colour = ornament.colour;
    out.accent = ornament.accent;
    out.grey = ornament.grey_opacity;
    return out;
}

@group(0) @binding(0) var brush_texture: texture_2d<f32>;
@group(0) @binding(1) var brush_sampler: sampler;

// The drop shadow: an almost black brown.
const SHADOW: vec3<f32> = vec3<f32>(0.08, 0.06, 0.05);
// The matt gold of the strips and the hairlines, dark and light.
const GOLD_DEEP: vec3<f32> = vec3<f32>(0.62, 0.52, 0.36);
const GOLD_LIGHT: vec3<f32> = vec3<f32>(0.86, 0.76, 0.55);
const STRIP_OPACITY: f32 = 0.7;
const HAIRLINE_OPACITY: f32 = 0.55;
// How much the lines of the motif stand out on the silk.
const MOTIF_CONTRAST: f32 = 0.33;
// The column threads in the veil.
const THREAD_OPACITY: f32 = 0.05;
// The lacquer of the rod and the roller: top, middle, bottom.
const LACQUER_TOP: vec3<f32> = vec3<f32>(0.47, 0.36, 0.31);
const LACQUER_MID: vec3<f32> = vec3<f32>(0.3, 0.22, 0.18);
const LACQUER_BOTTOM: vec3<f32> = vec3<f32>(0.15, 0.09, 0.06);
// The burnished metal of the knobs.
const KNOB_TOP: vec3<f32> = vec3<f32>(0.74, 0.63, 0.43);
const KNOB_BOTTOM: vec3<f32> = vec3<f32>(0.4, 0.31, 0.2);
// The shaded wood: edge of the tablet and hole.
const WOOD_DARK: vec3<f32> = vec3<f32>(0.33, 0.24, 0.18);
const WOOD_LIGHT: vec3<f32> = vec3<f32>(0.74, 0.62, 0.52);

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let p = in.local;
    let cell = in.kind_cell.y;
    // The brush strokes give the texture: round for the silk, stretched horizontally for the wood
    // like the grain. They are sampled here, before choosing the kind.
    let weave = textureSample(brush_texture, brush_sampler, p / (1.7 * cell)).r - 0.5;
    let grain = textureSample(brush_texture, brush_sampler, vec2<f32>(p.y / (0.8 * cell), p.x / (5.0 * cell))).r - 0.5;
    var out: vec4<f32>;
    switch u32(in.kind_cell.x + 0.5) {
        case 0u: { out = silk(in, p, cell, weave); }
        case 1u: { out = veil(in, p, cell); }
        case 2u: { out = rod(in, p, cell); }
        case 3u: { out = knob(in, p, cell); }
        case 4u: { out = ema(in, p, cell, grain); }
        case 5u: { out = niche(in, p, cell, grain); }
        case 6u: { out = mist(in, p, weave); }
        default: { out = paper(in, p, cell, weave, grain); }
    }
    // When paused everything fades towards the greys, like the background and the blossoms; the
    // colour is premultiplied, so its grey is too.
    let grey = dot(out.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(mix(out.rgb, vec3<f32>(grey), in.grey.x), out.a) * in.grey.y;
}

// --- Tools -----------------------------------------------------------------------------------

fn sd_box(p: vec2<f32>, half: vec2<f32>) -> f32 {
    let d = abs(p) - half;
    return length(max(d, vec2<f32>(0.0))) + min(max(d.x, d.y), 0.0);
}

fn sd_round_box(p: vec2<f32>, half: vec2<f32>, radius: f32) -> f32 {
    return sd_box(p, half - vec2<f32>(radius)) - radius;
}

fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// How far a pixel is inside a shape whose distance from the edge is `d`: one pixel of fade.
fn fill(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

// A line `width` pixels wide at distance `d` from its axis.
fn hairline(d: f32, width: f32) -> f32 {
    return clamp(0.5 * width + 0.5 - abs(d), 0.0, 1.0);
}

// A colour with opacity over what is already there, all premultiplied.
fn over(below: vec4<f32>, colour: vec3<f32>, alpha: f32) -> vec4<f32> {
    return vec4<f32>(colour * alpha, alpha) + below * (1.0 - alpha);
}

// A soft shadow of the shape with distance `d`, `blur` wide.
fn shadow(d: f32, blur: f32, strength: f32) -> vec4<f32> {
    let alpha = strength * (1.0 - smoothstep(-0.3 * blur, blur, d));
    return vec4<f32>(SHADOW * alpha, alpha);
}

// --- The silk motifs: the distance from the nearest line, in pixels -------------------------

// Asanoha: a grid of triangles; from every vertex a ray towards the centre of the triangle.
fn asanoha(p: vec2<f32>, side: f32) -> f32 {
    let h = side * 0.8660254;
    let v = p.y / h;
    let u = p.x / side - 0.5 * v;
    let base = floor(vec2<f32>(u, v));
    let f = vec2<f32>(u, v) - base;
    var a = base;
    var b = base + vec2<f32>(1.0, 0.0);
    var c = base + vec2<f32>(0.0, 1.0);
    if f.x + f.y > 1.0 {
        a = base + vec2<f32>(1.0, 1.0);
    }
    let pa = vec2<f32>((a.x + 0.5 * a.y) * side, a.y * h);
    let pb = vec2<f32>((b.x + 0.5 * b.y) * side, b.y * h);
    let pc = vec2<f32>((c.x + 0.5 * c.y) * side, c.y * h);
    let g = (pa + pb + pc) / 3.0;
    let edges = min(segment(p, pa, pb), min(segment(p, pb, pc), segment(p, pc, pa)));
    let rays = min(segment(p, pa, g), min(segment(p, pb, g), segment(p, pc, g)));
    return min(edges, rays);
}

// Seigaiha: rows of staggered domes, each with four arcs; the lower ones cover the others.
fn seigaiha(p: vec2<f32>, radius: f32) -> f32 {
    let step = 0.5 * radius;
    let row = floor(p.y / step);
    for (var k = 0; k < 5; k += 1) {
        let j = row + 2.0 - f32(k);
        let shift = (j - 2.0 * floor(j / 2.0)) * radius;
        let cx = round((p.x - shift) / (2.0 * radius)) * 2.0 * radius + shift;
        let q = p - vec2<f32>(cx, j * step);
        let distance = length(q);
        if q.y <= 0.0 && distance <= radius {
            let ring = distance / (0.25 * radius);
            return abs(ring - round(ring)) * 0.25 * radius;
        }
        if q.y > 0.0 && q.y <= radius {
            return 1e4;
        }
    }
    return 1e4;
}

// Shippō: circles on a square grid, each passing through the centre of the neighbouring squares.
fn shippo(p: vec2<f32>, spacing: f32) -> f32 {
    let radius = spacing * 0.70710677;
    let base = floor(p / spacing) * spacing;
    var best = 1e4;
    for (var i = 0; i < 4; i += 1) {
        let centre = base + vec2<f32>(f32(i & 1), f32(i >> 1u)) * spacing;
        best = min(best, abs(length(p - centre) - radius));
    }
    return best;
}

// A hexagon with flat sides at the top and bottom; `apothem` is the distance of the sides from the centre.
fn sd_hexagon(p: vec2<f32>, apothem: f32) -> f32 {
    let k = vec3<f32>(-0.8660254, 0.5, 0.57735027);
    var q = abs(p);
    q -= 2.0 * min(dot(k.xy, q), 0.0) * k.xy;
    q -= vec2<f32>(clamp(q.x, -k.z * apothem, k.z * apothem), apothem);
    return length(q) * sign(q.y);
}

// Kikkō: hexagons side by side, each with a smaller hexagon inside.
fn kikko(p: vec2<f32>, radius: f32) -> f32 {
    let apothem = radius * 0.8660254;
    let column = round(p.x / (1.5 * radius));
    var best = vec2<f32>(1e4);
    var nearest = 1e4;
    for (var i = -1; i <= 1; i += 1) {
        let c = column + f32(i);
        let shift = (c - 2.0 * floor(c / 2.0)) * apothem;
        let row = round((p.y - shift) / (2.0 * apothem));
        let centre = vec2<f32>(c * 1.5 * radius, row * 2.0 * apothem + shift);
        let distance = length(p - centre);
        if distance < nearest {
            nearest = distance;
            best = p - centre;
        }
    }
    return min(abs(sd_hexagon(best, apothem)), abs(sd_hexagon(best, 0.62 * apothem)));
}

fn motif(p: vec2<f32>, which: f32, cell: f32) -> f32 {
    var d = 1e4;
    switch u32(which + 0.5) {
        case 0u: { d = asanoha(p, 0.36 * cell); }
        case 1u: { d = seigaiha(p, 0.22 * cell); }
        case 2u: { d = shippo(p, 0.32 * cell); }
        default: { d = kikko(p, 0.2 * cell); }
    }
    return hairline(d, 0.8);
}

// --- The parts --------------------------------------------------------------------------------

// The silk around the field: shadow, veiled silk with the motif, the sky that lightens towards the
// field, the golden strips above and below, the hairlines.
fn silk(in: Varying, p: vec2<f32>, cell: f32, weave: f32) -> vec4<f32> {
    let outer = in.shape.xy;
    let hole = in.shape.zw;
    let q = p - vec2<f32>(0.0, in.extra.x);
    let strip = 0.1 * cell;
    let d_outer = sd_box(p, outer);
    let d_hole = sd_box(q, hole);
    // A pixel more than one pixel inside the field gets nothing from the silk, its strips or its
    // hairlines: the field, the largest part of the quad, skips the motifs.
    if d_hole < -1.0 {
        return vec4<f32>(0.0);
    }
    var out = shadow(sd_box(p - vec2<f32>(0.0, 0.04 * cell), outer), 0.16 * cell, 0.3);
    out *= clamp(d_hole + 0.5, 0.0, 1.0);

    // Outside a change of season only one motif shows: the other is not drawn for nothing.
    var lines: f32;
    if in.extra.w <= 0.0 {
        lines = motif(p, in.extra.y, cell);
    } else if in.extra.w >= 1.0 {
        lines = motif(p, in.extra.z, cell);
    } else {
        lines = mix(motif(p, in.extra.y, cell), motif(p, in.extra.z, cell), in.extra.w);
    }
    var colour = in.colour.rgb * (1.0 + 0.07 * weave);
    colour = mix(colour, min(colour * 1.15 + 0.07, vec3<f32>(1.0)), lines * MOTIF_CONTRAST);
    // The sky of the scroll: above the field the silk lightens towards the blossoms, like fog.
    let sky_top = -outer.y;
    let sky_bottom = in.extra.x - hole.y - strip;
    let rise = clamp((p.y - sky_top) / (sky_bottom - sky_top), 0.0, 1.0);
    let across = 1.0 - smoothstep(hole.x - 0.5 * cell, hole.x + 0.15 * cell, abs(p.x));
    let glow = in.accent.a * rise * rise * across * step(p.y, sky_bottom);
    colour = mix(colour, in.accent.rgb, glow);
    let inside = fill(d_outer) * clamp(d_hole + 0.5, 0.0, 1.0);
    out = over(out, colour, in.colour.a * inside);

    // The ichimonji strips: matt gold with a brocade of dots.
    let band = vec2<f32>(outer.x - 0.06 * cell, 0.5 * strip);
    let top = q.y + hole.y + 0.5 * strip;
    let bottom = q.y - hole.y - 0.5 * strip;
    let near = select(bottom, top, abs(top) < abs(bottom));
    let cover = fill(sd_box(vec2<f32>(p.x, near), band));
    let pitch = 0.16 * cell;
    let dot_distance = length(vec2<f32>((fract(p.x / pitch + 0.5) - 0.5) * pitch, near));
    let brocade = 1.0 - smoothstep(0.4, 1.2, dot_distance);
    let gold = mix(GOLD_DEEP, GOLD_LIGHT, 0.25 + 0.5 * brocade) * (1.0 + 0.1 * weave);
    out = over(out, gold, STRIP_OPACITY * cover);

    // The hairlines: around the field and the strips, and just inside the edge of the silk, dimmer.
    let frame = hairline(sd_box(q, hole + vec2<f32>(0.0, strip)), 1.0);
    out = over(out, GOLD_LIGHT, HAIRLINE_OPACITY * frame);
    out = over(out, GOLD_DEEP, 0.5 * HAIRLINE_OPACITY * hairline(d_outer + 0.5, 1.0));
    return out;
}

// The veil inside the field: a tinted shade, denser towards the edges and under the silk, with the
// column threads barely visible.
fn veil(in: Varying, p: vec2<f32>, cell: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let inside = fill(sd_box(p, half));
    let depth = -sd_box(p, half);
    let corner = smoothstep(0.4, 1.45, length(p / half));
    var alpha = in.colour.a * (0.92 + 0.3 * corner) + 0.1 * (1.0 - smoothstep(0.0, 0.35 * cell, depth));
    var out = vec4<f32>(in.colour.rgb * alpha, alpha);
    let x = p.x + half.x;
    let column = round(x / cell);
    let real = step(0.5, column) * step(column, in.extra.x - 0.5);
    out = over(out, in.accent.rgb, THREAD_OPACITY * real * hairline(x - column * cell, 0.8));
    return out * inside;
}

// The rod and the roller: a lacquered capsule, with a long highlight.
fn rod(in: Varying, p: vec2<f32>, cell: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let radius = half.y;
    var out = shadow(sd_round_box(p - vec2<f32>(0.0, 0.03 * cell), half, radius), 0.07 * cell, 0.35);
    let t = clamp((p.y + half.y) / (2.0 * half.y), 0.0, 1.0);
    var colour = mix(LACQUER_TOP, LACQUER_MID, smoothstep(0.0, 0.45, t));
    colour = mix(colour, LACQUER_BOTTOM, smoothstep(0.45, 1.0, t));
    colour += 0.09 * (1.0 - smoothstep(0.0, 0.13, abs(t - 0.24)));
    return over(out, colour, fill(sd_round_box(p, half, radius)));
}

// A knob: burnished metal, with the highlight at the top.
fn knob(in: Varying, p: vec2<f32>, cell: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let radius = 0.6 * min(half.x, half.y);
    var out = shadow(sd_round_box(p - vec2<f32>(0.0, 0.03 * cell), half, radius), 0.07 * cell, 0.35);
    let t = clamp((p.y + half.y) / (2.0 * half.y), 0.0, 1.0);
    var colour = mix(KNOB_TOP, KNOB_BOTTOM, smoothstep(0.1, 1.0, t));
    colour += 0.08 * (1.0 - smoothstep(0.0, 0.15, abs(t - 0.22)));
    out = over(out, colour, fill(sd_round_box(p, half, radius)));
    return over(out, WOOD_DARK, 0.4 * hairline(sd_round_box(p, half, radius) + 0.5, 0.8));
}

// The silhouette of the tablet: a rectangle with rounded bottom corners under a gabled roof.
fn sd_ema(p: vec2<f32>, half: vec2<f32>, roof: f32, radius: f32) -> f32 {
    let normal = normalize(vec2<f32>(roof, half.x));
    let slope = dot(vec2<f32>(abs(p.x), p.y + half.y), vec2<f32>(normal.x, -normal.y));
    return max(sd_round_box(p, half, radius), slope);
}

// The tablet: shadow, grained wood, dark edge, little roof with its light trim, the hole.
fn ema(in: Varying, p: vec2<f32>, cell: f32, grain: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let roof = in.shape.z;
    let radius = in.shape.w;
    let d = sd_ema(p, half, roof, radius);
    var out = shadow(sd_ema(p - vec2<f32>(0.0, 0.04 * cell), half, roof, radius), 0.16 * cell, 0.32);
    // Grain: the stretched brush strokes and a fine wave that undulates slightly.
    let wave = sin((p.y + 0.06 * cell * sin(p.x / (0.9 * cell))) * 6.2831853 / (0.085 * cell));
    let colour = in.colour.rgb * (1.0 + 0.2 * grain + 0.012 * wave);
    out = over(out, colour, in.colour.a * fill(d));
    out = over(out, WOOD_DARK, 0.35 * hairline(d + 0.5, 1.0));

    // The little roof: a band along the slopes that juts out a little beyond the edge.
    let band = in.extra.y;
    let lip = 0.05 * cell;
    let normal = normalize(vec2<f32>(roof, half.x));
    let slope = dot(vec2<f32>(abs(p.x), p.y + half.y), vec2<f32>(normal.x, -normal.y));
    let cap = max(max(slope - lip, -(slope + band)), abs(p.x) - half.x - lip);
    let shade = mix(1.08, 0.86, clamp((slope + band) / band, 0.0, 1.0));
    out = over(out, in.accent.rgb * shade * (1.0 + 0.1 * grain), fill(cap));
    out = over(out, WOOD_LIGHT, 0.5 * fill(cap + 0.5) * hairline(slope + band, 0.8));

    // The hole for the cord.
    let hole = length(p - vec2<f32>(0.0, in.extra.x - half.y)) - 0.045 * cell;
    return over(out, WOOD_DARK * 0.6, 0.9 * fill(hole));
}

// A recessed seat: the shaded wood, darker under the top edge, with a thread of light at the
// bottom where the recess rises again.
fn niche(in: Varying, p: vec2<f32>, cell: f32, grain: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let radius = in.shape.z;
    let d = sd_round_box(p, half, radius);
    let dusk = 1.0 - smoothstep(0.0, 0.2 * cell, -sd_round_box(p + vec2<f32>(0.0, 0.07 * cell), half, radius));
    let colour = in.colour.rgb * (1.0 - 0.3 * dusk) * (1.0 + 0.1 * grain);
    var out = over(vec4<f32>(0.0), colour, (in.colour.a + 0.2 * dusk) * fill(d));
    let lower = smoothstep(0.0, 0.5 * half.y, p.y);
    return over(out, WOOD_LIGHT, 0.45 * lower * hairline(d + 0.5, 1.0));
}

// The haze of the hidden row: dense against the golden strips, it fades going down into the field.
fn mist(in: Varying, p: vec2<f32>, weave: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let t = clamp((p.y + half.y) / (2.0 * half.y), 0.0, 1.0);
    let fade = 1.0 - smoothstep(0.0, 1.0, t);
    let alpha = in.colour.a * fade * fade * (1.0 + 0.2 * weave) * fill(sd_box(p, half));
    return vec4<f32>(in.colour.rgb * alpha, alpha);
}

// The menu paper (washi): ivory with fibres, slightly darker towards the edge. A wash of the
// season's colour marks the chosen row: a soft band, with its edge ruffled by the brush strokes
// like a watercolour, that fades towards the sides.
fn paper(in: Varying, p: vec2<f32>, cell: f32, weave: f32, grain: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let d = sd_box(p, half);
    let edge = 1.0 - smoothstep(0.0, 0.45 * cell, -d);
    let colour = in.colour.rgb * (1.0 + 0.05 * weave + 0.03 * grain) * (1.0 - 0.07 * edge);
    var out = over(vec4<f32>(0.0), colour, in.colour.a * fill(d));
    let band = abs(p.y - in.extra.x) - in.extra.y + 0.18 * cell * weave;
    let across = 1.0 - smoothstep(half.x - 1.0 * cell, half.x - 0.1 * cell, abs(p.x - in.extra.z));
    let wash = in.accent.a * (1.0 - smoothstep(-0.2 * cell, 0.1 * cell, band)) * across;
    return over(out, in.accent.rgb, wash * fill(d));
}
