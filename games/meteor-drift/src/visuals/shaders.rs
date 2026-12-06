use std::ffi::CStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderProfile {
    Gles2,
    Desktop,
}

pub const PROFILES: [ShaderProfile; 2] = [ShaderProfile::Gles2, ShaderProfile::Desktop];

pub const LIT_VERTEX: &CStr = c"#version 100
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 eyePosition;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec3 viewVector;
varying float viewDepth;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    worldPosition = world.xyz;
    worldNormal = normalize((matNormal * vec4(vertexNormal, 0.0)).xyz);
    viewVector = eyePosition - world.xyz;
    viewDepth = length(viewVector);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const LIT_FRAGMENT: &CStr = c"#version 100
precision mediump float;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec3 viewVector;
varying float viewDepth;
uniform vec4 colDiffuse;
uniform vec3 sunDirection;
uniform vec3 pointPosition0;
uniform vec3 pointPosition1;
uniform vec3 pointPosition2;
uniform vec3 pointPosition3;
uniform vec3 pointColor0;
uniform vec3 pointColor1;
uniform vec3 pointColor2;
uniform vec3 pointColor3;
uniform vec3 fogColor;
uniform vec3 emission;
uniform float metallic;
uniform float fogDensity;
uniform sampler2D texture1;
uniform float shadowStrength;
void main() {
    vec3 n = normalize(worldNormal);
    vec3 v = normalize(viewVector);
    vec3 l = normalize(sunDirection);
    vec3 base = pow(colDiffuse.rgb, vec3(2.2));
    float diffuse = max(dot(n, l), 0.0);
    vec3 to0 = pointPosition0 - worldPosition;
    vec3 to1 = pointPosition1 - worldPosition;
    vec3 to2 = pointPosition2 - worldPosition;
    vec3 to3 = pointPosition3 - worldPosition;
    float d0 = dot(to0, to0);
    float d1 = dot(to1, to1);
    float d2 = dot(to2, to2);
    float d3 = dot(to3, to3);
    vec3 points = pointColor0 * max(dot(n, normalize(to0)), 0.0) / (1.0 + d0 * 0.08)
        + pointColor1 * max(dot(n, normalize(to1)), 0.0) / (1.0 + d1 * 0.08)
        + pointColor2 * max(dot(n, normalize(to2)), 0.0) / (1.0 + d2 * 0.08)
        + pointColor3 * max(dot(n, normalize(to3)), 0.0) / (1.0 + d3 * 0.08);
    float fresnel = pow(1.0 - max(dot(n, v), 0.0), 3.0);
    vec3 halfVector = normalize(l + v);
    float specular = pow(max(dot(n, halfVector), 0.0), mix(18.0, 72.0, metallic));
    vec3 light = base * (0.23 + diffuse * 0.92) + base * points
        + vec3(specular * mix(0.12, 0.8, metallic) + fresnel * metallic * 0.42)
        + emission;
    if (shadowStrength > 0.0) {
        vec2 shadowUv = (worldPosition.xz + vec2(28.0)) / 56.0;
        float shadow = texture2D(texture1, shadowUv).r;
        light *= mix(1.0, mix(0.42, 1.0, shadow), shadowStrength);
    }
    float fog = 1.0 - exp(-viewDepth * fogDensity);
    light = mix(light, fogColor, clamp(fog, 0.0, 0.88));
    gl_FragColor = vec4(pow(max(light, 0.0), vec3(1.0 / 2.2)), colDiffuse.a);
}";

pub const BRIGHT: &CStr = c"#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
void main() {
    vec3 a = texture2D(texture0, fragTexCoord + texel * vec2(1.0, 1.0)).rgb;
    vec3 b = texture2D(texture0, fragTexCoord + texel * vec2(-1.0, 1.0)).rgb;
    vec3 c = texture2D(texture0, fragTexCoord + texel * vec2(1.0, -1.0)).rgb;
    vec3 d = texture2D(texture0, fragTexCoord + texel * vec2(-1.0, -1.0)).rgb;
    vec3 color = (a + b + c + d) * 0.25;
    float luma = dot(color, vec3(0.2126, 0.7152, 0.0722));
    gl_FragColor = vec4(color * smoothstep(0.7, 1.0, luma), 1.0);
}";

pub const BLUR: &CStr = c"#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 direction;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb * 0.227;
    color += (texture2D(texture0, fragTexCoord + direction * 1.385).rgb
        + texture2D(texture0, fragTexCoord - direction * 1.385).rgb) * 0.316;
    color += (texture2D(texture0, fragTexCoord + direction * 3.231).rgb
        + texture2D(texture0, fragTexCoord - direction * 3.231).rgb) * 0.070;
    gl_FragColor = vec4(color, 1.0);
}";

pub const GRADE: &CStr = c"#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    color = mix(color, color * color * (3.0 - 2.0 * color), 0.38);
    vec2 centered = fragTexCoord - 0.5;
    float vignette = 1.0 - smoothstep(0.18, 0.72, dot(centered, centered));
    gl_FragColor = vec4(color * mix(0.74, 1.0, vignette), 1.0);
}";
