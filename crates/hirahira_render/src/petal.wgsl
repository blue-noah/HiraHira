// I petali dei fiori vettoriali (ADR 0010): la forma arriva dai vertici, tassellata all'avvio; il
// posto, i colori e la luce arrivano dall'istanza.

struct Vertex {
    // La posizione nelle unità del petalo: la base in (0, 0), la punta verso (0, 1).
    @location(0) position: vec2<f32>,
    // La distanza dal bordo e l'altezza nella sfumatura, da 0 alla base a 1 alla punta.
    @location(1) shape: vec2<f32>,
};

struct Petal {
    @location(2) x_axis: vec2<f32>,
    @location(3) y_axis: vec2<f32>,
    @location(4) origin: vec2<f32>,
    @location(5) centre: vec2<f32>,
    @location(6) radius: vec2<f32>,
    // Colore della base e opacità.
    @location(7) base: vec4<f32>,
    // Colore del corpo e forza delle pennellate.
    @location(8) middle: vec4<f32>,
    // Colore della punta e forza del bordo.
    @location(9) tip: vec4<f32>,
    @location(10) light: vec3<f32>,
    @location(11) brush: vec2<f32>,
    // Il centro della banda del riflesso lungo la diagonale del fiore.
    @location(12) shine: f32,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    // La posizione nel fiore, allineata allo schermo: per la luce da in alto a sinistra.
    @location(0) flower: vec2<f32>,
    @location(1) brush: vec2<f32>,
    @location(2) shape: vec2<f32>,
    @location(3) base: vec4<f32>,
    @location(4) middle: vec4<f32>,
    @location(5) tip: vec4<f32>,
    @location(6) light: vec3<f32>,
    @location(7) shine: f32,
};

// Le pennellate coprono un quadrato di questo lato, in unità del petalo, poi si ripetono: abbastanza
// grandi da leggersi su un fiore di 50 pixel.
const BRUSH_SPAN: f32 = 2.6;
// Quanto si allontanano dal grigio neutro i tratti della texture.
const BRUSH_CONTRAST: f32 = 1.4;
// Dove la sfumatura passa dal colore della base a quello del corpo.
const MIDDLE: f32 = 0.45;
// La luce da in alto a sinistra: quanto schiarisce il bordo più illuminato del fiore; si spegne
// verso il basso a destra.
const HIGHLIGHT: f32 = 0.16;
// Il bordo da acquerello: una fascia larga e tenue, poi una riga sottile e più scura.
const RIM_WIDTH: f32 = 0.08;
const RIM: f32 = 0.28;
const LINE_WIDTH: f32 = 0.035;
const LINE: f32 = 0.65;
// Il riflesso: una banda che scorre lungo la diagonale da in alto a sinistra, lunga il doppio di
// questa misura in unità del fiore; quanto è larga, in parti della diagonale, e quanto schiarisce.
const SHINE_SPAN: f32 = 2.6;
const SHINE_WIDTH: f32 = 0.14;
const SHINE: f32 = 0.55;

@vertex
fn vertex_main(vertex: Vertex, petal: Petal) -> Varying {
    let flower = petal.origin + vertex.position.x * petal.x_axis + vertex.position.y * petal.y_axis;
    var out: Varying;
    out.position = vec4<f32>(petal.centre + flower * petal.radius, 0.0, 1.0);
    out.flower = flower;
    out.brush = vec2<f32>(vertex.position.x, -vertex.position.y) / BRUSH_SPAN + petal.brush;
    out.shape = vertex.shape;
    out.base = petal.base;
    out.middle = petal.middle;
    out.tip = petal.tip;
    out.light = petal.light;
    out.shine = petal.shine;
    return out;
}

@group(0) @binding(0) var brush_texture: texture_2d<f32>;
@group(0) @binding(1) var brush_sampler: sampler;

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let edge = in.shape.x;
    let along = in.shape.y;
    var colour = mix(in.base.rgb, in.middle.rgb, clamp(along / MIDDLE, 0.0, 1.0));
    colour = mix(colour, in.tip.rgb, clamp((along - MIDDLE) / (1.0 - MIDDLE), 0.0, 1.0));

    // Le pennellate in sovrapposizione: il grigio neutro lascia il colore com'è.
    let stroke = clamp(0.5 + (textureSample(brush_texture, brush_sampler, in.brush).r - 0.5) * BRUSH_CONTRAST, 0.0, 1.0);
    let low = 2.0 * colour * stroke;
    let high = 1.0 - 2.0 * (1.0 - colour) * (1.0 - stroke);
    colour = mix(colour, select(low, high, colour > vec3<f32>(0.5)), in.middle.a);

    // Il bordo si scurisce verso il colore della base, come l'acquerello che si raccoglie.
    let rim = max(RIM * (1.0 - smoothstep(0.0, RIM_WIDTH, edge)), LINE * (1.0 - smoothstep(0.4 * LINE_WIDTH, LINE_WIDTH, edge)));
    colour = mix(colour, in.base.rgb, rim * in.tip.a);

    // L'orlo sfuma in un pixel: niente scalini senza campionamento multiplo.
    let coverage = clamp(edge / max(fwidth(edge), 1e-5), 0.0, 1.0);
    let alpha = in.base.a * coverage;
    let toward = dot(in.flower, vec2<f32>(-0.70710677, 0.70710677));
    let highlight = HIGHLIGHT * clamp((toward + 0.99) / 2.4, 0.0, 1.0);
    let diagonal = (in.flower.x - in.flower.y + SHINE_SPAN) / (2.0 * SHINE_SPAN);
    let glint = SHINE * max(0.0, 1.0 - abs(diagonal - in.shine) / SHINE_WIDTH);
    return vec4<f32>((colour + highlight + glint) * alpha + in.light * coverage, alpha);
}
