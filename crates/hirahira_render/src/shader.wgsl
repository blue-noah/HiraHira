// Backgrounds and panels: one quad per instance, four strip vertices generated from the index.

struct Instance {
    @location(0) centre: vec2<f32>,
    @location(1) axis_x: vec2<f32>,
    @location(2) axis_y: vec2<f32>,
    @location(3) uv_min: vec2<f32>,
    @location(4) uv_max: vec2<f32>,
    @location(5) colour: vec4<f32>,
    @location(6) grey: f32,
    @location(7) water: vec4<f32>,
    @location(8) time: f32,
};

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) colour: vec4<f32>,
    @location(2) grey: f32,
    @location(3) @interpolate(flat) water: vec4<f32>,
    @location(4) @interpolate(flat) time: f32,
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
    out.water = instance.water;
    out.time = instance.time;
    return out;
}

@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var image_sampler: sampler;

const TAU: f32 = 6.2831853;

// The gust that crosses the garden every twelve seconds, from the sixth on, as `gust` in `motion.rs` of the game: every
// speed here is a whole number of turns a minute, so that the minute starts again without a jump.
fn gust(time: f32) -> f32 {
    let since = time - 6.0 - 12.0 * floor((time - 6.0) / 12.0);
    let swell = sin(0.5 * TAU * clamp(since / 2.8, 0.0, 1.0));
    return swell * swell;
}

// How far the branches, in the two top corners of every painting, move at `uv`: a slow sway, stronger
// in a gust, with the leaves trembling.
fn branches(uv: vec2<f32>, time: f32) -> vec2<f32> {
    let where_they_are = smoothstep(0.52, 0.05, uv.y) * smoothstep(0.06, 0.38, abs(uv.x - 0.5));
    let wind = 0.35 + gust(time - uv.x * 1.6);
    let sway = sin(TAU * time * 0.25 + uv.x * 9.0 + uv.y * 4.0);
    let tremble = sin(TAU * time * 1.5 + uv.x * 70.0 + uv.y * 55.0);
    return where_they_are * wind * vec2<f32>(0.0024 * sway + 0.0005 * tremble, 0.0011 * sway + 0.0005 * tremble);
}

// How much of the water there is at `uv`: 1 in the middle of its ellipse, 0 from the edge on.
fn water_at(uv: vec2<f32>, water: vec4<f32>) -> f32 {
    if (water.z <= 0.0) {
        return 0.0;
    }
    let from_centre = (uv - water.xy) / water.zw;
    return 1.0 - smoothstep(0.45, 1.0, length(from_centre));
}

@fragment
fn fragment_main(in: Varying) -> @location(0) vec4<f32> {
    let wet = water_at(in.uv, in.water);
    let ripple = sin(TAU * in.time * 0.4 + in.uv.y * 260.0 + 3.0 * sin(in.uv.x * 23.0 + TAU * in.time * 0.1));
    let uv = in.uv + branches(in.uv, in.time) + wet * vec2<f32>(0.0009 * ripple, 0.0);
    var colour = textureSample(image, image_sampler, uv) * in.colour;
    if (in.water.z > 0.0) {
        // The light changes as thin clouds pass, and glints on the crests of the water.
        let clouds = sin(in.uv.x * 5.0 - TAU * in.time * 0.05 + 1.5 * sin(in.uv.y * 4.0 + TAU * in.time * 0.033333));
        let scatter = sin(in.uv.x * 61.0 + 5.0 * sin(in.uv.y * 47.0)) * sin(in.uv.x * 27.0 - in.uv.y * 91.0 + TAU * in.time * 0.05);
        let glint = wet * smoothstep(0.86, 1.0, ripple) * smoothstep(0.35, 1.0, scatter);
        colour = vec4<f32>(colour.rgb * (1.0 + 0.035 * clouds) + 0.16 * glint * colour.a, colour.a);
    }
    // When paused the colour fades towards its grey (Rec. 709, as in `frame.rs`).
    let grey = dot(colour.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    return vec4<f32>(mix(colour.rgb, vec3<f32>(grey), in.grey), colour.a);
}
