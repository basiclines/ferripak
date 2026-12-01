//! GLSL ES 1.00 for Snake 3D FX. Colors are in linear light while lighting adds up, and the scene
//! leaves each pixel gamma-encoded, as the screen expects.

use std::ffi::CStr;

/// Lights each pixel. raylib fills `mvp`, `matModel`, `matNormal` and `colDiffuse` (the tint); the
/// game sets the rest. A reflection (`mirror` -1) is lit as the object above the floor it mirrors.
pub const LIT_VERTEX: &CStr = c"
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 eye;
uniform float mirror;
varying vec3 world;
varying vec3 normal;
varying vec3 toEye;
varying float depth;
void main() {
    vec4 drawn = matModel * vec4(vertexPosition, 1.0);
    vec3 n = (matNormal * vec4(vertexNormal, 0.0)).xyz;
    world = vec3(drawn.x, drawn.y * mirror, drawn.z);
    normal = vec3(n.x, n.y * mirror, n.z);
    toEye = eye - world;
    depth = length(drawn.xyz - eye);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

/// snake-ferripak's hemisphere light and sun, plus a sun highlight, light from the pill, neon grid
/// lines on the floor's top and fog into the sky.
pub const LIT_FRAGMENT: &CStr = c"
precision mediump float;
varying vec3 world;
varying vec3 normal;
varying vec3 toEye;
varying float depth;
uniform vec4 colDiffuse;
uniform vec3 emissive;
uniform vec3 pillPosition;
uniform vec3 pillLight;
uniform vec3 sky;
uniform float grid;
const vec3 SUN = vec3(-0.3244, 0.8111, 0.4867);
void main() {
    vec3 n = normalize(normal);
    vec3 albedo = pow(colDiffuse.rgb, vec3(2.2));
    vec3 hemisphere = mix(vec3(0.0546, 0.0892, 0.1332), vec3(1.0), 0.5 * n.y + 0.5) * 1.6;
    float sun = max(dot(n, SUN), 0.0);
    float highlight = pow(max(dot(n, normalize(SUN + normalize(toEye))), 0.0), 40.0) * 0.6;
    vec3 toPill = pillPosition - world;
    float near = dot(toPill, toPill);
    float pill = max(dot(n, toPill), 0.0) * inversesqrt(near + 0.01) * 3.0 / (1.0 + near);
    vec2 edge = abs(fract(world.xz + 0.5) - 0.5);
    float line = grid * step(0.5, n.y) * (1.0 - smoothstep(0.02, 0.06, min(edge.x, edge.y)));
    vec3 light = albedo * ((hemisphere + sun * 2.4) / 3.14159 + pillLight * pill) + highlight + emissive
        + pillLight * line * 0.35;
    light = mix(light, sky, smoothstep(12.0, 26.0, depth));
    gl_FragColor = vec4(pow(light, vec3(1.0 / 2.2)), colDiffuse.a);
}";

/// Keeps the scene's brightest pixels, averaging 4 bilinear taps a texel apart so a quarter-size
/// target still sees every source pixel.
pub const BRIGHT: &CStr = c"
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
vec3 bright(vec2 at) {
    vec3 color = texture2D(texture0, at).rgb;
    return color * smoothstep(0.75, 1.0, dot(color, vec3(0.2126, 0.7152, 0.0722)));
}
void main() {
    vec3 sum = bright(fragTexCoord - texel) + bright(fragTexCoord + texel)
        + bright(fragTexCoord + vec2(texel.x, -texel.y)) + bright(fragTexCoord + vec2(-texel.x, texel.y));
    gl_FragColor = vec4(sum * 0.25, 1.0);
}";

/// One direction of a 9-tap Gaussian blur, in 5 bilinear taps. `direction` is one texel along it.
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

/// A gentle contrast curve and a vignette, as the scene reaches the screen.
pub const GRADE: &CStr = c"
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    color = mix(color, color * color * (3.0 - 2.0 * color), 0.4);
    vec2 centered = fragTexCoord - 0.5;
    gl_FragColor = vec4(color * (1.0 - dot(centered, centered) * 0.9), 1.0);
}";
