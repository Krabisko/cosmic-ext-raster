// Pixels of the wallpaper: characters over two-coloured cells, soft light, vignette, panels.

struct Cell { fg: vec3f, ch: f32, top: vec3f, pad0: f32, low: vec3f, pad1: f32, light: vec3f, water: f32 }

struct Shape {
    rows: u32,
    cols: u32,
    cw: u32,       // pixels per character
    ch: u32,
    skip: u32,     // pixels of the first row that are above the screen
    height: u32,
    glow: f32,     // 0 or 1
    vignette: f32,
    fine: f32,     // how much finer than 320 columns: light must reach as far
    accent: vec4f, // colours of the desktop; a = 0: leave the scene as it is
    base: vec4f,
    second: vec4f, // for the places a cell marks as warm
    lens: vec4f,   // x, y, size in pixels, strength
}

@group(0) @binding(0) var<uniform> shape: Shape;
@group(0) @binding(1) var<storage, read> cells: array<Cell>;
@group(0) @binding(2) var<storage, read> extra: array<vec4f>; // light of the clock

// -- light is blurred twice, a little and a lot, on the grid of characters --

@group(1) @binding(0) var<storage, read_write> half_done: array<vec4f>;
@group(1) @binding(1) var<storage, read_write> spread: array<vec4f>;

fn bell(d: i32, s: f32) -> f32 {
    let x = f32(d) / s;
    return exp(-0.5 * x * x) / (s * 2.5066283);
}

@compute @workgroup_size(64)
fn across(@builtin(global_invocation_id) id: vec3u) {
    let n = shape.rows * shape.cols;
    if id.x >= n { return; }
    let c = i32(id.x % shape.cols);
    let start = id.x - u32(c);
    var near = vec3f(0);
    var wide = vec3f(0);
    let reach = i32(40 * shape.fine);
    for (var x = max(c - reach, 0); x <= min(c + reach, i32(shape.cols) - 1); x++) {
        let i = start + u32(x);
        let light = min(cells[i].light + extra[i].rgb, vec3f(400));
        wide += light * bell(x - c, 10 * shape.fine);
        if abs(x - c) <= reach / 4 { near += light * bell(x - c, 2.4 * shape.fine); }
    }
    half_done[id.x * 2] = vec4f(near, 0);
    half_done[id.x * 2 + 1] = vec4f(wide, 0);
}

@compute @workgroup_size(64)
fn down(@builtin(global_invocation_id) id: vec3u) {
    let n = shape.rows * shape.cols;
    if id.x >= n { return; }
    let r = i32(id.x / shape.cols);
    let c = id.x % shape.cols;
    var near = vec3f(0);
    var wide = vec3f(0);
    let reach = i32(20 * shape.fine);
    for (var y = max(r - reach, 0); y <= min(r + reach, i32(shape.rows) - 1); y++) {
        let i = (u32(y) * shape.cols + c) * 2;
        wide += half_done[i + 1].rgb * bell(y - r, 5 * shape.fine);
        if abs(y - r) <= reach / 4 { near += half_done[i].rgb * bell(y - r, 1.2 * shape.fine); }
    }
    let sum = min(near, vec3f(255)) * 0.5 + min(wide, vec3f(255)) * 1.5;
    spread[id.x] = vec4f(min(sum, vec3f(230)) * shape.glow, 0);
}

// -- the picture --

@group(1) @binding(2) var<storage, read> light: array<vec4f>;
@group(1) @binding(3) var atlas: texture_2d<f32>;
@group(1) @binding(4) var panels: texture_2d<f32>;

@vertex
fn corner(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1) & 2) * 2 - 1, f32(i & 2) * 2 - 1, 0, 1);
}

fn light_at(r: i32, c: i32) -> vec3f {
    let row = u32(clamp(r, 0, i32(shape.rows) - 1));
    return light[row * shape.cols + u32(clamp(c, 0, i32(shape.cols) - 1))].rgb;
}

@fragment
fn picture(@builtin(position) at: vec4f) -> @location(0) vec4f {
    // a passing mass bends what is behind it
    var seen = at.xy;
    var gain = 0.0;
    if shape.lens.w > 0.0 {
        let d = at.xy - shape.lens.xy;
        let e2 = shape.lens.z * shape.lens.z;
        let d2 = dot(d, d);
        let fade = max(1.0 - d2 / (16.0 * e2), 0.0);
        let k = fade * fade * shape.lens.w;
        seen = clamp(at.xy - d * k * e2 / max(d2, 0.3 * e2), vec2f(0), vec2f(f32(shape.cols * shape.cw) - 1.0, f32(shape.height) - 1.0));
        gain = 0.6 * k * exp(-d2 / (2.0 * e2));
    }
    let x = u32(seen.x);
    let y = u32(seen.y);
    let py = y + shape.skip;
    let r = py / shape.ch;
    let c = x / shape.cw;
    let gy = py % shape.ch;
    let cell = cells[r * shape.cols + c];

    let back = select(cell.top, cell.low, gy * 2 >= shape.ch);
    let ink = textureLoad(atlas, vec2u(u32(cell.ch) * shape.cw + x % shape.cw, gy), 0).r;
    var v = mix(back, cell.fg, ink);

    let place = vec2f((f32(x) + 0.5) / f32(shape.cw), (f32(py) + 0.5) / f32(shape.ch)) - 0.5;
    let low = floor(place);
    let part = place - low;
    let lc = i32(low.x);
    let lr = i32(low.y);
    let l = mix(mix(light_at(lr, lc), light_at(lr, lc + 1), part.x), mix(light_at(lr + 1, lc), light_at(lr + 1, lc + 1), part.x), part.y);
    v += l * (1 - v / 255);
    v += v * gain;

    // Dark parts take the desktop's background, middle ones its accent; the brightest stay white.
    let bright = clamp(dot(v, vec3f(0.3, 0.5, 0.2)) / 255, 0.0, 1.0);
    let graded = mix(mix(shape.base.rgb, mix(shape.accent.rgb, shape.second.rgb, cell.pad0), min(bright * 2, 1.0)), vec3f(255), max(bright * 2 - 1, 0.0));
    // stars with a colour of their own keep it
    let own = cell.pad1 * select(ink, 1.0, cell.ch == 0.0);
    v = mix(v, graded, (0.6 + 0.25 * cell.pad0) * shape.accent.a * (1.0 - own));

    let dx = 2 * f32(c) / f32(shape.cols) - 1;
    let dy = 2 * f32(y) / f32(shape.height) - 1;
    let e = dx * dx * 0.55 + dy * dy * 0.45;
    v = clamp(v * (1 - 0.34 * e * e * shape.vignette), vec3f(0), vec3f(255)) / 255;

    let over = textureLoad(panels, vec2u(at.xy), 0);
    return vec4f(over.rgb + v * (1 - over.a), 1);
}

// -- the finished picture onto a monitor --

@group(0) @binding(0) var finished: texture_2d<f32>;
@group(0) @binding(1) var smooth_sampler: sampler;

struct Spot { @builtin(position) at: vec4f, @location(0) uv: vec2f }

@vertex
fn sheet(@builtin(vertex_index) i: u32) -> Spot {
    let p = vec2f(f32((i << 1) & 2), f32(i & 2));
    return Spot(vec4f(p.x * 2 - 1, 1 - p.y * 2, 0, 1), p);
}

@fragment
fn show(spot: Spot) -> @location(0) vec4f {
    return vec4f(textureSample(finished, smooth_sampler, spot.uv).rgb, 1);
}
