use std::ffi::CStr;

pub const LIT_VERTEX: &CStr = c"
#version 100
#ifdef GL_ES
precision highp float;
#endif
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec4 screenPosition;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    worldPosition = world.xyz;
    worldNormal = (matNormal * vec4(vertexNormal, 0.0)).xyz;
    screenPosition = mvp * vec4(vertexPosition, 1.0);
    gl_Position = screenPosition;
}";

pub const LIT_FRAGMENT: &CStr = c"
#version 100
precision mediump float;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec4 screenPosition;
uniform vec4 colDiffuse;
uniform vec3 eye;
uniform vec3 sunDirection;
uniform vec3 skyColor;
uniform vec3 emission;
uniform float metallic;
uniform float fresnelBoost;
uniform float floorSurface;
uniform sampler2D texture1;
void main() {
    vec3 n = normalize(worldNormal);
    vec3 v = normalize(eye - worldPosition);
    vec3 l = normalize(sunDirection);
    vec3 albedo = pow(max(colDiffuse.rgb, vec3(0.0)), vec3(2.2));
    float diffuse = max(dot(n, l), 0.0);
    float fresnel = pow(1.0 - max(dot(n, v), 0.0), 4.0);
    vec3 halfVector = normalize(l + v);
    float specular = pow(max(dot(n, halfVector), 0.0), mix(18.0, 72.0, metallic));
    vec3 color = albedo * (0.18 + diffuse * 1.15);
    color += mix(vec3(0.08), albedo, metallic) * specular * (0.25 + metallic);
    color += vec3(0.25, 0.52, 0.72) * fresnel * fresnelBoost;
    color += emission;
    if (floorSurface > 0.5) {
        vec2 uv = screenPosition.xy / screenPosition.w * 0.5 + 0.5;
        vec3 reflection = texture2D(texture1, vec2(uv.x, 1.0 - uv.y)).rgb;
        color = mix(color, reflection, clamp(0.42 + 0.42 * metallic + 0.14 * fresnel, 0.0, 0.92));
    }
    float distanceToEye = length(eye - worldPosition);
    color = mix(color, skyColor, smoothstep(25.0, 54.0, distanceToEye));
    gl_FragColor = vec4(pow(max(color, vec3(0.0)), vec3(1.0 / 2.2)), colDiffuse.a);
}";

pub const BRIGHT: &CStr = c"
#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
uniform float threshold;
vec3 bright(vec2 at) {
    vec3 color = texture2D(texture0, at).rgb;
    float luminance = dot(color, vec3(0.2126, 0.7152, 0.0722));
    return color * smoothstep(threshold, threshold + 0.30, luminance);
}
void main() {
    vec3 color = bright(fragTexCoord + vec2(texel.x, texel.y))
        + bright(fragTexCoord + vec2(-texel.x, texel.y))
        + bright(fragTexCoord + vec2(texel.x, -texel.y))
        + bright(fragTexCoord - texel);
    gl_FragColor = vec4(color * 0.25, 1.0);
}";

pub const BLUR: &CStr = c"
#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 direction;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb * 0.2270;
    color += (texture2D(texture0, fragTexCoord + direction * 1.3846).rgb
        + texture2D(texture0, fragTexCoord - direction * 1.3846).rgb) * 0.3162;
    color += (texture2D(texture0, fragTexCoord + direction * 3.2308).rgb
        + texture2D(texture0, fragTexCoord - direction * 3.2308).rgb) * 0.0703;
    gl_FragColor = vec4(color, 1.0);
}";

pub const GRADE: &CStr = c"
#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    color = mix(color, color * color * (3.0 - 2.0 * color), 0.38);
    vec2 centered = fragTexCoord - 0.5;
    float vignette = 1.0 - dot(centered, centered) * 0.84;
    gl_FragColor = vec4(color * vignette, 1.0);
}";
