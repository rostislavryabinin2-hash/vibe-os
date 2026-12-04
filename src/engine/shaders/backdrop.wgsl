struct BackdropUniforms {
    resolution: vec2<f32>,
    pointer: vec2<f32>,
    base_color: vec4<f32>,
    accent: vec4<f32>,
    params: vec4<f32>, // x = surface_style (0=glass, 1=solid, 2=soft)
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

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let clamped = max(c, vec3<f32>(0.0));
    let lo = clamped / 12.92;
    let hi = pow((clamped + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, clamped <= vec3<f32>(0.04045));
}

fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let px = in.uv * u.resolution;
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = vec2<f32>((in.uv.x - 0.5) * aspect, in.uv.y - 0.5);
    let ptr = vec2<f32>((u.pointer.x - 0.5) * aspect, u.pointer.y - 0.5);
    let style = i32(round(u.params.x));

    // Work in perceptual sRGB space, then encode to linear at output for Bgra8UnormSrgb swapchain.
    var col = u.base_color.rgb;

    // Architectural studio lighting: crisp, modern OLED obsidian with restrained directional glow
    let top_right_light = exp(-dot(p - vec2<f32>(0.62, -0.44), p - vec2<f32>(0.62, -0.44)) * 1.45);
    let bottom_left_fill = exp(-dot(p - vec2<f32>(-0.70, 0.52), p - vec2<f32>(-0.70, 0.52)) * 1.6);

    // Subtle micro-dot studio matrix revealed softly near light sources & pointer (modern hardware feel, zero grid lines)
    let dot_step = 28.0;
    let cell = fract(px / dot_step) - 0.5;
    let dot_dist = length(cell * dot_step);
    let micro_dot = 1.0 - smoothstep(0.55, 1.25, dot_dist);

    let ptr_dist = length(p - ptr);
    let ptr_reveal = exp(-ptr_dist * 3.8);

    if (style == 1) {
        // Solid: pure Swiss matte obsidian monolith
        col += u.accent.rgb * (top_right_light * 0.035);
        col += vec3<f32>(0.012, 0.014, 0.018) * (1.0 - in.uv.y);
    } else if (style == 2) {
        // Soft tint: deep velvety tonal wash of active palette
        col = mix(col, u.accent.rgb * 0.24, 0.22 * (1.0 - in.uv.y * 0.7));
        col += u.accent.rgb * (top_right_light * 0.14 + bottom_left_fill * 0.06);
        col += u.accent.rgb * micro_dot * (0.018 + ptr_reveal * 0.055);
    } else {
        // Glass (default): ultra-deep obsidian + crisp directional studio light + reactive micro-dots
        col += u.accent.rgb * (top_right_light * 0.11 + bottom_left_fill * 0.035);
        col += vec3<f32>(0.025, 0.030, 0.038) * exp(-dot(p - vec2<f32>(0.0, -0.55), p - vec2<f32>(0.0, -0.55)) * 2.2);
        let dot_strength = 0.022 + top_right_light * 0.032 + ptr_reveal * 0.075;
        col += mix(vec3<f32>(0.72, 0.78, 0.85), u.accent.rgb, 0.55) * micro_dot * dot_strength;
    }

    // Subtle pointer ambient aura
    col += u.accent.rgb * ptr_reveal * 0.032;

    // Clean studio vignette
    let vig = 1.0 - smoothstep(0.55, 1.35, length(p));
    col *= (0.86 + 0.14 * vig);

    // Fine 1-LSB dithering to eliminate banding on deep OLED blacks
    let grain = (hash12(px) - 0.5) / 255.0;
    col = clamp(col + vec3<f32>(grain), vec3<f32>(0.0), vec3<f32>(1.0));

    return vec4<f32>(srgb_to_linear(col), 1.0);
}
