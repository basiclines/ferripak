pub const VERTEX_GLES2: &str = r#"
#version 100
attribute vec3 vertexPosition;
attribute vec3 vertexNormal;
attribute vec2 vertexTexCoord;
uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec2 uv;
void main() {
    vec4 world = matModel * vec4(vertexPosition, 1.0);
    worldPosition = world.xyz;
    worldNormal = normalize((matNormal * vec4(vertexNormal, 0.0)).xyz);
    uv = vertexTexCoord;
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
"#;

pub const FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform vec4 colDiffuse;
uniform vec3 directionalLight;
uniform vec3 keyLight;
uniform float ambient;
uniform vec3 emissive;
uniform vec3 fogColor;
uniform vec2 fogRange;
uniform vec4 pointLight0;
uniform vec4 pointLight1;
uniform vec4 pointLight2;
uniform vec4 pointLight3;
uniform vec3 pointColor0;
uniform vec3 pointColor1;
uniform vec3 pointColor2;
uniform vec3 pointColor3;
varying vec3 worldPosition;
varying vec3 worldNormal;
float pointContribution(vec4 light, vec3 n) {
    vec3 delta = light.xyz - worldPosition;
    float distanceSquared = max(dot(delta, delta), 0.1);
    float diffuse = max(dot(n, normalize(delta)), 0.0);
    return diffuse * light.w / (1.0 + distanceSquared * 0.24);
}
void main() {
    vec3 n = normalize(worldNormal);
    float diffuse = max(dot(n, normalize(directionalLight)), 0.0);
    vec3 lit = colDiffuse.rgb * (ambient + diffuse * keyLight) + emissive;
    lit += colDiffuse.rgb * pointColor0 * pointContribution(pointLight0, n);
    lit += colDiffuse.rgb * pointColor1 * pointContribution(pointLight1, n);
    lit += colDiffuse.rgb * pointColor2 * pointContribution(pointLight2, n);
    lit += colDiffuse.rgb * pointColor3 * pointContribution(pointLight3, n);
    float fog = clamp((length(worldPosition) - fogRange.x) / max(fogRange.y - fogRange.x, 0.001), 0.0, 1.0);
    gl_FragColor = vec4(mix(lit, fogColor, fog), colDiffuse.a);
}
"#;

pub const ULTRA_FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform vec4 colDiffuse;
uniform vec3 eyePosition;
uniform vec3 keyDirection;
uniform vec3 keyColor;
uniform vec3 environmentColor;
uniform float ambient;
uniform float metalness;
uniform float roughness;
uniform vec3 emissive;
varying vec3 worldPosition;
varying vec3 worldNormal;
vec3 fresnel(float cosine, vec3 base) {
    return base + (1.0 - base) * pow(1.0 - cosine, 5.0);
}
void main() {
    vec3 n = normalize(worldNormal);
    vec3 v = normalize(eyePosition - worldPosition);
    vec3 l = normalize(keyDirection);
    vec3 h = normalize(v + l);
    float diffuse = max(dot(n, l), 0.0);
    float specular = pow(max(dot(n, h), 0.0), mix(96.0, 8.0, clamp(roughness, 0.0, 1.0)));
    vec3 base = colDiffuse.rgb;
    vec3 f0 = mix(vec3(0.04), base, clamp(metalness, 0.0, 1.0));
    vec3 f = fresnel(max(dot(h, v), 0.0), f0);
    vec3 direct = base * (ambient + keyColor * diffuse * (1.0 - metalness)) + f * keyColor * specular;
    vec3 rim = environmentColor * fresnel(max(dot(n, v), 0.0), f0);
    gl_FragColor = vec4(direct + rim * (1.0 - roughness * 0.65) + emissive, colDiffuse.a);
}
"#;

pub const WATER_FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform vec4 colDiffuse;
uniform sampler2D reflectionTexture;
uniform vec2 screenSize;
uniform float time;
uniform vec3 eyePosition;
varying vec3 worldPosition;
varying vec3 worldNormal;
varying vec2 uv;
void main() {
    vec2 screenUv = gl_FragCoord.xy / max(screenSize, vec2(1.0));
    float ripple = sin(worldPosition.x * 2.8 + time * 0.04) * 0.004;
    vec3 reflected = texture2D(reflectionTexture, clamp(screenUv + vec2(ripple, 0.0), 0.01, 0.99)).rgb;
    vec3 n = normalize(worldNormal);
    vec3 v = normalize(eyePosition - worldPosition);
    float fresnel = 0.16 + 0.42 * pow(1.0 - max(dot(n, v), 0.0), 3.0);
    vec3 deepWater = colDiffuse.rgb * (0.45 + 0.1 * sin(uv.x * 34.0 + time * 0.025));
    gl_FragColor = vec4(mix(deepWater, reflected, fresnel), colDiffuse.a);
}
"#;

pub const SOFT_SHADOW_FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform vec4 colDiffuse;
varying vec2 fragTexCoord;
void main() {
    float radius = length((fragTexCoord - 0.5) * 2.0);
    float fade = 1.0 - smoothstep(0.18, 1.0, radius);
    gl_FragColor = vec4(colDiffuse.rgb, colDiffuse.a * fade);
}
"#;

pub const GRADE_FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform sampler2D texture0;
uniform vec2 resolution;
uniform vec3 tint;
uniform float contrast;
uniform float vignette;
varying vec2 fragTexCoord;
void main() {
    vec2 centered = fragTexCoord - 0.5;
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    color = (color - 0.5) * contrast + 0.5;
    color *= tint;
    float edge = dot(centered * vec2(resolution.y / max(resolution.x, 1.0), 1.0), centered);
    color *= 1.0 - clamp(edge * vignette, 0.0, 0.32);
    gl_FragColor = vec4(color, 1.0);
}
"#;

pub const BRIGHT_FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform sampler2D texture0;
uniform float threshold;
varying vec2 fragTexCoord;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb;
    float brightness = max(max(color.r, color.g), color.b);
    float contribution = max(brightness - threshold, 0.0) / max(brightness, 0.001);
    gl_FragColor = vec4(color * contribution, 1.0);
}
"#;

pub const BLUR_FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform sampler2D texture0;
uniform vec2 direction;
varying vec2 fragTexCoord;
void main() {
    vec3 color = texture2D(texture0, fragTexCoord).rgb * 0.227027;
    color += texture2D(texture0, fragTexCoord + direction * 1.384615).rgb * 0.316216;
    color += texture2D(texture0, fragTexCoord - direction * 1.384615).rgb * 0.316216;
    color += texture2D(texture0, fragTexCoord + direction * 3.230769).rgb * 0.070270;
    color += texture2D(texture0, fragTexCoord - direction * 3.230769).rgb * 0.070270;
    gl_FragColor = vec4(color, 1.0);
}
"#;
