#include <GLES2/gl2.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include "platform.h"

static bool gpu_open;
static GLuint fbo, color_texture, depth_rb, screen_fbo, screen_texture, present_program;
static unsigned screen_width, screen_height;
static void die(const char *text) { fprintf(stderr, "headless: %s\n", text); exit(1); }
static uintptr_t current_framebuffer(void) { return fbo; }

bool platform_hw_context(struct retro_hw_render_callback *request) {
  if (request->context_type != RETRO_HW_CONTEXT_OPENGLES2) return false;
  request->get_current_framebuffer = current_framebuffer;
  request->get_proc_address = platform_proc_address;
  return true;
}
bool platform_environment(unsigned cmd, void *data) { (void)cmd; (void)data; return false; }

static void create_framebuffer(unsigned width, unsigned height, bool depth) {
  glGenFramebuffers(1, &fbo);
  glBindFramebuffer(GL_FRAMEBUFFER, fbo);
  glGenTextures(1, &color_texture);
  glBindTexture(GL_TEXTURE_2D, color_texture);
  glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
  glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
  glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, color_texture, 0);
  if (depth) {
    glGenRenderbuffers(1, &depth_rb);
    glBindRenderbuffer(GL_RENDERBUFFER, depth_rb);
    glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT16, width, height);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, depth_rb);
  }
  if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) die("incomplete framebuffer");
}
static void attach_shader(GLenum type, const char *source) {
  GLuint shader = glCreateShader(type);
  glShaderSource(shader, 1, &source, NULL);
  glCompileShader(shader);
  glAttachShader(present_program, shader);
}
static void create_screen(unsigned width, unsigned height) {
  screen_width = width; screen_height = height;
  glGenFramebuffers(1, &screen_fbo);
  glBindFramebuffer(GL_FRAMEBUFFER, screen_fbo);
  glGenTextures(1, &screen_texture);
  glBindTexture(GL_TEXTURE_2D, screen_texture);
  glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, width, height, 0, GL_RGBA, GL_UNSIGNED_BYTE, NULL);
  glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, screen_texture, 0);
  present_program = glCreateProgram();
  attach_shader(GL_VERTEX_SHADER, "attribute vec2 corner; varying vec2 uv; void main() {"
                                  " uv = corner * 0.5 + 0.5; gl_Position = vec4(corner, 0.0, 1.0); }");
  attach_shader(GL_FRAGMENT_SHADER, "precision mediump float; uniform sampler2D picture; varying vec2 uv;"
                                    " void main() { gl_FragColor = texture2D(picture, uv); }");
  glBindAttribLocation(present_program, 0, "corner");
  glLinkProgram(present_program);
  GLint linked = 0;
  glGetProgramiv(present_program, GL_LINK_STATUS, &linked);
  if (!linked) die("cannot build the present program");
}
void platform_graphics_open(const struct retro_hw_render_callback *hw, const struct retro_system_av_info *av) {
  if (!gpu_open) { platform_open_gpu(); gpu_open = true; }
  if (!fbo) {
    unsigned side = 256, largest = av->geometry.max_width > av->geometry.max_height ?
      av->geometry.max_width : av->geometry.max_height;
    while (side < largest) side *= 2;
    create_framebuffer(side, side, hw->depth);
    create_screen(av->geometry.base_width, av->geometry.base_height);
  }
}
void platform_present(bool valid) {
  static const GLfloat corners[] = {-1, -1, 1, -1, -1, 1, 1, 1};
  if (valid) {
    glBindFramebuffer(GL_FRAMEBUFFER, screen_fbo);
    glViewport(0, 0, screen_width, screen_height);
    glUseProgram(present_program);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D, color_texture);
    glBindBuffer(GL_ARRAY_BUFFER, 0);
    glEnableVertexAttribArray(0);
    glVertexAttribPointer(0, 2, GL_FLOAT, GL_FALSE, 0, corners);
    glDrawArrays(GL_TRIANGLE_STRIP, 0, 4);
    glDisableVertexAttribArray(0);
  }
  glFinish();
}
unsigned char *platform_read_frame(unsigned width, unsigned height) {
  size_t count = (size_t)width * height;
  unsigned char *rgb = malloc(count * 3), *rgba = malloc(count * 4);
  glBindFramebuffer(GL_FRAMEBUFFER, fbo);
  glReadPixels(0, 0, width, height, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
  for (size_t i = 0; i < count; i++)
    memcpy(rgb + i * 3, rgba + ((height - 1 - i / width) * width + i % width) * 4, 3);
  free(rgba);
  return rgb;
}
void platform_graphics_close(void) {}
