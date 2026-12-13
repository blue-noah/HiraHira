// La montatura del campo e la tavoletta del pannello (ADR 0016), e la carta del menu: un quadrilatero per parte,
// riempito da campi di distanza in pixel. Tutto è tenue: dentro il campo e attorno ai fiori nulla
// deve essere più contrastato dei fiori.

struct Ornament {
    @location(0) centre: vec2<f32>,
    @location(1) half: vec2<f32>,
    @location(2) size: vec2<f32>,
    // Il genere e il lato di una cella in pixel.
    @location(3) kind_cell: vec2<f32>,
    @location(4) shape: vec4<f32>,
    @location(5) extra: vec4<f32>,
    @location(6) colour: vec4<f32>,
    @location(7) accent: vec4<f32>,
    // Quanto spegnere il colore verso i grigi: in pausa.
    // Quanto spegnere il colore verso i grigi, in pausa, e quanto si vede tutto.
    @location(8) grey_opacity: vec2<f32>,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    // La posizione in pixel dal centro, y verso il basso.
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

// L'ombra portata: un marrone quasi nero.
const SHADOW: vec3<f32> = vec3<f32>(0.08, 0.06, 0.05);
// L'oro opaco delle strisce e dei filetti, scuro e chiaro.
const GOLD_DEEP: vec3<f32> = vec3<f32>(0.62, 0.52, 0.36);
const GOLD_LIGHT: vec3<f32> = vec3<f32>(0.86, 0.76, 0.55);
const STRIP_OPACITY: f32 = 0.7;
const HAIRLINE_OPACITY: f32 = 0.55;
// Quanto si alzano le linee del motivo sulla seta.
const MOTIF_CONTRAST: f32 = 0.33;
// I fili delle colonne nel velo.
const THREAD_OPACITY: f32 = 0.05;
// La lacca del bastone e del rullo: in alto, a metà, in basso.
const LACQUER_TOP: vec3<f32> = vec3<f32>(0.47, 0.36, 0.31);
const LACQUER_MID: vec3<f32> = vec3<f32>(0.3, 0.22, 0.18);
const LACQUER_BOTTOM: vec3<f32> = vec3<f32>(0.15, 0.09, 0.06);
// Il metallo brunito dei pomoli.
const KNOB_TOP: vec3<f32> = vec3<f32>(0.74, 0.63, 0.43);
const KNOB_BOTTOM: vec3<f32> = vec3<f32>(0.4, 0.31, 0.2);
// Il legno in ombra: orlo della tavoletta e foro.
const WOOD_DARK: vec3<f32> = vec3<f32>(0.33, 0.24, 0.18);
const WOOD_LIGHT: vec3<f32> = vec3<f32>(0.74, 0.62, 0.52);

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let p = in.local;
    let cell = in.kind_cell.y;
    // Le pennellate danno la trama: alla seta in tondo, al legno allungate in orizzontale come le
    // venature. Si campionano qui, prima di scegliere il genere.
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
    // In pausa tutto si spegne verso i grigi, come lo sfondo e i fiori; il colore è premoltiplicato,
    // quindi anche il suo grigio lo è.
    let grey = dot(out.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(mix(out.rgb, vec3<f32>(grey), in.grey.x), out.a) * in.grey.y;
}

// --- Strumenti -------------------------------------------------------------------------------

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

// Quanto un pixel è dentro una forma di cui `d` è la distanza dal bordo: un pixel di sfumatura.
fn fill(d: f32) -> f32 {
    return clamp(0.5 - d, 0.0, 1.0);
}

// Una linea larga `width` pixel a distanza `d` dal suo asse.
fn hairline(d: f32, width: f32) -> f32 {
    return clamp(0.5 * width + 0.5 - abs(d), 0.0, 1.0);
}

// Un colore con opacità sopra ciò che c'è già, tutto premoltiplicato.
fn over(below: vec4<f32>, colour: vec3<f32>, alpha: f32) -> vec4<f32> {
    return vec4<f32>(colour * alpha, alpha) + below * (1.0 - alpha);
}

// Un'ombra morbida della forma di distanza `d`, larga `blur`.
fn shadow(d: f32, blur: f32, strength: f32) -> vec4<f32> {
    let alpha = strength * (1.0 - smoothstep(-0.3 * blur, blur, d));
    return vec4<f32>(SHADOW * alpha, alpha);
}

// --- I motivi della seta: la distanza dalla linea più vicina, in pixel ----------------------

// Asanoha: una griglia di triangoli; da ogni vertice un raggio verso il centro del triangolo.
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

// Seigaiha: file di cupole sfalsate, ognuna con quattro archi; quelle più in basso coprono le altre.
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

// Shippō: cerchi su una griglia quadrata, ognuno passa per il centro dei quadrati vicini.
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

// Un esagono con i lati piatti in alto e in basso; `apothem` è la distanza dei lati dal centro.
fn sd_hexagon(p: vec2<f32>, apothem: f32) -> f32 {
    let k = vec3<f32>(-0.8660254, 0.5, 0.57735027);
    var q = abs(p);
    q -= 2.0 * min(dot(k.xy, q), 0.0) * k.xy;
    q -= vec2<f32>(clamp(q.x, -k.z * apothem, k.z * apothem), apothem);
    return length(q) * sign(q.y);
}

// Kikkō: esagoni affiancati, ognuno con un esagono più piccolo dentro.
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

// --- Le parti ---------------------------------------------------------------------------------

// La seta attorno al campo: ombra, seta velata con il motivo, il cielo che schiarisce verso il
// campo, le strisce dorate sopra e sotto, i filetti.
fn silk(in: Varying, p: vec2<f32>, cell: f32, weave: f32) -> vec4<f32> {
    let outer = in.shape.xy;
    let hole = in.shape.zw;
    let q = p - vec2<f32>(0.0, in.extra.x);
    let strip = 0.1 * cell;
    let d_outer = sd_box(p, outer);
    let d_hole = sd_box(q, hole);
    var out = shadow(sd_box(p - vec2<f32>(0.0, 0.04 * cell), outer), 0.16 * cell, 0.3);
    out *= clamp(d_hole + 0.5, 0.0, 1.0);

    let lines = mix(motif(p, in.extra.y, cell), motif(p, in.extra.z, cell), in.extra.w);
    var colour = in.colour.rgb * (1.0 + 0.07 * weave);
    colour = mix(colour, min(colour * 1.15 + 0.07, vec3<f32>(1.0)), lines * MOTIF_CONTRAST);
    // Il cielo del rotolo: sopra il campo la seta schiarisce verso i fiori, come nebbia.
    let sky_top = -outer.y;
    let sky_bottom = in.extra.x - hole.y - strip;
    let rise = clamp((p.y - sky_top) / (sky_bottom - sky_top), 0.0, 1.0);
    let across = 1.0 - smoothstep(hole.x - 0.5 * cell, hole.x + 0.15 * cell, abs(p.x));
    let glow = in.accent.a * rise * rise * across * step(p.y, sky_bottom);
    colour = mix(colour, in.accent.rgb, glow);
    let inside = fill(d_outer) * clamp(d_hole + 0.5, 0.0, 1.0);
    out = over(out, colour, in.colour.a * inside);

    // Le strisce ichimonji: oro opaco con un broccato di puntini.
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

    // I filetti: attorno a campo e strisce, e appena dentro l'orlo della seta, più spento.
    let frame = hairline(sd_box(q, hole + vec2<f32>(0.0, strip)), 1.0);
    out = over(out, GOLD_LIGHT, HAIRLINE_OPACITY * frame);
    out = over(out, GOLD_DEEP, 0.5 * HAIRLINE_OPACITY * hairline(d_outer + 0.5, 1.0));
    return out;
}

// Il velo dentro il campo: un'ombra tinta, più densa verso gli orli e sotto la seta, con i fili
// delle colonne appena visibili.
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

// Il bastone e il rullo: una capsula laccata, con un riflesso lungo.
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

// Un pomolo: metallo brunito, con il riflesso in alto.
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

// La sagoma della tavoletta: un rettangolo con gli angoli in basso arrotondati sotto un tetto a
// due falde.
fn sd_ema(p: vec2<f32>, half: vec2<f32>, roof: f32, radius: f32) -> f32 {
    let normal = normalize(vec2<f32>(roof, half.x));
    let slope = dot(vec2<f32>(abs(p.x), p.y + half.y), vec2<f32>(normal.x, -normal.y));
    return max(sd_round_box(p, half, radius), slope);
}

// La tavoletta: ombra, legno venato, orlo scuro, tettuccio con il suo filo chiaro, il foro.
fn ema(in: Varying, p: vec2<f32>, cell: f32, grain: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let roof = in.shape.z;
    let radius = in.shape.w;
    let d = sd_ema(p, half, roof, radius);
    var out = shadow(sd_ema(p - vec2<f32>(0.0, 0.04 * cell), half, roof, radius), 0.16 * cell, 0.32);
    // Venature: le pennellate allungate e un'onda fine che ondeggia appena.
    let wave = sin((p.y + 0.06 * cell * sin(p.x / (0.9 * cell))) * 6.2831853 / (0.085 * cell));
    let colour = in.colour.rgb * (1.0 + 0.2 * grain + 0.012 * wave);
    out = over(out, colour, in.colour.a * fill(d));
    out = over(out, WOOD_DARK, 0.35 * hairline(d + 0.5, 1.0));

    // Il tettuccio: una fascia lungo le falde che sporge di poco oltre l'orlo.
    let band = in.extra.y;
    let lip = 0.05 * cell;
    let normal = normalize(vec2<f32>(roof, half.x));
    let slope = dot(vec2<f32>(abs(p.x), p.y + half.y), vec2<f32>(normal.x, -normal.y));
    let cap = max(max(slope - lip, -(slope + band)), abs(p.x) - half.x - lip);
    let shade = mix(1.08, 0.86, clamp((slope + band) / band, 0.0, 1.0));
    out = over(out, in.accent.rgb * shade * (1.0 + 0.1 * grain), fill(cap));
    out = over(out, WOOD_LIGHT, 0.5 * fill(cap + 0.5) * hairline(slope + band, 0.8));

    // Il foro del cordino.
    let hole = length(p - vec2<f32>(0.0, in.extra.x - half.y)) - 0.045 * cell;
    return over(out, WOOD_DARK * 0.6, 0.9 * fill(hole));
}

// Una sede incavata: il legno in ombra, più scuro sotto l'orlo in alto, con un filo di luce in
// basso dove l'incavo risale.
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

// La foschia della riga nascosta: densa contro le strisce dorate, svanisce scendendo nel campo.
fn mist(in: Varying, p: vec2<f32>, weave: f32) -> vec4<f32> {
    let half = in.shape.xy;
    let t = clamp((p.y + half.y) / (2.0 * half.y), 0.0, 1.0);
    let fade = 1.0 - smoothstep(0.0, 1.0, t);
    let alpha = in.colour.a * fade * fade * (1.0 + 0.2 * weave) * fill(sd_box(p, half));
    return vec4<f32>(in.colour.rgb * alpha, alpha);
}

// La carta del menu (washi): avorio con le fibre, appena più scura verso l'orlo. Una velatura del
// colore della stagione segna la riga scelta: una banda morbida, con l'orlo mosso dalle pennellate
// come un acquerello, che svanisce verso i lati.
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
