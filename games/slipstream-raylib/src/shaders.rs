//! GLSL ES 1.00 shaders for Slipstream (raylib as-is port):
//! - Lit textured/vertex-colored world shader with biome fog.
//! - Volumetric 24-slice stacked-sprite ship shader reproducing Playbit's ship renderer on the GPU.

use std::ffi::CStr;

/// World geometry shader tuned for VC4: per-vertex lighting & fog so the fragment shader is
/// literally one texture sample + fog mix (zero per-pixel normalize/sqrt/pow!).
pub const WORLD_VERTEX: &CStr = c"
precision mediump float;
attribute vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
uniform mat4 mvp;
uniform mat4 matModel;
uniform vec3 eyePos;
uniform vec2 fogRange;
uniform float unlit;
varying vec2 fragTexCoord;
varying vec4 fragColor;
varying float fragFog;
const vec3 SUN = vec3(-0.35, 0.82, 0.45);
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    vec3 n = normalize((matModel * vec4(vertexNormal, 0.0)).xyz);
    float diff = max(dot(n, SUN), 0.0);
    float hemi = 0.55 + 0.30 * (0.5 * n.y + 0.5);
    float light = mix(hemi + diff * 0.42, 1.0, unlit);
    fragTexCoord = vertexTexCoord;
    fragColor = vec4(vertexColor.rgb * light, vertexColor.a);
    float d = length(world.xyz - eyePos);
    fragFog = clamp((d - fogRange.x) / max(fogRange.y - fogRange.x, 1.0), 0.0, 0.88);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const WORLD_FRAGMENT: &CStr = c"
precision mediump float;
varying vec2 fragTexCoord;
varying vec4 fragColor;
varying float fragFog;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
uniform vec3 fogColor;
uniform float texMix;
void main() {
    vec3 tex = texture2D(texture0, fragTexCoord).rgb;
    vec3 lit = mix(vec3(1.0), tex, texMix) * fragColor.rgb * colDiffuse.rgb;
    gl_FragColor = vec4(mix(lit, fogColor, fragFog), fragColor.a * colDiffuse.a);
}";

/// Volumetric sprite-stack shader for Playbit's 8 ships.
/// Encodes each quad's normalized slice level (0..1 -> slices 1..24) in `vertexColor.r`.
pub const SLICE_VERTEX: &CStr = c"
precision mediump float;
attribute vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
uniform mat4 mvp;
uniform mat4 matModel;
uniform vec3 eyePos;
uniform vec2 fogRange;
varying vec2 fragUv;
varying float fragSlice;
varying float fragFog;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    fragUv = vertexTexCoord;
    fragSlice = vertexColor.r;
    float d = length(world.xyz - eyePos);
    fragFog = clamp((d - fogRange.x) / max(fogRange.y - fogRange.x, 1.0), 0.0, 0.82);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const SLICE_FRAGMENT: &CStr = c"
precision mediump float;
varying vec2 fragUv;
varying float fragSlice;
varying float fragFog;
uniform sampler2D texture0;
uniform sampler2D texture1;
uniform vec4 colDiffuse;
uniform vec4 shipRect;
uniform vec3 fogColor;
uniform float hull;
uniform float pulse;
uniform float bank;
uniform float grey;
void main() {
    vec2 atlasUv = shipRect.xy + fragUv * shipRect.zw;
    vec4 tex = texture2D(texture0, atlasUv);
    if (tex.a < 0.35) discard;
    if (fragSlice < 0.01) {
        gl_FragColor = vec4(colDiffuse.rgb, colDiffuse.a);
        return;
    }
    vec2 hmap = texture2D(texture1, atlasUv).rg;
    if (fragSlice < hmap.x - 0.025 || fragSlice > hmap.y + 0.025) discard;

    vec3 rgb;
    if (fragSlice < hmap.y - 0.075) {
        float shade = 0.65 + fragSlice * 0.60;
        rgb = (tex.rgb * 0.25 + vec3(0.12, 0.14, 0.17)) * shade;
    } else {
        float localY = (fragUv.y - 0.5) * 2.0;
        float r1 = max(1.0 - abs(localY - 0.2 - bank) * 2.5, 0.0);
        float refl = r1 * r1 * r1 * r1 * 0.18;
        rgb = mix(tex.rgb, vec3(0.82, 0.90, 0.94), refl);
    }

    if (hull < 70.0) {
        vec2 local = vec2(fragUv.x * 2.0 - 1.0, (fragUv.y - 0.5) * 0.875);
        vec2 d0 = (local - vec2(-0.22, 0.19)) / vec2(0.18, 0.08);
        float r0 = dot(d0, d0);
        if (r0 < 1.0) rgb *= (0.18 + r0 * 0.38);
        if (hull < 40.0) {
            vec2 d1 = (local - vec2(0.26, -0.14)) / vec2(0.18, 0.08);
            float r1 = dot(d1, d1);
            if (r1 < 1.0) {
                rgb *= (0.18 + r1 * 0.38);
                if (r1 < 0.5 && abs(d1.y) < 0.22) rgb = vec3(1.0, 0.35 + pulse * 0.22, 0.12);
            }
        }
        if (hull < 20.0) {
            vec2 d2 = (local - vec2(-0.57, -0.24)) / vec2(0.18, 0.08);
            float r2 = dot(d2, d2);
            if (r2 < 1.0) {
                rgb *= (0.18 + r2 * 0.38);
                if (r2 < 0.5 && abs(d2.y) < 0.22) rgb = vec3(1.0, 0.35 + pulse * 0.22, 0.12);
            }
        }
    }

    if (grey > 0.5) {
        float lum = dot(rgb, vec3(0.15, 0.30, 0.05));
        rgb = vec3(lum);
    }

    gl_FragColor = vec4(mix(rgb, fogColor, fragFog), colDiffuse.a);
}";
