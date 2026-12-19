// The title screen, the pond (ADR 0028): one quad per figure, filled by analytic shapes in the
// figure's own units. Nothing is an image: the water, its caustics, the koi, the pads, the lotus,
// the petals, the ripples and the seal are distance fields and curves evaluated per pixel; the only
// texture is the brush-stroke grain generated at start-up (ADR 0010).
//
// The light comes from the top left, as everywhere in the game. Colours are sRGB values, blended as
// they are, like the rest of the game; the output is premultiplied.

struct Figure {
    @location(0) centre: vec2<f32>,
    @location(1) axis_x: vec2<f32>,
    @location(2) axis_y: vec2<f32>,
    @location(3) low: vec2<f32>,
    @location(4) high: vec2<f32>,
    @location(5) a: vec4<f32>,
    @location(6) b: vec4<f32>,
    // The grain offset, two free values and the opacity.
    @location(7) c: vec4<f32>,
    @location(8) motif: u32,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    // The position in the figure's units.
    @location(0) local: vec2<f32>,
    @location(1) @interpolate(flat) motif: u32,
    @location(2) @interpolate(flat) a: vec4<f32>,
    @location(3) @interpolate(flat) b: vec4<f32>,
    @location(4) @interpolate(flat) c: vec4<f32>,
};

const WATER: u32 = 0u;
const SHADOW: u32 = 1u;
const KOI: u32 = 2u;
const RING: u32 = 3u;
const PAD: u32 = 4u;
const LOTUS: u32 = 5u;
const PETAL: u32 = 6u;
const SHADE: u32 = 7u;
const SEAL: u32 = 8u;
const VEIL: u32 = 9u;

const PI: f32 = 3.14159265;
const TAU: f32 = 6.28318531;
// Towards the light, in the window: the top left.
const LIGHT: vec2<f32> = vec2<f32>(-0.70710677, 0.70710677);

// The water: deep teal ink, lighter towards the top left, and the light of the caustics.
const DEEP: vec3<f32> = vec3<f32>(0.0392, 0.1333, 0.1608);   // #0A2229
const MID: vec3<f32> = vec3<f32>(0.0588, 0.1922, 0.2235);    // #0F3139
const SHALLOW: vec3<f32> = vec3<f32>(0.0863, 0.2588, 0.2941); // #16424B
const GLOW: vec3<f32> = vec3<f32>(0.17, 0.36, 0.38);
const CAUSTIC: vec3<f32> = vec3<f32>(0.7216, 0.9216, 0.902);  // #B8EBE6
// The water a koi is seen through, and its shadow.
const MURK: vec3<f32> = vec3<f32>(0.11, 0.3, 0.32);
const UMBRA: vec3<f32> = vec3<f32>(0.012, 0.06, 0.075);
// The koi.
const SNOW: vec3<f32> = vec3<f32>(0.984, 0.965, 0.933);       // #FBF6EE
const HI: vec3<f32> = vec3<f32>(0.851, 0.271, 0.169);         // #D9452B
const SPOT: vec3<f32> = vec3<f32>(0.824, 0.231, 0.165);       // #D23B2A
const GOLD: vec3<f32> = vec3<f32>(0.949, 0.773, 0.416);       // #F2C56A
const AMBER: vec3<f32> = vec3<f32>(0.812, 0.588, 0.212);      // #CF9636
const SUMI: vec3<f32> = vec3<f32>(0.118, 0.102, 0.102);       // #1E1A1A
// The pads.
const PAD_LIGHT: vec3<f32> = vec3<f32>(0.435, 0.604, 0.369);  // #6F9A5E
const PAD_DARK: vec3<f32> = vec3<f32>(0.247, 0.416, 0.271);   // #3F6A45
const PAD_RIM: vec3<f32> = vec3<f32>(0.184, 0.333, 0.216);    // #2F5537
const PAD_VEIN: vec3<f32> = vec3<f32>(0.663, 0.769, 0.561);   // #A9C48F
// The lotus.
const LOTUS_PINK: vec3<f32> = vec3<f32>(0.953, 0.788, 0.827); // #F3C9D3
const LOTUS_TIP: vec3<f32> = vec3<f32>(0.906, 0.651, 0.722);  // #E7A6B8
const LOTUS_LINE: vec3<f32> = vec3<f32>(0.74, 0.47, 0.55);
// The sakura petals: resting, chosen, small; the deeper base and the line of the edge.
const PETAL_BODY: vec3<f32> = vec3<f32>(0.965, 0.89, 0.906);  // #F6E3E7
const PETAL_BASE: vec3<f32> = vec3<f32>(0.851, 0.698, 0.741); // #D9B2BD
const CHOSEN_BODY: vec3<f32> = vec3<f32>(1.0, 0.957, 0.965);  // #FFF4F6
const CHOSEN_BASE: vec3<f32> = vec3<f32>(0.933, 0.729, 0.78); // #EEBAC7
const SMALL_BODY: vec3<f32> = vec3<f32>(0.949, 0.812, 0.847); // #F2CFD8
const PETAL_EDGE: vec3<f32> = vec3<f32>(0.70, 0.49, 0.56);
// The seal: vermilion ink, the character left in the paper's colour.
const VERMILION: vec3<f32> = vec3<f32>(0.70, 0.19, 0.15);
const PAPER: vec3<f32> = vec3<f32>(0.957, 0.914, 0.855);
const NIGHT: vec3<f32> = vec3<f32>(0.008, 0.03, 0.038);

@vertex
fn vertex_main(@builtin(vertex_index) index: u32, figure: Figure) -> Varying {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let local = mix(figure.low, figure.high, corner);
    var out: Varying;
    out.position = vec4<f32>(figure.centre + local.x * figure.axis_x + local.y * figure.axis_y, 0.0, 1.0);
    out.local = local;
    out.motif = figure.motif;
    out.a = figure.a;
    out.b = figure.b;
    out.c = figure.c;
    return out;
}

@group(0) @binding(0) var brush_texture: texture_2d<f32>;
@group(0) @binding(1) var brush_sampler: sampler;

// ---------------------------------------------------------------------------------------------
// Noise.

fn hash21(p: vec2<f32>) -> f32 {
    var q = fract(p * vec2<f32>(123.34, 456.21));
    q += dot(q, q + 45.32);
    return fract(q.x * q.y);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let x = hash21(p);
    return vec2<f32>(x, hash21(p + x * 17.3));
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    return 0.6 * noise(p) + 0.3 * noise(p * 2.03 + 7.1) + 0.1 * noise(p * 4.1 + 3.7);
}

fn sq(x: f32) -> f32 {
    return x * x;
}

fn rotate(p: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

// How much of a pixel a shape covers, from its signed distance `d` (negative inside), with an edge
// `soft` wide on each side: at least the pixel `pixel`, more when blurred.
fn cover(d: f32, pixel: f32, soft: f32) -> f32 {
    let w = max(pixel * 0.75, soft);
    return 1.0 - smoothstep(-w, w, d);
}

fn segment(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / dot(ba, ba), 0.0, 1.0);
    return length(pa - ba * h);
}

// ---------------------------------------------------------------------------------------------
// The water: the caustics are the edges of a Voronoi network that moves slowly, thin and shimmering.

// How far `p` is from the nearest edge of the network, roughly: half the gap between the nearest
// and the second nearest of the moving points, in a single pass over the nine cells around.
fn caustic_layer(p: vec2<f32>, t: f32) -> f32 {
    let cell = floor(p);
    let f = fract(p);
    var first = 8.0;
    var second = 8.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let g = vec2<f32>(f32(i), f32(j));
            let h = hash22(cell + g);
            let o = 0.5 + 0.38 * sin(t * (0.35 + 0.2 * h) + TAU * h);
            let d = length(g + o - f);
            second = min(second, max(first, d));
            first = min(first, d);
        }
    }
    return 0.5 * (second - first);
}

fn water(local: vec2<f32>, a: vec4<f32>, pixel: f32) -> vec4<f32> {
    let p = local * a.xy;
    let t = a.z;
    // Lighter towards the top left, darker at the corners, with no bands.
    let towards = (p - vec2<f32>(-a.x * 0.85, a.y * 1.05)) / vec2<f32>(a.x * 1.9, a.y * 2.3);
    let lit = clamp(1.0 - length(towards), 0.0, 1.0);
    var colour = mix(DEEP, MID, smoothstep(0.05, 0.45, lit));
    colour = mix(colour, SHALLOW, smoothstep(0.4, 0.85, lit));
    colour = mix(colour, GLOW, smoothstep(0.78, 1.0, lit) * 0.55);
    // Slow, very faint depth: the bottom of the pond under the ink.
    let depth = noise(p * 0.9 + vec2<f32>(0.03 * t, -0.02 * t));
    colour *= 0.93 + 0.12 * depth;
    // The caustics: a thin network, with a faint glow around its lines, that shimmers.
    // The network bends: its cells are rounded, not polygons.
    let warp = 0.25 * vec2<f32>(
        sin(p.y * 1.9 + 0.7 * sin(p.x * 1.3) + t * 0.05),
        sin(p.x * 1.7 + 0.7 * sin(p.y * 1.1) - t * 0.04),
    );
    let scale = 1.25;
    let e1 = caustic_layer(p * scale + warp * 1.1, t * 0.45) / scale;
    let e2 = caustic_layer(p * scale * 2.1 - warp * 1.6 + 3.7, t * 0.6) / (scale * 2.1);
    let thin = max(0.0045, pixel * 1.1);
    let line = exp(-sq(e1 / thin)) + 0.32 * exp(-sq(e1 / 0.022));
    let fine = 0.3 * exp(-sq(e2 / (thin * 0.8)));
    // The light comes and goes along the lines: some stretches shine, others fade out.
    let comes = smoothstep(0.3, 0.7, noise(p * 0.75 + vec2<f32>(t * 0.035, -t * 0.02)));
    let shimmer = 0.65 + 0.35 * sin(p.x * 2.3 + p.y * 1.9 + t * 0.9) * sin(p.y * 1.1 - t * 0.6);
    let strength = a.w * (0.35 + 0.8 * lit) * shimmer * (0.2 + 0.8 * comes);
    colour = mix(colour, CAUSTIC, clamp((line + fine) * strength, 0.0, 1.0) * 0.26);
    // A soft vignette: the corners sink into the dark.
    let corner = length(local * vec2<f32>(0.92, 1.0));
    colour *= 1.0 - 0.5 * smoothstep(0.7, 1.45, corner);
    return vec4<f32>(colour, 1.0);
}

// ---------------------------------------------------------------------------------------------
// The koi. Local units are the length of the koi, the head at the origin, pointing to +x.
// a: variety, wave phase, wave amplitude, bend. b: depth, the heading, the shadow's blur, 0.

struct Koi {
    // The signed distances of the body, the pectoral and pelvic fins and the tail.
    body: f32,
    fins: f32,
    tail: f32,
    // Where the pixel is along and across the body, and the body's half width there.
    u: f32,
    n: f32,
    w: f32,
    // The tail's fan: angle from straight back and distance from its root.
    fan: vec2<f32>,
    // The fins' rays.
    ray: f32,
}

fn spine(u: f32, a: vec4<f32>) -> f32 {
    return a.z * u * u * sin(TAU * 0.85 * u - a.y) + a.w * u * u;
}

fn spine_slope(u: f32, a: vec4<f32>) -> f32 {
    let k = TAU * 0.85;
    return a.z * (2.0 * u * sin(k * u - a.y) + u * u * k * cos(k * u - a.y)) + 2.0 * a.w * u;
}

fn half_width(u: f32) -> f32 {
    let v = clamp(u / 0.86, 0.0, 1.0);
    return 0.124 * pow(max(sin(PI * pow(v, 0.72)), 0.0), 0.8) + 0.022 * v;
}

fn ellipse(p: vec2<f32>, radii: vec2<f32>) -> f32 {
    let k = length(p / radii);
    return (k - 1.0) * min(radii.x, radii.y);
}

fn fin(p: vec2<f32>, root: vec2<f32>, direction: f32, size: vec2<f32>) -> vec2<f32> {
    let q = rotate(p - root, -direction);
    let d = ellipse(q - vec2<f32>(size.x, 0.0), size);
    // The rays run from the root to the edge.
    let ray = abs(sin(atan2(q.y, max(q.x, 1e-3)) * 9.0 + length(q) * 8.0));
    return vec2<f32>(d, ray);
}

fn koi_shape(p: vec2<f32>, a: vec4<f32>) -> Koi {
    var k: Koi;
    let u = -p.x;
    let slope = spine_slope(max(u, 0.0), a);
    let n = (p.y - spine(max(u, 0.0), a)) / sqrt(1.0 + slope * slope);
    let w = half_width(u);
    let dw = (half_width(u + 0.01) - half_width(u - 0.01)) / 0.02;
    k.body = max((abs(n) - w) / sqrt(1.0 + dw * dw), max(-u, u - 0.9));
    k.u = u;
    k.n = n;
    k.w = w;
    // The tail: a forked fan from the end of the body, turned as the spine is there.
    let root_u = 0.84;
    let root = vec2<f32>(-root_u, spine(root_u, a));
    let back = normalize(vec2<f32>(-1.0, spine_slope(root_u, a)));
    let q = p - root;
    let along = dot(q, back);
    let side = dot(q, vec2<f32>(-back.y, back.x));
    let angle = atan2(side, along);
    let r = length(q);
    let reach = 0.15 + 0.13 * pow(clamp(abs(angle) / 0.62, 0.0, 1.0), 1.6);
    k.tail = max(r - reach, (abs(angle) - 0.62) * r);
    k.fan = vec2<f32>(angle, r / reach);
    // The pectoral fins, flapping a little, and the pelvic ones, smaller.
    let flap = 0.25 * sin(a.y * 0.5 + 0.6);
    let heading_at = atan2(spine_slope(0.27, a), -1.0);
    let left = fin(p, vec2<f32>(-0.27, spine(0.27, a) + 0.1), heading_at - 0.95 - flap, vec2<f32>(0.075, 0.034));
    let right = fin(p, vec2<f32>(-0.27, spine(0.27, a) - 0.1), heading_at + 0.95 + flap, vec2<f32>(0.075, 0.034));
    let back_at = atan2(spine_slope(0.58, a), -1.0);
    let pelvic_left = fin(p, vec2<f32>(-0.58, spine(0.58, a) + 0.07), back_at - 0.75, vec2<f32>(0.042, 0.02));
    let pelvic_right = fin(p, vec2<f32>(-0.58, spine(0.58, a) - 0.07), back_at + 0.75, vec2<f32>(0.042, 0.02));
    k.fins = min(min(left.x, right.x), min(pelvic_left.x, pelvic_right.x));
    k.ray = select(select(select(pelvic_right.y, pelvic_left.y, pelvic_left.x < pelvic_right.x), right.y, right.x < min(pelvic_left.x, pelvic_right.x)), left.y, left.x <= k.fins);
    return k;
}

// The patches of a koi: 1 where the red is, for kohaku and showa.
fn patches(u: f32, n: f32, w: f32, seed: f32) -> f32 {
    let across = n / max(w, 1e-3);
    let f = fbm(vec2<f32>(u * 4.4 + seed, across * 1.1 + seed * 0.37));
    // A patch on the head, then large broken patches along the back, none at the tail.
    let head = smoothstep(0.26, 0.14, u + 0.05 * across * across) * smoothstep(0.03, 0.08, u);
    let back = smoothstep(0.8, 0.66, u) * smoothstep(0.2, 0.28, u);
    let mask = max(head, back * smoothstep(0.4, 0.47, f)) * smoothstep(1.02, 0.8, abs(across));
    return smoothstep(0.35, 0.6, mask);
}

fn koi_colour(k: Koi, a: vec4<f32>, b: vec4<f32>, grain: f32) -> vec3<f32> {
    let variety = u32(a.x + 0.5);
    let across = k.n / max(k.w, 1e-3);
    var colour = SNOW;
    if (variety == 2u) {
        colour = mix(GOLD, AMBER, smoothstep(0.1, 1.0, abs(across)));
        colour += vec3<f32>(0.08, 0.06, 0.02) * exp(-across * across * 9.0) * smoothstep(0.85, 0.2, k.u);
    } else if (variety == 3u) {
        colour = SUMI;
        let white = smoothstep(0.55, 0.62, fbm(vec2<f32>(k.u * 6.0 + 11.0, across * 1.4 + 3.0)));
        colour = mix(colour, SNOW * 0.92, white * smoothstep(0.9, 0.5, abs(across)));
        colour = mix(colour, HI, patches(k.u, k.n, k.w, 5.3) * 0.95);
    } else if (variety == 1u) {
        let spot = length(vec2<f32>((k.u - 0.13) / 0.058, across / 0.55));
        colour = mix(colour, SPOT, 1.0 - smoothstep(0.92, 1.05, spot));
    } else {
        colour = mix(colour, HI, patches(k.u, k.n, k.w, 1.7));
    }
    // Scales, hinted: rows of small crescents along the back.
    let s = vec2<f32>(k.u / 0.03, k.n / 0.026 + 0.5 * floor(k.u / 0.03));
    let f = fract(s) - 0.5;
    let crescent = length((f - vec2<f32>(0.22, 0.0)) * vec2<f32>(1.0, 0.85));
    let scale = smoothstep(0.38, 0.46, crescent) * (1.0 - smoothstep(0.46, 0.56, crescent));
    let scaled = scale * smoothstep(0.18, 0.28, k.u) * smoothstep(0.86, 0.6, k.u) * smoothstep(0.95, 0.5, abs(across));
    let metallic = select(0.07, 0.16, variety == 2u);
    colour *= 1.0 - metallic * scaled * (1.0 - b.x);
    // A round body: the edges darker, the back catching the light on the lit side.
    let facing = rotate(LIGHT, -b.y).y;
    colour *= 1.0 - 0.2 * across * across;
    colour += vec3<f32>(0.06) * clamp(across * facing, 0.0, 1.0) * (1.0 - abs(across));
    // The dorsal fin: a thin ridge along the back.
    let ridge = (1.0 - smoothstep(0.008, 0.016, abs(k.n))) * smoothstep(0.3, 0.36, k.u) * smoothstep(0.72, 0.64, k.u);
    colour = mix(colour, colour * 0.82 + vec3<f32>(0.04), ridge * 0.6);
    // The eyes, at the sides of the head.
    let eye = min(length(vec2<f32>(k.u - 0.075, k.n - 0.05)), length(vec2<f32>(k.u - 0.075, k.n + 0.05)));
    colour = mix(colour, vec3<f32>(0.06, 0.05, 0.05), 1.0 - smoothstep(0.008, 0.013, eye));
    return colour * (0.96 + 0.08 * grain);
}

fn koi(p: vec2<f32>, a: vec4<f32>, b: vec4<f32>, pixel: f32, grain: f32) -> vec4<f32> {
    let k = koi_shape(p, a);
    let depth = b.x;
    let soft = 0.003 + 0.016 * depth;
    let body = cover(k.body, pixel, soft);
    let tail = cover(k.tail, pixel, soft);
    let fins = cover(k.fins, pixel, soft);
    var colour = koi_colour(k, a, b, grain);
    let variety = u32(a.x + 0.5);
    // The fins and the tail: translucent, lighter than the body, with their rays.
    var fin_colour = select(mix(SNOW, colour, 0.25), mix(GOLD, vec3<f32>(1.0), 0.35), variety == 2u);
    if (variety == 3u) {
        fin_colour = mix(SNOW * 0.9, SUMI, 0.35);
    }
    let rays = 0.85 + 0.15 * smoothstep(0.6, 1.0, k.ray);
    let tail_rays = 0.85 + 0.15 * abs(sin(k.fan.x * 26.0));
    let tail_alpha = tail * (0.62 - 0.3 * k.fan.y);
    let fin_alpha = fins * 0.55;
    // The body over the fins, the fins over the tail.
    var alpha = tail_alpha;
    var rgb = fin_colour * tail_rays * tail_alpha;
    rgb = rgb * (1.0 - fin_alpha) + fin_colour * rays * fin_alpha;
    alpha = alpha * (1.0 - fin_alpha) + fin_alpha;
    rgb = rgb * (1.0 - body) + colour * body;
    alpha = alpha * (1.0 - body) + body;
    // Seen through the water: tinted, softer the deeper it swims.
    let murk = 0.08 + 0.36 * depth;
    let seen = mix(rgb, MURK * alpha, murk);
    let opacity = (0.97 - 0.22 * depth);
    return vec4<f32>(seen, alpha) * opacity;
}

fn koi_shadow(p: vec2<f32>, a: vec4<f32>, b: vec4<f32>, pixel: f32) -> vec4<f32> {
    let k = koi_shape(p, a);
    let soft = b.z;
    let body = cover(k.body, pixel, soft);
    let rest = max(cover(k.tail, pixel, soft), cover(k.fins, pixel, soft)) * 0.6;
    let alpha = max(body, rest) * (0.42 - 0.18 * b.x);
    return vec4<f32>(UMBRA * alpha, alpha);
}

// ---------------------------------------------------------------------------------------------
// A ripple ring: a thin crest catching the light on the side towards it, and a faint trough
// inside. Local units are the radius. a: line width in radii, rotation of the figure.

fn ring(p: vec2<f32>, a: vec4<f32>, pixel: f32) -> vec4<f32> {
    let r = length(p);
    let width = max(a.x, pixel * 0.8);
    let crest = exp(-sq((r - 1.0) / width));
    let trough = exp(-sq((r - 1.0 + 2.6 * width) / (width * 1.4)));
    let towards = dot(rotate(p / max(r, 1e-4), a.y), LIGHT);
    let lit = 0.55 + 0.45 * towards;
    let light = crest * lit;
    let dark = trough * 0.55 * (1.0 - 0.5 * towards);
    return vec4<f32>(CAUSTIC * light, light + dark);
}

// ---------------------------------------------------------------------------------------------
// A lily pad: round with a narrow notch, fine veins, a curled darker rim. Local units are the
// radius, the notch towards +x. a: seed, rotation of the figure.

fn pad(p: vec2<f32>, a: vec4<f32>, pixel: f32, grain: f32) -> vec4<f32> {
    let seed = a.x;
    let r = length(p);
    let angle = atan2(p.y, p.x);
    let rim = 1.0 + 0.016 * sin(3.0 * angle + seed * 2.1) + 0.01 * sin(7.0 * angle + seed * 4.3);
    let notch = 0.11 + 0.03 * smoothstep(0.2, 1.0, r);
    let d_notch = (notch - abs(angle)) * r;
    let d = max(r - rim, d_notch);
    let shape = cover(d, pixel, 0.0);
    // The light on the leaf: the side towards the top left of the window is lighter.
    let world = rotate(p, a.y);
    let towards = dot(world, LIGHT);
    var colour = mix(PAD_DARK, PAD_LIGHT, clamp(0.5 + 0.45 * towards, 0.0, 1.0));
    colour *= 0.92 + 0.1 * fbm(p * 3.0 + seed) + 0.06 * (grain - 0.5);
    // The veins: from the centre to the rim, slightly wavering, some forking halfway.
    let wave = angle + 0.025 * sin(r * 11.0 + seed * 3.0);
    let count = 19.0;
    let gap = abs(fract(wave * count / TAU + 0.5) - 0.5) * TAU / count * r;
    let fork = abs(fract(wave * count * 2.0 / TAU) - 0.5) * TAU / (count * 2.0) * r;
    let vein_width = 0.004 + 0.004 * r;
    let veins = (1.0 - smoothstep(vein_width * 0.4, vein_width + pixel, gap)) * smoothstep(0.06, 0.2, r) * smoothstep(0.97, 0.75, r);
    let forks = (1.0 - smoothstep(vein_width * 0.3, vein_width * 0.8 + pixel, fork)) * smoothstep(0.5, 0.65, r) * smoothstep(0.95, 0.8, r) * 0.6;
    colour = mix(colour, PAD_VEIN, max(veins, forks) * 0.42);
    // The centre where the stem joins.
    colour = mix(colour, PAD_VEIN * 0.95, 1.0 - smoothstep(0.025, 0.045, r));
    // The curled rim: darker, with a thin light lip on the lit side.
    let inside = -d;
    let curl = 1.0 - smoothstep(0.0, 0.085, inside);
    colour = mix(colour, PAD_RIM, curl * 0.7);
    let lip = exp(-sq((inside - 0.06) / 0.018)) * clamp(towards / max(r, 1e-3), 0.0, 1.0);
    colour += vec3<f32>(0.07, 0.09, 0.05) * lip;
    return vec4<f32>(colour * shape, shape);
}

// ---------------------------------------------------------------------------------------------
// The lotus bud seen from above: three rings of pointed petals around a closed heart, and green
// sepals peeking between the outer ones. Local units are the radius.

fn lotus_petal(p: vec2<f32>, angle: f32, length_: f32, width: f32) -> vec3<f32> {
    let q = rotate(p, -angle);
    let t = q.x / length_;
    let half = 0.5 * width * pow(max(1.0 - sq(2.0 * t - 1.0), 0.0), 0.62);
    let d = max(abs(q.y) - half, max(-q.x, q.x - length_));
    return vec3<f32>(d, clamp(t, 0.0, 1.0), q.y / max(half, 1e-3));
}

fn lotus(p: vec2<f32>, a: vec4<f32>, pixel: f32, grain: f32) -> vec4<f32> {
    var rgb = vec3<f32>(0.0);
    var alpha = 0.0;
    let towards = dot(rotate(p, a.y), LIGHT);
    // The sepals.
    for (var i = 0; i < 3; i++) {
        let s = lotus_petal(p, f32(i) * TAU / 3.0 + 0.5, 1.0, 0.42);
        let c = cover(s.x, pixel, 0.0);
        let colour = mix(PAD_DARK, PAD_LIGHT, 0.4 + 0.3 * towards) * (0.9 + 0.1 * s.y);
        rgb = rgb * (1.0 - c) + colour * c;
        alpha = alpha * (1.0 - c) + c;
    }
    // Three rings of petals, from the outside in.
    for (var layer = 0; layer < 3; layer++) {
        let count = select(5, 3, layer == 2);
        let size = 0.92 - 0.24 * f32(layer);
        for (var i = 0; i < count; i++) {
            let angle = f32(i) * TAU / f32(count) + f32(layer) * 0.63;
            let s = lotus_petal(p, angle, size, 0.62 - 0.08 * f32(layer));
            let c = cover(s.x, pixel, 0.0);
            var colour = mix(LOTUS_PINK, LOTUS_TIP, smoothstep(0.35, 1.0, s.y));
            colour *= 0.9 + 0.12 * clamp(0.5 + 0.5 * towards, 0.0, 1.0) + 0.04 * grain;
            let edge = 1.0 - smoothstep(0.0, 0.05 + pixel, -s.x);
            colour = mix(colour, LOTUS_LINE, edge * 0.6);
            let crease = exp(-s.z * s.z * 30.0) * smoothstep(0.2, 0.7, s.y) * 0.12;
            colour *= 1.0 - crease;
            rgb = rgb * (1.0 - c) + colour * c;
            alpha = alpha * (1.0 - c) + c;
        }
    }
    let heart = cover(length(p) - 0.1, pixel, 0.0);
    rgb = rgb * (1.0 - heart) + LOTUS_TIP * 0.92 * heart;
    return vec4<f32>(rgb, alpha);
}

// ---------------------------------------------------------------------------------------------
// A sakura petal: narrow at the base, wide and notched at the end. Local units are half the
// length: the base at x = -1, the notched end at x = 1. a: glow, detail, seed, height.
// b: rotation of the figure, curl.

fn petal_width(t: f32) -> f32 {
    let s = clamp(t, 0.0, 1.0);
    return 0.94 * pow(s, 0.62) * sqrt(max(1.0 - s * s * s, 0.0));
}

fn petal_distance(p: vec2<f32>) -> f32 {
    let t = (p.x + 1.0) * 0.5;
    let w = petal_width(t);
    let dw = (petal_width(t + 0.01) - petal_width(t - 0.01)) / 0.02 * 0.5;
    let profile = (abs(p.y) - w) / sqrt(1.0 + dw * dw);
    let cut = 1.0 - 0.09 * exp(-sq(p.y / 0.085));
    return max(max(profile, p.x - cut), -1.0 - p.x);
}

fn petal(p: vec2<f32>, a: vec4<f32>, b: vec4<f32>, pixel: f32, grain: f32) -> vec4<f32> {
    let glow = a.x;
    let detail = a.y;
    let seed = a.z;
    let height = a.w;
    let d = petal_distance(p);
    let shape = cover(d, pixel, 0.06 * height);
    let t = clamp((p.x + 1.0) * 0.5, 0.0, 1.0);
    // The colours: the chosen petal is clearly brighter; the small ones are a deeper pink.
    let body = mix(mix(SMALL_BODY, PETAL_BODY, detail), CHOSEN_BODY, glow);
    let base = mix(PETAL_BASE, CHOSEN_BASE, glow);
    var colour = mix(base, body, smoothstep(0.02, 0.72, t));
    // Streaks of the deeper pink, fanning out from the base.
    let from_base = p - vec2<f32>(-1.08, 0.0);
    let fan = atan2(from_base.y, from_base.x);
    let streak = noise(vec2<f32>(fan * 10.0 + seed, length(from_base) * 1.2));
    colour = mix(colour, base, streak * (1.0 - smoothstep(0.1, 0.85, t)) * 0.6);
    // Veins from the base, and short ones from the notch.
    let veins = pow(abs(cos(fan * 13.0 + 0.4 * sin(t * 4.0 + seed))), 60.0) * smoothstep(0.08, 0.2, t) * (1.0 - smoothstep(0.5, 0.92, t));
    let from_notch = p - vec2<f32>(0.9, 0.0);
    let notch_angle = atan2(from_notch.y, -from_notch.x);
    let notch_veins = pow(abs(cos(notch_angle * 5.0)), 30.0) * (1.0 - smoothstep(0.03, 0.24, length(from_notch))) * step(0.0, -from_notch.x) * 0.6;
    let edge_fade = smoothstep(0.0, 0.08, -d);
    colour = mix(colour, base * 0.94, max(veins, notch_veins) * edge_fade * (0.18 + 0.12 * detail) * (1.0 - 0.4 * glow));
    // The light: the half towards the top left is lighter; the curled edge catches it on that
    // side and shades on the other.
    let world = rotate(p, b.x);
    let towards = dot(normalize(world + vec2<f32>(1e-4)), LIGHT);
    colour += vec3<f32>(0.025) * dot(world, LIGHT);
    let near_edge = 1.0 - smoothstep(0.0, 0.16, -d);
    colour += vec3<f32>(0.08) * near_edge * clamp(towards, 0.0, 1.0) * b.y;
    colour -= vec3<f32>(0.06, 0.08, 0.07) * near_edge * clamp(-towards, 0.0, 1.0) * b.y;
    colour *= 0.97 + 0.06 * grain;
    // The thin line of the edge, a little deeper: the petal is well defined on the water.
    let line = 1.0 - smoothstep(pixel * 0.6, pixel * 1.6 + 0.012, -d);
    colour = mix(colour, mix(PETAL_EDGE, base, glow * 0.6), line * (0.75 - 0.35 * height));
    colour += vec3<f32>(0.05) * glow;
    let alpha = shape * (1.0 - 0.35 * height);
    return vec4<f32>(min(colour, vec3<f32>(1.0)) * alpha, alpha);
}

// ---------------------------------------------------------------------------------------------
// A soft shadow on the water: a blurred disc. a: softness in radii.

fn shade(p: vec2<f32>, a: vec4<f32>) -> vec4<f32> {
    let d = length(p) - 1.0;
    let alpha = 1.0 - smoothstep(-a.x, a.x, d);
    return vec4<f32>(UMBRA * alpha, alpha);
}

// ---------------------------------------------------------------------------------------------
// The red seal with 花, the character carved out, in the paper's colour. Local units are half
// the side, y upwards.

fn stroke(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    return segment(p, a, b) - 0.085;
}

fn hana(p: vec2<f32>) -> f32 {
    // The grass radical: a long stroke across and two short ones down through it.
    var d = stroke(p, vec2<f32>(-0.7, 0.48), vec2<f32>(0.7, 0.48));
    d = min(d, stroke(p, vec2<f32>(-0.32, 0.76), vec2<f32>(-0.3, 0.22)));
    d = min(d, stroke(p, vec2<f32>(0.32, 0.76), vec2<f32>(0.3, 0.22)));
    // The person: a falling stroke and a long one down.
    d = min(d, stroke(p, vec2<f32>(-0.26, 0.1), vec2<f32>(-0.68, -0.3)));
    d = min(d, stroke(p, vec2<f32>(-0.46, -0.1), vec2<f32>(-0.46, -0.82)));
    // The spoon: a short stroke from the right, and a long one down that turns and hooks up.
    d = min(d, stroke(p, vec2<f32>(0.56, 0.02), vec2<f32>(0.0, -0.3)));
    d = min(d, stroke(p, vec2<f32>(0.08, 0.14), vec2<f32>(0.08, -0.6)));
    d = min(d, stroke(p, vec2<f32>(0.08, -0.6), vec2<f32>(0.18, -0.74)));
    d = min(d, stroke(p, vec2<f32>(0.18, -0.74), vec2<f32>(0.66, -0.74)));
    d = min(d, stroke(p, vec2<f32>(0.66, -0.74), vec2<f32>(0.7, -0.5)));
    return d;
}

fn seal(p: vec2<f32>, pixel: f32, grain: f32) -> vec4<f32> {
    let q = abs(p) - vec2<f32>(0.86);
    let rough = 0.035 * (noise(p * 7.0) - 0.5);
    let square = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 0.1 + rough;
    let ink = cover(square, pixel, 0.0);
    let carved = cover(hana(p) + 0.02 * (noise(p * 11.0 + 3.0) - 0.5), pixel, 0.0);
    var colour = VERMILION * (0.9 + 0.16 * grain);
    colour = mix(colour, PAPER, carved);
    // The ink is uneven where the seal pressed less.
    let alpha = ink * (0.88 + 0.12 * smoothstep(0.2, 0.8, grain));
    return vec4<f32>(colour * alpha, alpha);
}

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    // Derivatives first, while every pixel of the figure takes the same path.
    let dx = dpdx(in.local);
    let dy = dpdy(in.local);
    let pixel = max(length(dx), length(dy));
    let grain_at = in.local * 0.45 + vec2<f32>(in.c.x * 0.37, in.c.x * 0.61);
    let grain = textureSampleGrad(brush_texture, brush_sampler, grain_at, dx * 0.45, dy * 0.45).r;
    var colour = vec4<f32>(0.0);
    switch in.motif {
        case WATER: {
            colour = water(in.local, in.a, pixel * in.a.y);
        }
        case SHADOW: {
            colour = koi_shadow(in.local, in.a, in.b, pixel);
        }
        case KOI: {
            colour = koi(in.local, in.a, in.b, pixel, grain);
        }
        case RING: {
            colour = ring(in.local, in.a, pixel);
        }
        case PAD: {
            colour = pad(in.local, in.a, pixel, grain);
        }
        case LOTUS: {
            colour = lotus(in.local, in.a, pixel, grain);
        }
        case PETAL: {
            colour = petal(in.local, in.a, in.b, pixel, grain);
        }
        case SHADE: {
            colour = shade(in.local, in.a);
        }
        case SEAL: {
            colour = seal(in.local, pixel, grain);
        }
        default: {
            colour = vec4<f32>(NIGHT, 1.0);
        }
    }
    return colour * in.c.w;
}
