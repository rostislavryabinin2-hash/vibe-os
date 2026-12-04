struct BackdropUniforms {
    resolution: vec2<f32>,
    pointer: vec2<f32>,
    accent: vec4<f32>,
    params: vec4<f32>, // x = style_id (0=Orbit, 1=Monolith, 2=Spine), y = focus_dim, z = pulse, w = unused
};

@group(0) @binding(0)
var<uniform> u: BackdropUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var out: VsOut;
    let x = f32((idx & 1u) << 2u) - 1.0;
    let y = f32((idx & 2u) << 1u) - 1.0;
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let px = in.uv * u.resolution;
    let style = i32(round(u.params.x));
    let ptr_px = u.pointer * u.resolution;
    let dist_ptr = length(px - ptr_px);

    if (style == 0) {
        // CONCEPT 1: ORBIT COCKPIT — deep obsidian field, polar telemetry rings, subtle cursor light
        let center = u.resolution * vec2<f32>(0.42, 0.54);
        let d_center = length(px - center);

        var col = vec3<f32>(0.028, 0.033, 0.046);
        let rad_grad = exp(-d_center * 0.0016);
        col += vec3<f32>(0.025, 0.036, 0.055) * rad_grad;

        // Polar concentric guide rings
        let r1 = abs(d_center - 190.0);
        let r2 = abs(d_center - 310.0);
        let r3 = abs(d_center - 445.0);
        let ring_line = smoothstep(1.3, 0.0, r1) * 0.14
                      + smoothstep(1.2, 0.0, r2) * 0.10
                      + smoothstep(1.2, 0.0, r3) * 0.06;
        col += vec3<f32>(0.42, 0.62, 0.85) * ring_line;

        // Subtle crosshair axes through orbit center
        let ax = smoothstep(1.0, 0.0, abs(px.x - center.x)) * smoothstep(500.0, 120.0, abs(px.y - center.y));
        let ay = smoothstep(1.0, 0.0, abs(px.y - center.y)) * smoothstep(520.0, 120.0, abs(px.x - center.x));
        col += vec3<f32>(0.25, 0.35, 0.48) * (ax + ay) * 0.08;

        // Reactive soft cursor illumination
        let ptr_glow = exp(-dist_ptr * 0.0045) * 0.12;
        col += u.accent.rgb * ptr_glow;

        return vec4<f32>(col, 1.0);
    } else if (style == 1) {
        // CONCEPT 2: MONOLITH DECK — Teenage Engineering / Dieter Rams tactical instrument surface
        var col = vec3<f32>(0.070, 0.072, 0.076);

        // Crisp 40px architectural dot-matrix / hairlines
        let cell = px % vec2<f32>(40.0, 40.0);
        let dot_d = length(cell - vec2<f32>(0.5, 0.5));
        let dot_mask = smoothstep(1.4, 0.4, dot_d) * 0.12;
        col += vec3<f32>(0.55, 0.56, 0.58) * dot_mask;

        // Major 200px structural lines
        let major_x = smoothstep(1.0, 0.0, abs((px.x % 200.0) - 0.5));
        let major_y = smoothstep(1.0, 0.0, abs((px.y % 200.0) - 0.5));
        col += vec3<f32>(0.26, 0.27, 0.29) * max(major_x, major_y) * 0.16;

        // Subtle warm highlight under pointer (restrained, no neon slop)
        let ptr_spot = exp(-dist_ptr * 0.0065) * 0.045;
        col += u.accent.rgb * ptr_spot;

        return vec4<f32>(col, 1.0);
    } else {
        // CONCEPT 3: KINETIC SPINE — architectural slate minimalism with crisp left rail depth
        var col = vec3<f32>(0.042, 0.048, 0.058);

        // Subtle horizontal drafting strata
        let band = smoothstep(1.0, 0.0, abs((px.y % 72.0) - 0.5));
        col += vec3<f32>(0.22, 0.28, 0.34) * band * 0.08;

        // Spine rail ambient wash on left edge
        let rail_glow = exp(-max(px.x - 110.0, 0.0) * 0.0045) * 0.06;
        col += u.accent.rgb * rail_glow;

        // Subtle cursor sheen
        let ptr_glow = exp(-dist_ptr * 0.005) * 0.07;
        col += u.accent.rgb * ptr_glow;

        return vec4<f32>(col, 1.0);
    }
}
