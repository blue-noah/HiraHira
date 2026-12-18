// The letters of the text (ADR 0021): the shape comes from the vertices, tessellated at start-up; the
// place, the size and the ink come from the instance. Every contour has a fringe one pixel wide: the
// inner side moves half a pixel towards the fill, the outer one half a pixel outwards, and the
// coverage fades from one to the other.

struct Vertex {
    // The position in em from the letter's origin, y upwards.
    @location(0) position: vec2<f32>,
    // Outwards from the fill, as long as needed to move both sides of the corner by one.
    @location(1) outward: vec2<f32>,
    // 1 on the inner side of the fringe, 0 on the outer one.
    @location(2) coverage: f32,
};

struct Letter {
    // The origin on the baseline, in normalised device coordinates.
    @location(3) origin: vec2<f32>,
    // One em, in normalised coordinates, horizontally and vertically.
    @location(4) em: vec2<f32>,
    // One pixel, in normalised coordinates.
    @location(5) pixel: vec2<f32>,
    // The ink colour and the opacity.
    @location(6) ink: vec4<f32>,
    // How much the paper shows through the ink, and the offset of the grain.
    @location(7) grain: vec3<f32>,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) coverage: f32,
    @location(1) ink: vec4<f32>,
    @location(2) paper: vec2<f32>,
    @location(3) grain: f32,
};

// The ink grain repeats every this many em: finer than the brush strokes of the petals.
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
    // The ink on the paper: where the grain is light the ink is slightly lighter.
    let fibre = textureSample(brush_texture, brush_sampler, in.paper).r;
    let alpha = in.ink.a * clamp(in.coverage, 0.0, 1.0) * (1.0 - in.grain * (1.0 - fibre));
    return vec4<f32>(in.ink.rgb * alpha, alpha);
}
