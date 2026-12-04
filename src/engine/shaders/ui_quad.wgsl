struct ScreenUniform {
    resolution: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0)
var<uniform> screen: ScreenUniform;

struct QuadIn {
    @location(0) rect: vec4<f32>,         // x, y, w, h in pixels
    @location(1) color: vec4<f32>,        // fill rgba (in perceptual sRGB)
    @location(2) border_color: vec4<f32>, // border rgba (in perceptual sRGB)
    @location(3) style: vec4<f32>,        // x = radius_px, y = border_px, z = glow_px, w = kind (0=box, 1=ring_arc)
    @location(4) extra: vec4<f32>,        // x = arc_fraction, y = ring_thickness, z = glass_sheen (0..1), w = unused
};

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) local_px: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) color: vec4<f32>,
    @location(3) border_color: vec4<f32>,
    @location(4) style: vec4<f32>,
    @location(5) extra: vec4<f32>,
};

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    let lo = clamped / 12.92;
    let hi = pow((clamped + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, clamped <= vec3<f32>(0.04045));
}

@vertex
fn vs_main(@builtin(vertex_index) v_idx: u32, inst: QuadIn) -> VsOut {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0),
        vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 1.0),
    );

    let pad = max(inst.style.z, 2.0);
    let c = corners[v_idx];
    let x = inst.rect.x - pad + c.x * (inst.rect.z + pad * 2.0);
    let y = inst.rect.y - pad + c.y * (inst.rect.w + pad * 2.0);

    let ndc_x = (x / screen.resolution.x) * 2.0 - 1.0;
    let ndc_y = 1.0 - (y / screen.resolution.y) * 2.0;

    var out: VsOut;
    out.pos = vec4<f32>(ndc_x, ndc_y, 0.0, 1.0);
    out.half_size = inst.rect.zw * 0.5;
    out.local_px = vec2<f32>(x, y) - (inst.rect.xy + out.half_size);
    out.color = inst.color;
    out.border_color = inst.border_color;
    out.style = inst.style;
    out.extra = inst.extra;
    return out;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let clamped_r = min(r, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(clamped_r, clamped_r);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0, 0.0))) - clamped_r;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let kind = i32(round(in.style.w));

    if (kind == 1) {
        let radius = min(in.half_size.x, in.half_size.y) - in.extra.y * 0.5 - 1.0;
        let thick = max(in.extra.y, 2.0) * 0.5;
        let d_ring = abs(length(in.local_px) - radius) - thick;
        let ring_aa = 1.0 - smoothstep(-0.75, 0.75, d_ring);
        if (ring_aa <= 0.001) {
            discard;
        }
        let angle = atan2(in.local_px.x, -in.local_px.y);
        let norm_angle = select(angle, angle + 6.2831853, angle < 0.0) / 6.2831853;
        let frac = clamp(in.extra.x, 0.0, 1.0);
        let in_arc = step(norm_angle, frac);
        let chosen = mix(in.border_color, in.color, in_arc);
        return vec4<f32>(srgb_to_linear(chosen.rgb), chosen.a * ring_aa);
    }

    let d = sd_rounded_box(in.local_px, in.half_size, in.style.x);
    let aa = 0.85;

    let fill_mask = 1.0 - smoothstep(-aa, aa, d);
    let border_w = in.style.y;
    let border_mask = select(
        0.0,
        (1.0 - smoothstep(-aa, aa, d)) * smoothstep(-aa, aa, d + border_w),
        border_w > 0.05
    );

    // Modern 2026 dark smoked-glass finish: NO 2010 glossy top gradient!
    // Only a razor-thin 1px specular top rim + ultra-subtle depth tone.
    var base_srgb = in.color.rgb;
    let glass = in.extra.z;
    if (glass > 0.01 && fill_mask > 0.001) {
        let top_px = in.local_px.y + in.half_size.y;
        let top_hairline = smoothstep(1.6, 0.0, top_px) * 0.11 * glass;
        let norm_y = clamp(top_px / max(in.half_size.y * 2.0, 1.0), 0.0, 1.0);
        let subtle_depth = (1.0 - norm_y) * 0.016 * glass;
        base_srgb = clamp(base_srgb + vec3<f32>(top_hairline + subtle_depth), vec3<f32>(0.0), vec3<f32>(1.0));
    }

    let glow_px = in.style.z;
    var glow_alpha = 0.0;
    if (glow_px > 0.5 && d > 0.0) {
        glow_alpha = exp(-d / (glow_px * 0.42)) * 0.24 * in.border_color.a;
    }

    let fill_lin = srgb_to_linear(base_srgb);
    let border_lin = srgb_to_linear(in.border_color.rgb);

    var out_rgb = fill_lin * fill_mask * in.color.a;
    var out_a = fill_mask * in.color.a;

    if (border_mask > 0.001 && in.border_color.a > 0.001) {
        let ba = border_mask * in.border_color.a;
        out_rgb = mix(out_rgb, border_lin * ba, border_mask);
        out_a = max(out_a, ba);
    }

    if (glow_alpha > 0.001) {
        out_rgb += border_lin * glow_alpha;
        out_a = max(out_a, glow_alpha);
    }

    if (out_a <= 0.001) {
        discard;
    }

    return vec4<f32>(out_rgb / max(out_a, 0.001), out_a);
}
