// Sfondi e pannelli: un quadrilatero per istanza, quattro vertici in striscia generati dall'indice.

struct Instance {
    @location(0) centre: vec2<f32>,
    @location(1) axis_x: vec2<f32>,
    @location(2) axis_y: vec2<f32>,
    @location(3) uv_min: vec2<f32>,
    @location(4) uv_max: vec2<f32>,
    @location(5) colour: vec4<f32>,
    @location(6) grey: f32,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) grey: f32,
};

@vertex
fn vertex_main(@builtin(vertex_index) index: u32, instance: Instance) -> Varying {
    let corner = vec2<f32>(f32(index & 1u), f32(index >> 1u));
    let side = corner * 2.0 - 1.0;
    var out: Varying;
    out.position = vec4<f32>(instance.centre + side.x * instance.axis_x + side.y * instance.axis_y, 0.0, 1.0);
    out.uv = vec2<f32>(
        mix(instance.uv_min.x, instance.uv_max.x, corner.x),
        mix(instance.uv_max.y, instance.uv_min.y, corner.y),
    );
    out.colour = instance.colour;
    out.grey = instance.grey;
    return out;
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let colour = textureSample(image, image_sampler, in.uv) * in.colour;
    // In pausa il colore si spegne verso il suo grigio (Rec. 709, come in `frame.rs`).
    let grey = dot(colour.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(mix(colour.rgb, vec3<f32>(grey), in.grey), colour.a);
}
