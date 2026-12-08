#[cfg(target_arch = "wasm32")]
mod platform {
    use raylib::*;

    use super::super::{FxQuality, shaders};

    unsafe extern "C" {
        #[link_name = "UnloadShader"]
        fn raylib_unload_shader(shader: Shader);
    }

    pub struct PostFx {
        picture: RenderTexture,
        quarter: Bloom,
        half: Bloom,
        reflection: RenderTexture,
        bright: Shader,
        bright_texel: i32,
        bright_threshold: i32,
        blur: Shader,
        blur_direction: i32,
        grade: Shader,
        grade_texture: i32,
        targets_size: (i32, i32),
    }

    struct Bloom {
        a: RenderTexture,
        b: RenderTexture,
    }

    impl Bloom {
        fn new(width: i32, height: i32) -> Self {
            Self {
                a: target(width, height),
                b: target(width, height),
            }
        }

        fn available(&self) -> bool {
            self.a.id != 0 && self.a.texture.id != 0 && self.b.id != 0 && self.b.texture.id != 0
        }
    }

    impl Drop for Bloom {
        fn drop(&mut self) {
            UnloadRenderTexture(self.a);
            UnloadRenderTexture(self.b);
        }
    }

    impl PostFx {
        pub fn new() -> Self {
            let size = screen_size();
            let bright = LoadShaderFromMemory(None, shaders::BRIGHT);
            let blur = LoadShaderFromMemory(None, shaders::BLUR);
            let grade = LoadShaderFromMemory(None, shaders::GRADE);
            Self {
                picture: target(size.0, size.1),
                quarter: Bloom::new(size.0 / 4, size.1 / 4),
                half: Bloom::new(size.0 / 2, size.1 / 2),
                reflection: target(size.0 / 2, size.1 / 2),
                bright_texel: GetShaderLocation(bright, c"texel"),
                bright_threshold: GetShaderLocation(bright, c"threshold"),
                bright,
                blur_direction: GetShaderLocation(blur, c"direction"),
                blur,
                grade_texture: GetShaderLocation(grade, c"texture0"),
                grade,
                targets_size: size,
            }
        }

        pub fn resize(&mut self) {
            let size = screen_size();
            if size == self.targets_size {
                return;
            }
            UnloadRenderTexture(self.picture);
            UnloadRenderTexture(self.reflection);
            self.quarter = Bloom::new(size.0 / 4, size.1 / 4);
            self.half = Bloom::new(size.0 / 2, size.1 / 2);
            self.picture = target(size.0, size.1);
            self.reflection = target(size.0 / 2, size.1 / 2);
            self.targets_size = size;
        }

        pub fn active_quality(&self, requested: FxQuality, lit_ready: bool) -> FxQuality {
            let scene_ready = self.picture.id != 0 && self.picture.texture.id != 0;
            let shader_ready = self.bright_texel >= 0
                && self.bright_threshold >= 0
                && self.blur_direction >= 0
                && self.grade_texture >= 0;
            let medium_ready = scene_ready && shader_ready && self.quarter.available() && lit_ready;
            let high_ready = medium_ready
                && self.half.available()
                && self.reflection.id != 0
                && self.reflection.texture.id != 0;
            match requested {
                FxQuality::Ultra if high_ready => FxQuality::Ultra,
                FxQuality::High | FxQuality::Ultra if high_ready => FxQuality::High,
                FxQuality::Medium | FxQuality::High | FxQuality::Ultra if medium_ready => {
                    FxQuality::Medium
                }
                _ => FxQuality::Low,
            }
        }

        pub fn picture(&self) -> RenderTexture {
            self.picture
        }

        pub fn picture_available(&self) -> bool {
            self.picture.id != 0 && self.picture.texture.id != 0
        }

        pub fn reflection(&self) -> RenderTexture {
            self.reflection
        }

        pub fn record_reflection(&self) -> bool {
            self.reflection.id != 0 && self.reflection.texture.id != 0
        }

        pub fn finish(&self, quality: FxQuality) {
            let bloom = if quality.profile().bloom_divisor == Some(4) {
                &self.quarter
            } else {
                &self.half
            };
            self.glow(bloom, quality);
            if self.grade_texture >= 0 {
                BeginShaderMode(self.grade);
            }
            self.present_picture();
            if self.grade_texture >= 0 {
                EndShaderMode();
            }
            BeginBlendMode(BLEND_ADDITIVE);
            blit(
                bloom.a.texture,
                screen_width(),
                screen_height(),
                Color {
                    a: quality.bloom_strength(),
                    ..Color::WHITE
                },
            );
            EndBlendMode();
        }

        pub fn finish_low(&self) {
            self.present_picture();
        }

        fn present_picture(&self) {
            blit(
                self.picture.texture,
                screen_width(),
                screen_height(),
                Color::WHITE,
            );
        }

        fn glow(&self, bloom: &Bloom, quality: FxQuality) {
            let width = bloom.a.texture.width.max(1);
            let height = bloom.a.texture.height.max(1);
            let source = self.picture.texture;
            SetShaderValue(
                self.bright,
                self.bright_texel,
                &[
                    1.0 / source.width.max(1) as f32,
                    1.0 / source.height.max(1) as f32,
                ],
            );
            SetShaderValue(
                self.bright,
                self.bright_threshold,
                &quality.bloom_threshold(),
            );
            pass(bloom.a, self.bright, source);
            SetShaderValue(self.blur, self.blur_direction, &[1.0 / width as f32, 0.0]);
            pass(bloom.b, self.blur, bloom.a.texture);
            SetShaderValue(self.blur, self.blur_direction, &[0.0, 1.0 / height as f32]);
            pass(bloom.a, self.blur, bloom.b.texture);
        }
    }

    impl Drop for PostFx {
        fn drop(&mut self) {
            UnloadRenderTexture(self.picture);
            UnloadRenderTexture(self.reflection);
            unsafe {
                raylib_unload_shader(self.bright);
                raylib_unload_shader(self.blur);
                raylib_unload_shader(self.grade);
            }
        }
    }

    fn target(width: i32, height: i32) -> RenderTexture {
        let target = LoadRenderTexture(width.max(1), height.max(1));
        if target.texture.id != 0 {
            SetTextureFilter(target.texture, TEXTURE_FILTER_BILINEAR);
        }
        target
    }

    fn pass(destination: RenderTexture, shader: Shader, source: Texture) {
        BeginTextureMode(destination);
        BeginShaderMode(shader);
        blit(
            source,
            destination.texture.width,
            destination.texture.height,
            Color::WHITE,
        );
        EndShaderMode();
        EndTextureMode();
    }

    fn blit(source: Texture, width: i32, height: i32, tint: Color) {
        let source_rect = Rectangle {
            x: 0.0,
            y: 0.0,
            width: source.width as f32,
            height: -(source.height as f32),
        };
        let target_rect = Rectangle {
            x: 0.0,
            y: 0.0,
            width: width as f32,
            height: height as f32,
        };
        DrawTexturePro(
            source,
            source_rect,
            target_rect,
            Vector2::default(),
            0.0,
            tint,
        );
    }

    fn screen_size() -> (i32, i32) {
        (screen_width().max(1), screen_height().max(1))
    }

    pub use PostFx as Renderer;
}

#[cfg(target_arch = "wasm32")]
pub use platform::Renderer as PostFx;

#[cfg(not(target_arch = "wasm32"))]
pub struct PostFx;
