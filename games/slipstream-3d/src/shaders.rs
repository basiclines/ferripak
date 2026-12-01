//! GLSL ES 1.00 shaders for Slipstream 3D (VideoCore IV / Pi 3 safe):
//! - Per-pixel textured aerospace clear-coat + procedural horizon reflection shader for ships & props.
//! - Textured specular highway & animated ocean wave world shader.
//! - Bright-pass, separable Gaussian blur and filmic grade with speed vignette for bloom FX.

use std::ffi::CStr;

/// VC4-optimized aerospace PBR-lite vertex shader: evaluates hemisphere, sun, clear-coat specular,
/// procedural sky/horizon environment reflection, and Fresnel per vertex (0 fragment SFU stalls!)
/// while MODEL_FRAGMENT modulates every term by the 512x512 livery texture & per-pixel gloss/emit!
pub const MODEL_VERTEX: &CStr = c"
precision mediump float;
attribute vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
uniform mat4 mvp;
uniform mat4 matModel;
uniform vec3 eyePos;
uniform vec3 sunDir;
uniform vec3 skyTop;
uniform vec3 skyBot;
uniform vec3 rimColor;
uniform vec2 fogRange;
varying vec2 vUv;
varying vec4 vColor;
varying vec3 vDiff;
varying vec3 vEnv;
varying vec3 vSpecRim;
varying float vFog;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    vec3 n = normalize((matModel * vec4(vertexNormal, 0.0)).xyz);
    vec3 toEye = eyePos - world.xyz;
    float d = length(toEye);
    vec3 v = toEye / max(d, 0.001);

    vec3 hemi = mix(skyBot, skyTop, 0.5 * n.y + 0.5) * 0.72;
    float sun = max(dot(n, sunDir), 0.0);
    float fill = max(dot(n, vec3(-sunDir.x, 0.35, -sunDir.z)), 0.0) * 0.26;
    vDiff = hemi + sun * 0.80 + fill;

    vec3 h = normalize(sunDir + v);
    float sp = max(dot(n, h), 0.0);
    sp *= sp; sp *= sp; sp *= sp; sp *= sp;

    vec3 r = reflect(-v, n);
    float horiz = 1.0 - min(abs(r.y - 0.05) * 4.5, 1.0);
    horiz *= horiz;
    vec3 env = mix(skyBot * 0.52, skyTop * 1.05, clamp(r.y * 1.45 + 0.35, 0.0, 1.0))
        + vec3(0.95, 0.98, 1.0) * (horiz * 0.42);

    float fr = 1.0 - max(dot(n, v), 0.0);
    fr = fr * fr * fr;
    vEnv = env * (0.08 + fr * 0.46);
    vSpecRim = vec3(1.0, 0.98, 0.94) * min(sp * 0.65, 0.65) + rimColor * (fr * 0.16);

    vUv = vertexTexCoord;
    vColor = vertexColor;
    vFog = clamp((d - fogRange.x) / max(fogRange.y - fogRange.x, 1.0), 0.0, 0.88);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

/// Ultra-fast VideoCore IV fragment shader: 1 mipmapped texture sample, 0 normalize/reflect/pow,
/// energy-conserving per-pixel clear-coat/reflection modulation, and per-pixel emissive glow!
pub const MODEL_FRAGMENT: &CStr = c"
precision mediump float;
varying vec2 vUv;
varying vec4 vColor;
varying vec3 vDiff;
varying vec3 vEnv;
varying vec3 vSpecRim;
varying float vFog;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
uniform vec3 fogColor;
uniform float texMix;
uniform float damage;
uniform float grey;
void main() {
    vec4 tex = texture2D(texture0, vUv);
    vec3 base = mix(vColor.rgb, tex.rgb * vColor.rgb, texMix);
    float matCode = mix(vColor.a, tex.a, step(0.5, texMix));

    float emit = smoothstep(0.90, 0.96, matCode);
    float gloss = min(matCode * 1.19, 1.0);

    vec3 lit = base * (1.0 - gloss * 0.28) * vDiff
        + vEnv * gloss
        + vSpecRim * (0.12 + gloss * 0.88);
    lit = mix(lit, base * 1.48, emit);
    lit = mix(lit, lit * 0.55 + vec3(0.45, 0.14, 0.04), damage * 0.55);
    lit = mix(lit, vec3(dot(lit, vec3(0.22, 0.52, 0.12))), grey);

    lit *= colDiffuse.rgb;
    gl_FragColor = vec4(mix(lit, fogColor, vFog), colDiffuse.a);
}";

/// Textured world shader tuned for VC4: vertex-lit with highway specular sheen + animated water UV
/// scroll so the fragment shader does ZERO normalize/sin/cos/pow per pixel!
pub const WORLD_VERTEX: &CStr = c"
precision mediump float;
attribute vec3 vertexPosition;
attribute vec2 vertexTexCoord;
attribute vec3 vertexNormal;
attribute vec4 vertexColor;
uniform mat4 mvp;
uniform mat4 matModel;
uniform vec3 eyePos;
uniform vec3 sunDir;
uniform vec2 fogRange;
uniform float specStrength;
uniform float unlit;
uniform float waterAnim;
varying vec2 vUv;
varying vec3 vLight;
varying vec3 vSpec;
varying float vAlpha;
varying float vFog;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    vec3 n = normalize((matModel * vec4(vertexNormal, 0.0)).xyz);
    vec3 toEye = eyePos - world.xyz;
    float d = length(toEye);

    vUv = vertexTexCoord;
    if (waterAnim > 0.5) {
        float w1 = sin(world.x * 0.18 + waterAnim * 1.4) * 0.06;
        float w2 = cos(world.z * 0.22 - waterAnim * 1.1) * 0.05;
        n = normalize(vec3(w1, 1.0, w2));
        vUv = vertexTexCoord + vec2(waterAnim * 0.014, -waterAnim * 0.009);
    }

    float diff = max(dot(n, sunDir), 0.0);
    float hemi = 0.50 + 0.36 * (0.5 * n.y + 0.5);
    float spec = 0.0;
    if (specStrength > 0.02) {
        vec3 v = toEye / max(d, 0.001);
        vec3 h = normalize(sunDir + v);
        float sp = max(dot(n, h), 0.0);
        sp *= sp; sp *= sp; sp *= sp;
        spec = sp * sp * specStrength;
    }

    vLight = mix(vertexColor.rgb * (hemi + diff * 0.52), vertexColor.rgb * 1.25, unlit);
    vSpec = vec3(0.95, 0.98, 1.0) * (spec * (1.0 - unlit));
    vAlpha = vertexColor.a;
    vFog = clamp((d - fogRange.x) / max(fogRange.y - fogRange.x, 1.0), 0.0, 0.90);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const WORLD_FRAGMENT: &CStr = c"
precision mediump float;
varying vec2 vUv;
varying vec3 vLight;
varying vec3 vSpec;
varying float vAlpha;
varying float vFog;
uniform sampler2D texture0;
uniform vec4 colDiffuse;
uniform vec3 fogColor;
uniform float texMix;
void main() {
    vec3 tex = texture2D(texture0, vUv).rgb;
    vec3 lit = mix(vec3(1.0), tex, texMix) * vLight * colDiffuse.rgb + vSpec;
    gl_FragColor = vec4(mix(lit, fogColor, vFog), vAlpha * colDiffuse.a);
}";

/// Bright pass for bloom: keeps glowing engines, neon barrier strips, gantry lights and specular glints.
pub const BRIGHT: &CStr = c"
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
vec3 bright(vec2 at) {
    vec3 color = texture2D(texture0, at).rgb;
    float lum = dot(color, vec3(0.2126, 0.7152, 0.0722));
    return color * smoothstep(0.76, 1.02, lum);
}
void main() {
    vec3 sum = bright(fragTexCoord - texel) + bright(fragTexCoord + texel)
        + bright(fragTexCoord + vec2(texel.x, -texel.y)) + bright(fragTexCoord + vec2(-texel.x, texel.y));
    gl_FragColor = vec4(sum * 0.25, 1.0);
}";

/// Separable 9-tap Gaussian blur in 5 bilinear taps.
pub const BLUR: &CStr = c"
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 direction;
void main() {
    vec3 sum = texture2D(texture0, fragTexCoord).rgb * 0.2270;
    sum += (texture2D(texture0, fragTexCoord + direction * 1.3846).rgb
        + texture2D(texture0, fragTexCoord - direction * 1.3846).rgb) * 0.3162;
    sum += (texture2D(texture0, fragTexCoord + direction * 3.2308).rgb
        + texture2D(texture0, fragTexCoord - direction * 3.2308).rgb) * 0.0703;
    gl_FragColor = vec4(sum, 1.0);
}";

/// Filmic S-curve contrast grade + subtle speed-reactive edge vignette.
pub const GRADE: &CStr = c"
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform float speedVig;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    color = mix(color, color * color * (3.0 - 2.0 * color), 0.36);
    vec2 c = fragTexCoord - 0.5;
    float vig = 1.0 - dot(c, c) * (0.65 + speedVig * 0.55);
    gl_FragColor = vec4(color * vig, 1.0);
}";
