pub const VERTEX_GLES2: &str = r#"
#version 100
attribute vec3 vertexPosition;
uniform mat4 mvp;
void main() {
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
"#;

pub const FRAGMENT_GLES2: &str = r#"
#version 100
precision mediump float;
uniform vec4 colDiffuse;
void main() {
    gl_FragColor = colDiffuse;
}
"#;
