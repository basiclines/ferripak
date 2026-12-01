use std::ffi::CStr;

pub const VERTEX: &CStr = c"
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
attribute vec2 vertexTexCoord;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform float mirror;
varying vec3 world;
varying vec3 normal;
varying vec2 uv;
varying vec4 projected;
void main() {
    vec4 p = matModel * vec4(vertexPosition, 1.0);
    vec3 n = (matNormal * vec4(vertexNormal, 0.0)).xyz;
    world = vec3(p.x, p.y * mirror, p.z);
    normal = vec3(n.x, n.y * mirror, n.z);
    uv = vertexTexCoord;
    projected = mvp * vec4(vertexPosition, 1.0);
    gl_Position = projected;
}";

pub const LIT: &CStr = c"
precision highp float;
varying vec3 world;
varying vec3 normal;
varying vec2 uv;
varying vec4 projected;
uniform vec4 colDiffuse;
uniform vec4 surface;
uniform vec3 eye;
uniform vec3 pillPosition;
uniform vec3 pillLight;
uniform sampler2D texture1;
const float PI = 3.14159265;
vec3 fresnel(float cosine, vec3 base) {
    return base + (1.0 - base) * pow(1.0 - cosine, 5.0);
}
vec3 light(vec3 n, vec3 v, vec3 l, vec3 radiance, vec3 albedo, float metal, float rough) {
    vec3 h = normalize(v + l);
    float nv = max(dot(n, v), 0.001);
    float nl = max(dot(n, l), 0.0);
    float nh = max(dot(n, h), 0.0);
    float a = rough * rough;
    float a2 = a * a;
    float d = nh * nh * (a2 - 1.0) + 1.0;
    float distribution = a2 / max(PI * d * d, 0.0001);
    float k = (rough + 1.0) * (rough + 1.0) * 0.125;
    float geometry = nv / (nv * (1.0 - k) + k) * nl / (nl * (1.0 - k) + k);
    vec3 f = fresnel(max(dot(h, v), 0.0), mix(vec3(0.04), albedo, metal));
    vec3 specular = distribution * geometry * f / max(4.0 * nv * nl, 0.001);
    return ((1.0 - f) * (1.0 - metal) * albedo / PI + specular) * radiance * nl;
}
vec3 film(vec3 x) {
    return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), 0.0, 1.0);
}
void main() {
    vec3 n = normalize(normal);
    vec3 v = normalize(eye - world);
    vec3 albedo = pow(colDiffuse.rgb, vec3(2.2));
    float metal = surface.x;
    float rough = surface.y;
    float seam = 0.0;
    if (surface.w > 0.5) {
        vec2 cell = fract(world.xz);
        vec2 edges = min(cell, 1.0 - cell);
        seam = 1.0 - smoothstep(0.008, 0.025, min(edges.x, edges.y));
        float tile = fract(sin(dot(floor(world.xz), vec2(127.1, 311.7))) * 43758.5453);
        albedo *= (0.82 + tile * 0.18) * (1.0 - seam * 0.78);
        rough = mix(rough, 0.8, seam);
    }
    vec3 color = light(n, v, normalize(vec3(-0.55, 1.0, 0.3)), vec3(5.0, 4.5, 3.8), albedo, metal, rough);
    color += light(n, v, normalize(vec3(0.6, 0.5, -0.8)), vec3(1.1, 2.4, 3.6), albedo, metal, rough);
    vec3 toPill = pillPosition - world;
    color += light(n, v, normalize(toPill), pillLight * 12.0 / (1.0 + dot(toPill, toPill)), albedo, metal, rough);
    vec3 r = reflect(-v, n);
    vec3 environment = mix(vec3(0.025, 0.045, 0.07), vec3(0.32, 0.43, 0.55), r.y * 0.5 + 0.5);
    float strip = pow(max(dot(r, normalize(vec3(-0.5, 1.0, 0.25))), 0.0), mix(180.0, 6.0, rough));
    environment += vec3(3.0, 3.0, 2.8) * strip;
    vec3 f = fresnel(max(dot(n, v), 0.0), mix(vec3(0.04), albedo, metal));
    color += environment * f * (1.0 - rough * 0.55);
    color += albedo * vec3(0.22, 0.3, 0.38) * (1.0 - metal * 0.7);
    color += albedo * surface.z;
    vec3 result = pow(film(color), vec3(1.0 / 2.2));
    if (surface.w > 0.5) {
        vec2 at = projected.xy / projected.w * 0.5 + 0.5;
        vec3 reflection = texture2D(texture1, clamp(at, 0.0, 1.0)).rgb;
        result = mix(result, reflection, (0.17 + 0.15 * pow(1.0 - max(dot(n, v), 0.0), 5.0)) * (1.0 - seam));
    }
    gl_FragColor = vec4(result, colDiffuse.a);
}";

pub const SHADOW: &CStr = c"
precision mediump float;
varying vec2 uv;
uniform vec4 colDiffuse;
void main() {
    vec2 p = abs(uv - 0.5) * 2.0;
    vec2 q = max(p - 0.28, 0.0);
    float shade = exp(-dot(q, q) * 5.5) * (1.0 - smoothstep(0.8, 1.0, max(p.x, p.y)));
    gl_FragColor = vec4(0.005, 0.012, 0.02, shade * colDiffuse.a);
}";

pub const FINISH: &CStr = c"
precision highp float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
float luma(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }
void main() {
    vec2 at = fragTexCoord;
    vec3 center = texture2D(texture0, at).rgb;
    float nw = luma(texture2D(texture0, at + vec2(-1.0, -1.0) * texel).rgb);
    float ne = luma(texture2D(texture0, at + vec2(1.0, -1.0) * texel).rgb);
    float sw = luma(texture2D(texture0, at + vec2(-1.0, 1.0) * texel).rgb);
    float se = luma(texture2D(texture0, at + vec2(1.0, 1.0) * texel).rgb);
    float middle = luma(center);
    vec2 direction = vec2(-((nw + ne) - (sw + se)), (nw + sw) - (ne + se));
    float reduce = max((nw + ne + sw + se) * 0.03125, 0.0078125);
    direction = clamp(direction / (min(abs(direction.x), abs(direction.y)) + reduce), -8.0, 8.0) * texel;
    vec3 a = 0.5 * (texture2D(texture0, at - direction / 6.0).rgb + texture2D(texture0, at + direction / 6.0).rgb);
    vec3 b = a * 0.5 + 0.25 * (texture2D(texture0, at - direction * 0.5).rgb + texture2D(texture0, at + direction * 0.5).rgb);
    float low = min(middle, min(min(nw, ne), min(sw, se)));
    float high = max(middle, max(max(nw, ne), max(sw, se)));
    float lb = luma(b);
    vec3 color = lb < low || lb > high ? a : b;
    vec2 p = at - 0.5;
    gl_FragColor = vec4(color * (1.0 - dot(p, p) * 0.42), 1.0);
}";
