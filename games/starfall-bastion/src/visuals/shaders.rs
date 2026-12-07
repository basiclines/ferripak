use std::ffi::CStr;

pub const GLSL_VERSION: &str = "#version 100";

pub const BASELINE_VERTEX: &CStr = c"
#version 100
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 eye;
varying vec3 worldNormal;
varying float viewDepth;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    worldNormal = (matNormal * vec4(vertexNormal, 0.0)).xyz;
    viewDepth = length(world.xyz - eye);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const BASELINE_FRAGMENT: &CStr = c"
#version 100
precision mediump float;
varying vec3 worldNormal;
varying float viewDepth;
uniform vec4 colDiffuse;
uniform vec3 skyColor;
void main() {
    vec3 n = normalize(worldNormal);
    float diffuse = max(dot(n, normalize(vec3(-0.42, 0.83, 0.36))), 0.0);
    vec3 color = colDiffuse.rgb * (0.24 + diffuse * 0.76);
    color = mix(color, skyColor, smoothstep(21.0, 48.0, viewDepth));
    gl_FragColor = vec4(color, colDiffuse.a);
}";

pub const LIT_VERTEX: &CStr = c"
#version 100
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
attribute vec2 vertexTexCoord;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
uniform vec3 eye;
uniform float mirror;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec3 viewVector;
varying vec2 uv;
varying float viewDepth;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    vec3 n = (matNormal * vec4(vertexNormal, 0.0)).xyz;
    worldPosition = vec3(world.x, world.y * mirror, world.z);
    worldNormal = vec3(n.x, n.y * mirror, n.z);
    viewVector = eye - worldPosition;
    uv = vertexTexCoord;
    viewDepth = length(world.xyz - eye);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const LIT_FRAGMENT: &CStr = c"
#version 100
precision mediump float;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec3 viewVector;
varying vec2 uv;
varying float viewDepth;
uniform vec4 colDiffuse;
uniform vec3 skyColor;
uniform vec3 emissive;
uniform vec3 pointPosition0;
uniform vec3 pointPosition1;
uniform vec3 pointPosition2;
uniform vec3 pointColor0;
uniform vec3 pointColor1;
uniform vec3 pointColor2;
uniform float pointCount;
uniform float metallic;
uniform float gridStrength;
uniform float reflectionEnabled;
uniform sampler2D texture1;
const vec3 SUN = vec3(-0.42, 0.83, 0.36);
void main() {
    vec3 n = normalize(worldNormal);
    vec3 v = normalize(viewVector);
    vec3 albedo = pow(colDiffuse.rgb, vec3(2.2));
    float diffuse = max(dot(n, SUN), 0.0);
    float key = max(dot(n, normalize(vec3(0.6, 0.45, -0.5))), 0.0);
    vec3 halfVector = normalize(SUN + v);
    float specular = pow(max(dot(n, halfVector), 0.0), mix(18.0, 72.0, metallic));
    vec2 gridCell = abs(fract(worldPosition.xz * 0.5) - 0.5);
    float grid = (1.0 - smoothstep(0.46, 0.5, max(gridCell.x, gridCell.y))) * gridStrength;
    vec3 color = albedo * (0.18 + diffuse * 0.85 + key * 0.26);
    color += vec3(specular * (0.16 + metallic * 0.72));
    if (pointCount > 0.5) {
        vec3 delta = pointPosition0 - worldPosition;
        color += pointColor0 * max(dot(n, normalize(delta)), 0.0) / (1.0 + dot(delta, delta) * 0.18) * 0.7;
    }
    if (pointCount > 1.5) {
        vec3 delta = pointPosition1 - worldPosition;
        color += pointColor1 * max(dot(n, normalize(delta)), 0.0) / (1.0 + dot(delta, delta) * 0.18) * 0.7;
    }
    if (pointCount > 2.5) {
        vec3 delta = pointPosition2 - worldPosition;
        color += pointColor2 * max(dot(n, normalize(delta)), 0.0) / (1.0 + dot(delta, delta) * 0.18) * 0.7;
    }
    color += emissive + albedo * grid * 0.13;
    float fresnel = pow(1.0 - max(dot(n, v), 0.0), 4.0);
    color += mix(vec3(0.025, 0.08, 0.13), vec3(0.15, 0.52, 0.82), fresnel) * metallic * 0.65;
    color = mix(color, skyColor, smoothstep(21.0, 48.0, viewDepth));
    if (reflectionEnabled > 0.5 && uv.y < 0.98) {
        vec3 reflection = texture2D(texture1, vec2(uv.x, 1.0 - uv.y)).rgb;
        color = mix(color, reflection, 0.34 + fresnel * 0.2);
    }
    gl_FragColor = vec4(pow(max(color, vec3(0.0)), vec3(1.0 / 2.2)), colDiffuse.a);
}";

pub const SHADOW_VERTEX: &CStr = c"
#version 100
attribute vec3 vertexPosition;
attribute vec2 vertexTexCoord;
uniform mat4 mvp;
varying vec2 uv;
void main() {
    uv = vertexTexCoord;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}";

pub const SHADOW_FRAGMENT: &CStr = c"
#version 100
precision mediump float;
varying vec2 uv;
uniform vec4 colDiffuse;
void main() {
    vec2 p = (uv - 0.5) * 2.0;
    float falloff = exp(-dot(p, p) * 4.2) * (1.0 - smoothstep(0.7, 1.0, max(abs(p.x), abs(p.y))));
    gl_FragColor = vec4(0.008, 0.015, 0.025, falloff * colDiffuse.a);
}";

pub const BRIGHT: &CStr = c"
#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 texel;
void main() {
    vec3 a = texture2D(texture0, fragTexCoord - texel).rgb;
    vec3 b = texture2D(texture0, fragTexCoord + texel).rgb;
    vec3 c = texture2D(texture0, fragTexCoord + vec2(texel.x, -texel.y)).rgb;
    vec3 d = texture2D(texture0, fragTexCoord + vec2(-texel.x, texel.y)).rgb;
    vec3 color = (a + b + c + d) * 0.25;
    float light = dot(color, vec3(0.2126, 0.7152, 0.0722));
    gl_FragColor = vec4(color * smoothstep(0.63, 0.96, light), 1.0);
}";

pub const BLUR: &CStr = c"
#version 100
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

pub const GRADE: &CStr = c"
#version 100
precision mediump float;
varying vec2 fragTexCoord;
uniform sampler2D texture0;
uniform vec2 shockCenter;
uniform float shockRadius;
uniform float shockStrength;
void main() {
    vec2 delta = fragTexCoord - shockCenter;
    float distanceToCenter = length(delta);
    float ring = exp(-pow((distanceToCenter - shockRadius) * 36.0, 2.0));
    vec2 direction = delta / max(distanceToCenter, 0.001);
    vec2 uv = clamp(
        fragTexCoord + direction * ring * shockStrength,
        vec2(0.0),
        vec2(1.0)
    );
    vec3 color = texture2D(texture0, uv).rgb;
    color = mix(color, color * color * (3.0 - 2.0 * color), 0.38);
    vec2 edge = fragTexCoord - 0.5;
    color *= 1.0 - dot(edge, edge) * 0.82;
    gl_FragColor = vec4(color, 1.0);
}";
