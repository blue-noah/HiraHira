// The petals of the vector blossoms (ADR 0010): the shape comes from the vertices, tessellated at
// start-up; the place, the colours and the light come from the instance.

struct Vertex {
    // The position in petal units: the base at (0, 0), the tip towards (0, 1).
    @location(0) position: vec2<f32>,
    // The distance from the edge and the height in the gradient, from 0 at the base to 1 at the tip.
    @location(1) shape: vec2<f32>,
};

struct Petal {
    @location(2) x_axis: vec2<f32>,
    @location(3) y_axis: vec2<f32>,
    @location(4) origin: vec2<f32>,
    @location(5) centre: vec2<f32>,
    @location(6) radius: vec2<f32>,
    // Base colour and opacity.
    @location(7) base: vec4<f32>,
    // Body colour and strength of the brush strokes.
    @location(8) middle: vec4<f32>,
    // Tip colour and strength of the rim.
    @location(9) tip: vec4<f32>,
    @location(10) light: vec3<f32>,
    @location(11) brush: vec2<f32>,
    // The centre of the shine band along the blossom's diagonal.
    @location(12) shine: f32,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    // The position in the blossom, aligned to the screen: for the light from the top left.
    @location(0) flower: vec2<f32>,
    @location(1) brush: vec2<f32>,
    @location(2) shape: vec2<f32>,
    @location(3) base: vec4<f32>,
    @location(4) middle: vec4<f32>,
    @location(5) tip: vec4<f32>,
    @location(6) light: vec3<f32>,
    @location(7) shine: f32,
};

// The brush strokes cover a square with this side, in petal units, then repeat: large enough to read
// on a 50-pixel blossom.
const BRUSH_SPAN: f32 = 2.6;
// How far the texture's strokes move away from neutral grey.
const BRUSH_CONTRAST: f32 = 1.4;
// Where the gradient passes from the base colour to the body colour.
const MIDDLE: f32 = 0.45;
// The light from the top left: how much it lightens the most lit edge of the blossom; it fades out
// towards the bottom right.
const HIGHLIGHT: f32 = 0.16;
// The watercolour rim: a wide, faint band, then a thin, darker line.
const RIM_WIDTH: f32 = 0.08;
const RIM: f32 = 0.28;
const LINE_WIDTH: f32 = 0.035;
const LINE: f32 = 0.65;
// The shine: a band that runs along the diagonal from the top left, twice this length in blossom
// units; how wide it is, as a fraction of the diagonal, and how much it lightens.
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

    // The brush strokes in overlay: neutral grey leaves the colour as it is.
    let stroke = clamp(0.5 + (textureSample(brush_texture, brush_sampler, in.brush).r - 0.5) * BRUSH_CONTRAST, 0.0, 1.0);
    let low = 2.0 * colour * stroke;
    let high = 1.0 - 2.0 * (1.0 - colour) * (1.0 - stroke);
    colour = mix(colour, select(low, high, colour > vec3<f32>(0.5)), in.middle.a);

    // The rim darkens towards the base colour, like watercolour that pools.
    let rim = max(RIM * (1.0 - smoothstep(0.0, RIM_WIDTH, edge)), LINE * (1.0 - smoothstep(0.4 * LINE_WIDTH, LINE_WIDTH, edge)));
    colour = mix(colour, in.base.rgb, rim * in.tip.a);

    // The edge fades over one pixel: no jaggies without multisampling.
    let coverage = clamp(edge / max(fwidth(edge), 1e-5), 0.0, 1.0);
    let alpha = in.base.a * coverage;
    let toward = dot(in.flower, vec2<f32>(-0.70710677, 0.70710677));
    let highlight = HIGHLIGHT * clamp((toward + 0.99) / 2.4, 0.0, 1.0);
    let diagonal = (in.flower.x - in.flower.y + SHINE_SPAN) / (2.0 * SHINE_SPAN);
    let glint = SHINE * max(0.0, 1.0 - abs(diagonal - in.shine) / SHINE_WIDTH);
    return vec4<f32>((colour + highlight + glint) * alpha + in.light * coverage, alpha);
}
