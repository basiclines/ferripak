use raylib::*;

use super::WORLD_SCALE;

pub(super) fn model(mesh: Mesh, shader: Shader, valid: bool) -> Model {
    let mut model = LoadModelFromMesh(mesh);
    if valid {
        model.set_shader(shader);
    }
    model
}

pub(super) fn target(width: i32, height: i32) -> RenderTexture {
    let target = LoadRenderTexture(width.max(1), height.max(1));
    SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
    target
}

pub(super) fn pass(target: RenderTexture, shader: Shader, source: Texture) {
    BeginTextureMode(target);
    BeginShaderMode(shader);
    blit(
        source,
        (target.texture.width, target.texture.height),
        Color::WHITE,
    );
    EndShaderMode();
    EndTextureMode();
}

pub(super) fn blit(source: Texture, size: (i32, i32), tint: Color) {
    let from = Rectangle {
        x: 0.0,
        y: 0.0,
        width: source.width as f32,
        height: -(source.height as f32),
    };
    let to = Rectangle {
        x: 0.0,
        y: 0.0,
        width: size.0 as f32,
        height: size.1 as f32,
    };
    DrawTexturePro(source, from, to, Vector2::default(), 0.0, tint);
}

pub(super) fn world(value: i32) -> f32 {
    value as f32 * WORLD_SCALE
}

pub(super) fn set_vec3(shader: Shader, location: i32, value: [f32; 3]) {
    if location >= 0 {
        SetShaderValue(shader, location, &value);
    }
}

pub(super) fn set_emission(shader: Shader, location: i32, value: [f32; 3]) {
    set_vec3(shader, location, value);
}

pub(super) fn color_linear(color: u32) -> [f32; 3] {
    [16, 8, 0].map(|shift| (((color >> shift) & 255) as f32 / 255.0).powf(2.2))
}

unsafe extern "C" {
    #[link_name = "UnloadShader"]
    fn raylib_unload_shader(shader: Shader);
}

pub(super) fn unload_shader(shader: Shader) {
    unsafe { raylib_unload_shader(shader) }
}
