use std::ffi::CStr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShaderVariant {
    Gles2,
    Gl33,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShaderSources<'a> {
    pub vertex: &'a CStr,
    pub fragment: &'a CStr,
}

pub const LIT_VERTEX_GLES2: &CStr = c"#version 100\nattribute vec3 vertexPosition;\nattribute vec2 vertexTexCoord;\nattribute vec3 vertexNormal;\nuniform mat4 mvp;\nuniform mat4 matModel;\nvarying vec3 worldPosition;\nvarying vec3 worldNormal;\nvarying vec2 uv;\nvoid main() {\n    vec4 world = matModel * vec4(vertexPosition, 1.0);\n    worldPosition = world.xyz;\n    worldNormal = normalize(mat3(matModel) * vertexNormal);\n    uv = vertexTexCoord;\n    gl_Position = mvp * vec4(vertexPosition, 1.0);\n}";

pub const LIT_FRAGMENT_GLES2: &CStr = c"#version 100\nprecision mediump float;\nvarying vec3 worldPosition;\nvarying vec3 worldNormal;\nvarying vec2 uv;\nuniform vec4 colDiffuse;\nuniform vec3 eye;\nuniform vec3 skyColor;\nuniform vec3 emission;\nuniform vec3 pointPosition0;\nuniform vec3 pointPosition1;\nuniform vec3 pointPosition2;\nuniform vec3 pointPosition3;\nuniform vec3 pointColor0;\nuniform vec3 pointColor1;\nuniform vec3 pointColor2;\nuniform vec3 pointColor3;\nuniform float pointCount;\nuniform float metallic;\nuniform float fresnel;\nuniform float mirror;\nuniform float fogStart;\nuniform float fogEnd;\nvoid main() {\n    vec3 n = normalize(worldNormal * mirror);\n    vec3 l = normalize(vec3(-0.42, 0.82, 0.38));\n    vec3 v = normalize(eye - worldPosition);\n    float diffuse = max(dot(n, l), 0.0);\n    float specular = pow(max(dot(reflect(-l, n), v), 0.0), mix(10.0, 34.0, metallic));\n    float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * fresnel;\n    vec3 base = colDiffuse.rgb * (0.48 + 0.82 * diffuse);\n    vec3 color = base + vec3(specular * (0.12 + metallic * 0.42)) + vec3(rim) + emission;\n    vec3 delta0 = pointPosition0 - worldPosition;\n    vec3 delta1 = pointPosition1 - worldPosition;\n    vec3 delta2 = pointPosition2 - worldPosition;\n    vec3 delta3 = pointPosition3 - worldPosition;\n    if (pointCount > 0.5) color += pointColor0 * max(dot(n, normalize(delta0)), 0.18) / (1.0 + dot(delta0, delta0) * 0.16);\n    if (pointCount > 1.5) color += pointColor1 * max(dot(n, normalize(delta1)), 0.18) / (1.0 + dot(delta1, delta1) * 0.16);\n    if (pointCount > 2.5) color += pointColor2 * max(dot(n, normalize(delta2)), 0.18) / (1.0 + dot(delta2, delta2) * 0.16);\n    if (pointCount > 3.5) color += pointColor3 * max(dot(n, normalize(delta3)), 0.18) / (1.0 + dot(delta3, delta3) * 0.16);\n    float fog = smoothstep(fogStart, fogEnd, distance(eye, worldPosition));\n    gl_FragColor = vec4(mix(color, skyColor, fog), colDiffuse.a);\n}";

pub const LIT_VERTEX_GL33: &CStr = c"#version 330 core\nin vec3 vertexPosition;\nin vec2 vertexTexCoord;\nin vec3 vertexNormal;\nuniform mat4 mvp;\nuniform mat4 matModel;\nout vec3 worldPosition;\nout vec3 worldNormal;\nout vec2 uv;\nvoid main() {\n    vec4 world = matModel * vec4(vertexPosition, 1.0);\n    worldPosition = world.xyz;\n    worldNormal = normalize(mat3(matModel) * vertexNormal);\n    uv = vertexTexCoord;\n    gl_Position = mvp * vec4(vertexPosition, 1.0);\n}";

pub const LIT_FRAGMENT_GL33: &CStr = c"#version 330 core\nin vec3 worldPosition;\nin vec3 worldNormal;\nin vec2 uv;\nuniform vec4 colDiffuse;\nuniform vec3 eye;\nuniform vec3 skyColor;\nuniform vec3 emission;\nuniform vec3 pointPosition0;\nuniform vec3 pointPosition1;\nuniform vec3 pointPosition2;\nuniform vec3 pointPosition3;\nuniform vec3 pointColor0;\nuniform vec3 pointColor1;\nuniform vec3 pointColor2;\nuniform vec3 pointColor3;\nuniform float pointCount;\nuniform float metallic;\nuniform float fresnel;\nuniform float mirror;\nuniform float fogStart;\nuniform float fogEnd;\nout vec4 finalColor;\nvoid main() {\n    vec3 n = normalize(worldNormal * mirror);\n    vec3 l = normalize(vec3(-0.42, 0.82, 0.38));\n    vec3 v = normalize(eye - worldPosition);\n    float diffuse = max(dot(n, l), 0.0);\n    float specular = pow(max(dot(reflect(-l, n), v), 0.0), mix(10.0, 34.0, metallic));\n    float rim = pow(1.0 - max(dot(n, v), 0.0), 3.0) * fresnel;\n    vec3 base = colDiffuse.rgb * (0.48 + 0.82 * diffuse);\n    vec3 color = base + vec3(specular * (0.12 + metallic * 0.42)) + vec3(rim) + emission;\n    vec3 delta0 = pointPosition0 - worldPosition;\n    vec3 delta1 = pointPosition1 - worldPosition;\n    vec3 delta2 = pointPosition2 - worldPosition;\n    vec3 delta3 = pointPosition3 - worldPosition;\n    if (pointCount > 0.5) color += pointColor0 * max(dot(n, normalize(delta0)), 0.18) / (1.0 + dot(delta0, delta0) * 0.16);\n    if (pointCount > 1.5) color += pointColor1 * max(dot(n, normalize(delta1)), 0.18) / (1.0 + dot(delta1, delta1) * 0.16);\n    if (pointCount > 2.5) color += pointColor2 * max(dot(n, normalize(delta2)), 0.18) / (1.0 + dot(delta2, delta2) * 0.16);\n    if (pointCount > 3.5) color += pointColor3 * max(dot(n, normalize(delta3)), 0.18) / (1.0 + dot(delta3, delta3) * 0.16);\n    float fog = smoothstep(fogStart, fogEnd, distance(eye, worldPosition));\n    finalColor = vec4(mix(color, skyColor, fog), colDiffuse.a);\n}";

pub const POST_VERTEX_GLES2: &CStr = c"#version 100\nattribute vec3 vertexPosition;\nattribute vec2 vertexTexCoord;\nuniform mat4 mvp;\nvarying vec2 fragTexCoord;\nvoid main() { fragTexCoord = vertexTexCoord; gl_Position = mvp * vec4(vertexPosition, 1.0); }";

pub const POST_FRAGMENT_GLES2: &CStr = c"#version 100\nprecision mediump float;\nvarying vec2 fragTexCoord;\nuniform sampler2D texture0;\nuniform vec2 texel;\nuniform vec2 direction;\nvoid main() { vec4 c = texture2D(texture0, fragTexCoord); vec3 b = max(c.rgb - vec3(0.48), vec3(0.0)); vec3 sum = b * 0.40; sum += max(texture2D(texture0, fragTexCoord + texel * vec2(1.5, 0.0)).rgb - vec3(0.48), vec3(0.0)) * 0.15; sum += max(texture2D(texture0, fragTexCoord - texel * vec2(1.5, 0.0)).rgb - vec3(0.48), vec3(0.0)) * 0.15; sum += max(texture2D(texture0, fragTexCoord + texel * vec2(0.0, 1.5)).rgb - vec3(0.48), vec3(0.0)) * 0.15; sum += max(texture2D(texture0, fragTexCoord - texel * vec2(0.0, 1.5)).rgb - vec3(0.48), vec3(0.0)) * 0.15; gl_FragColor = vec4(sum, 1.0); }";

pub const BLUR_FRAGMENT_GLES2: &CStr = c"#version 100\nprecision mediump float;\nvarying vec2 fragTexCoord;\nuniform sampler2D texture0;\nuniform vec2 direction;\nvoid main() { vec4 c = texture2D(texture0, fragTexCoord) * 0.34; c += texture2D(texture0, fragTexCoord + direction * 1.5) * 0.24; c += texture2D(texture0, fragTexCoord - direction * 1.5) * 0.24; c += texture2D(texture0, fragTexCoord + direction * 3.5) * 0.09; c += texture2D(texture0, fragTexCoord - direction * 3.5) * 0.09; gl_FragColor = c; }";

pub const GRADE_FRAGMENT_GLES2: &CStr = c"#version 100\nprecision mediump float;\nvarying vec2 fragTexCoord;\nuniform sampler2D texture0;\nvoid main() { vec2 p = fragTexCoord - vec2(0.5); float vignette = 1.0 - smoothstep(0.22, 0.72, dot(p, p)); vec3 c = texture2D(texture0, fragTexCoord).rgb; c = (c - 0.5) * 1.12 + 0.5; c *= mix(0.78, 1.0, vignette); gl_FragColor = vec4(c, 1.0); }";

pub const POST_VERTEX_GL33: &CStr = c"#version 330 core\nin vec3 vertexPosition;\nin vec2 vertexTexCoord;\nuniform mat4 mvp;\nout vec2 fragTexCoord;\nvoid main() { fragTexCoord = vertexTexCoord; gl_Position = mvp * vec4(vertexPosition, 1.0); }";

pub const POST_FRAGMENT_GL33: &CStr = c"#version 330 core\nin vec2 fragTexCoord;\nuniform sampler2D texture0;\nuniform vec2 texel;\nout vec4 finalColor;\nvoid main() { vec4 c = texture(texture0, fragTexCoord); vec3 b = max(c.rgb - vec3(0.48), vec3(0.0)); vec3 sum = b * 0.40; sum += max(texture(texture0, fragTexCoord + texel * vec2(1.5, 0.0)).rgb - vec3(0.48), vec3(0.0)) * 0.15; sum += max(texture(texture0, fragTexCoord - texel * vec2(1.5, 0.0)).rgb - vec3(0.48), vec3(0.0)) * 0.15; sum += max(texture(texture0, fragTexCoord + texel * vec2(0.0, 1.5)).rgb - vec3(0.48), vec3(0.0)) * 0.15; sum += max(texture(texture0, fragTexCoord - texel * vec2(0.0, 1.5)).rgb - vec3(0.48), vec3(0.0)) * 0.15; finalColor = vec4(sum, 1.0); }";

pub const BLUR_FRAGMENT_GL33: &CStr = c"#version 330 core\nin vec2 fragTexCoord;\nuniform sampler2D texture0;\nuniform vec2 direction;\nout vec4 finalColor;\nvoid main() { vec4 c = texture(texture0, fragTexCoord) * 0.34; c += texture(texture0, fragTexCoord + direction * 1.5) * 0.24; c += texture(texture0, fragTexCoord - direction * 1.5) * 0.24; c += texture(texture0, fragTexCoord + direction * 3.5) * 0.09; c += texture(texture0, fragTexCoord - direction * 3.5) * 0.09; finalColor = c; }";

pub const GRADE_FRAGMENT_GL33: &CStr = c"#version 330 core\nin vec2 fragTexCoord;\nuniform sampler2D texture0;\nout vec4 finalColor;\nvoid main() { vec2 p = fragTexCoord - vec2(0.5); float vignette = 1.0 - smoothstep(0.22, 0.72, dot(p, p)); vec3 c = texture(texture0, fragTexCoord).rgb; c = (c - 0.5) * 1.12 + 0.5; c *= mix(0.78, 1.0, vignette); finalColor = vec4(c, 1.0); }";

pub const SHADOW_VERTEX_GLES2: &CStr = c"#version 100\nattribute vec3 vertexPosition;\nattribute vec2 vertexTexCoord;\nuniform mat4 mvp;\nvarying vec2 uv;\nvoid main() { uv = vertexTexCoord; gl_Position = mvp * vec4(vertexPosition, 1.0); }";

pub const SHADOW_FRAGMENT_GLES2: &CStr = c"#version 100\nprecision mediump float;\nvarying vec2 uv;\nuniform vec4 colDiffuse;\nvoid main() { float d = length((uv - vec2(0.5)) * vec2(2.0, 1.35)); float a = (1.0 - smoothstep(0.15, 1.0, d)) * colDiffuse.a; gl_FragColor = vec4(vec3(0.015), a); }";

pub const SHADOW_VERTEX_GL33: &CStr = c"#version 330 core\nin vec3 vertexPosition;\nin vec2 vertexTexCoord;\nuniform mat4 mvp;\nout vec2 uv;\nvoid main() { uv = vertexTexCoord; gl_Position = mvp * vec4(vertexPosition, 1.0); }";

pub const SHADOW_FRAGMENT_GL33: &CStr = c"#version 330 core\nin vec2 uv;\nuniform vec4 colDiffuse;\nout vec4 finalColor;\nvoid main() { float d = length((uv - vec2(0.5)) * vec2(2.0, 1.35)); float a = (1.0 - smoothstep(0.15, 1.0, d)) * colDiffuse.a; finalColor = vec4(vec3(0.015), a); }";

pub const fn lit_sources(variant: ShaderVariant) -> ShaderSources<'static> {
    match variant {
        ShaderVariant::Gles2 => ShaderSources {
            vertex: LIT_VERTEX_GLES2,
            fragment: LIT_FRAGMENT_GLES2,
        },
        ShaderVariant::Gl33 => ShaderSources {
            vertex: LIT_VERTEX_GL33,
            fragment: LIT_FRAGMENT_GL33,
        },
    }
}
