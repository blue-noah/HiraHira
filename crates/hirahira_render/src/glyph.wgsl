// Le lettere del testo (ADR 0021): la forma arriva dai vertici, tassellata all'avvio; il posto, la
// misura e l'inchiostro arrivano dall'istanza. Ogni contorno ha una frangia larga un pixel: il lato
// interno si sposta di mezzo pixel verso il pieno, quello esterno di mezzo pixel verso fuori, e la
// copertura sfuma dall'uno all'altro.

struct Vertex {
    // La posizione in em dall'origine della lettera, y verso l'alto.
    @location(0) position: vec2<f32>,
    // Verso fuori dal pieno, lunga quanto serve per spostare di uno i due lati dell'angolo.
    @location(1) outward: vec2<f32>,
    // 1 sul lato interno della frangia, 0 su quello esterno.
    @location(2) coverage: f32,
};

struct Letter {
    // L'origine sulla linea di base, in coordinate normalizzate del dispositivo.
    @location(3) origin: vec2<f32>,
    // Un em, in coordinate normalizzate, in orizzontale e in verticale.
    @location(4) em: vec2<f32>,
    // Un pixel, in coordinate normalizzate.
    @location(5) pixel: vec2<f32>,
    // Il colore dell'inchiostro e l'opacità.
    @location(6) ink: vec4<f32>,
    // Quanto si vede la carta attraverso l'inchiostro, e lo scostamento della trama.
    @location(7) grain: vec3<f32>,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) coverage: f32,
    @location(1) ink: vec4<f32>,
    @location(2) paper: vec2<f32>,
    @location(3) grain: f32,
};

// La trama dell'inchiostro si ripete ogni tanti em: più fitta delle pennellate dei petali.
const GRAIN_SPAN: f32 = 1.7;

@vertex
fn vertex_main(vertex: Vertex, letter: Letter) -> Varying {
    let shift = 0.5 - vertex.coverage;
    var out: Varying;
    let place = letter.origin + vertex.position * letter.em + vertex.outward * shift * letter.pixel;
    out.position = vec4<f32>(place, 0.0, 1.0);
    out.coverage = vertex.coverage;
    out.ink = letter.ink;
    out.paper = vec2<f32>(vertex.position.x, -vertex.position.y) / GRAIN_SPAN + letter.grain.yz;
    out.grain = letter.grain.x;
    return out;
}

@group(0) @binding(0) var brush_texture: texture_2d<f32>;
@group(0) @binding(1) var brush_sampler: sampler;

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    // L'inchiostro sulla carta: dove la trama è chiara l'inchiostro è appena più leggero.
    let fibre = textureSample(brush_texture, brush_sampler, in.paper).r;
    let alpha = in.ink.a * clamp(in.coverage, 0.0, 1.0) * (1.0 - in.grain * (1.0 - fibre));
    return vec4<f32>(in.ink.rgb * alpha, alpha);
}
