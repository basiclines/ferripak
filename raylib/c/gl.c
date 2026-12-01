// OpenGL ES 2.0 for raylib, on Ferripak's host GPU API. rlgl calls GL through glad's function
// pointers, so each pointer is set to a shim here. Most shims pass straight through, because the
// host's buffer, texture, framebuffer and renderbuffer handles work like GL names. Shaders and
// programs are compiled and linked in one host call, so their GL names are slots that collect the
// pieces first. Anything the host can't do stops the game with a message in RetroArch's log.

#include <stdlib.h>
#include <string.h>
#include <GLES2/gl2.h>

#define HOST(name) __attribute__((import_module("rustro"), import_name(#name)))

HOST(trace) void ferripak_trace(const char *text, size_t length);
HOST(clear_color) void host_clear_color(float r, float g, float b, float a);
HOST(clear) void host_clear(unsigned mask);
HOST(create_buffer) unsigned host_create_buffer(void);
HOST(bind_buffer) void host_bind_buffer(unsigned target, unsigned buffer);
HOST(buffer_data) void host_buffer_data(unsigned target, const void *data, size_t length, unsigned usage);
HOST(buffer_sub_data) void host_buffer_sub_data(unsigned target, unsigned offset, const void *data, size_t length);
HOST(create_shader) unsigned host_create_shader(unsigned kind, const char *source, size_t length);
HOST(create_program) unsigned host_create_program(unsigned vertex, unsigned fragment);
HOST(use_program) void host_use_program(unsigned program);
HOST(attrib_location) int host_attrib_location(unsigned program, const char *name, size_t length);
HOST(uniform_location) int host_uniform_location(unsigned program, const char *name, size_t length);
HOST(vertex_attrib_pointer) void host_vertex_attrib_pointer(unsigned index, int size, unsigned kind, unsigned normalized, int stride, unsigned offset);
HOST(disable_vertex_attrib_array) void host_disable_vertex_attrib_array(unsigned index);
HOST(vertex_attrib4f) void host_vertex_attrib4f(unsigned index, float x, float y, float z, float w);
HOST(uniformfv) void host_uniformfv(int location, unsigned components, const float *data, size_t length);
HOST(uniformiv) void host_uniformiv(int location, unsigned components, const int *data, size_t length);
HOST(uniform_matrix4fv) void host_uniform_matrix4fv(int location, const float *data, size_t length);
HOST(enable) void host_enable(unsigned capability);
HOST(disable) void host_disable(unsigned capability);
HOST(draw_arrays) void host_draw_arrays(unsigned mode, int first, int count);
HOST(draw_elements) void host_draw_elements(unsigned mode, int count, unsigned kind, unsigned offset);
HOST(create_texture) unsigned host_create_texture(void);
HOST(active_texture) void host_active_texture(unsigned unit);
HOST(bind_texture) void host_bind_texture(unsigned target, unsigned texture);
HOST(tex_image_2d) void host_tex_image_2d(unsigned target, int level, unsigned format, int width, int height, unsigned kind, const void *data, size_t length);
HOST(tex_parameteri) void host_tex_parameteri(unsigned target, unsigned name, int value);
HOST(create_framebuffer) unsigned host_create_framebuffer(void);
HOST(bind_framebuffer) void host_bind_framebuffer(unsigned target, unsigned framebuffer);
HOST(framebuffer_texture_2d) void host_framebuffer_texture_2d(unsigned target, unsigned attachment, unsigned texture_target, unsigned texture, int level);
HOST(create_renderbuffer) unsigned host_create_renderbuffer(void);
HOST(bind_renderbuffer) void host_bind_renderbuffer(unsigned target, unsigned renderbuffer);
HOST(renderbuffer_storage) void host_renderbuffer_storage(unsigned target, unsigned format, int width, int height);
HOST(framebuffer_renderbuffer) void host_framebuffer_renderbuffer(unsigned target, unsigned attachment, unsigned renderbuffer_target, unsigned renderbuffer);
HOST(check_framebuffer_status) unsigned host_check_framebuffer_status(unsigned target);
HOST(viewport) void host_viewport(int x, int y, int width, int height);
HOST(depth_mask) void host_depth_mask(unsigned on);
HOST(depth_func) void host_depth_func(unsigned function);
HOST(blend_func) void host_blend_func(unsigned source, unsigned destination);
HOST(blend_equation) void host_blend_equation(unsigned mode);

// Stops the game with `call` in RetroArch's log.
static _Noreturn void unsupported(const char *call) {
    static const char prefix[] = "raylib called GL the Ferripak host doesn't support: ";
    char text[160];
    size_t a = sizeof prefix - 1, b = strnlen(call, sizeof text - a);
    memcpy(text, prefix, a);
    memcpy(text + a, call, b);
    ferripak_trace(text, a + b);
    __builtin_trap();
}

// Shaders and programs ---------------------------------------------------------------------------

#define SLOTS 64

static struct { GLenum kind; char *source; size_t length; unsigned handle; } shaders[SLOTS];
static struct { GLuint vertex, fragment; unsigned handle; } programs[SLOTS];
static int shader_count, program_count;

static GLuint s_CreateShader(GLenum kind) {
    if (shader_count == SLOTS) unsupported("more than 64 shaders");
    shaders[shader_count].kind = kind;
    return ++shader_count;
}

static void s_ShaderSource(GLuint shader, GLsizei count, const GLchar *const *strings, const GLint *lengths) {
    size_t total = 0;
    for (int i = 0; i < count; i++) total += lengths && lengths[i] >= 0 ? (size_t)lengths[i] : strlen(strings[i]);
    char *source = malloc(total), *end = source;
    for (int i = 0; i < count; i++) {
        size_t length = lengths && lengths[i] >= 0 ? (size_t)lengths[i] : strlen(strings[i]);
        memcpy(end, strings[i], length);
        end += length;
    }
    free(shaders[shader - 1].source);
    shaders[shader - 1].source = source;
    shaders[shader - 1].length = total;
}

// The host stops the game on a compile error and logs GL's message, so every compile succeeds.
static void s_CompileShader(GLuint shader) {
    shaders[shader - 1].handle = host_create_shader(shaders[shader - 1].kind, shaders[shader - 1].source, shaders[shader - 1].length);
    free(shaders[shader - 1].source);
    shaders[shader - 1].source = NULL;
}

static GLuint s_CreateProgram(void) {
    if (program_count == SLOTS) unsupported("more than 64 programs");
    return ++program_count;
}

static void s_AttachShader(GLuint program, GLuint shader) {
    if (shaders[shader - 1].kind == GL_VERTEX_SHADER) programs[program - 1].vertex = shader;
    else programs[program - 1].fragment = shader;
}

static void s_LinkProgram(GLuint program) {
    unsigned vertex = shaders[programs[program - 1].vertex - 1].handle;
    unsigned fragment = shaders[programs[program - 1].fragment - 1].handle;
    programs[program - 1].handle = host_create_program(vertex, fragment);
}

static unsigned program_handle(GLuint program) { return program ? programs[program - 1].handle : 0; }

static void s_UseProgram(GLuint program) { host_use_program(program_handle(program)); }

static GLint s_GetAttribLocation(GLuint program, const GLchar *name) {
    return host_attrib_location(program_handle(program), name, strlen(name));
}

static GLint s_GetUniformLocation(GLuint program, const GLchar *name) {
    return host_uniform_location(program_handle(program), name, strlen(name));
}

static void s_GetShaderiv(GLuint shader, GLenum name, GLint *value) { *value = name == GL_COMPILE_STATUS; }
static void s_GetProgramiv(GLuint program, GLenum name, GLint *value) { *value = name == GL_LINK_STATUS; }

static void s_GetShaderInfoLog(GLuint shader, GLsizei size, GLsizei *length, GLchar *log) {
    if (length) *length = 0;
    if (size > 0) log[0] = 0;
}

static void s_GetProgramInfoLog(GLuint program, GLsizei size, GLsizei *length, GLchar *log) {
    s_GetShaderInfoLog(program, size, length, log);
}

// rlgl binds attribute locations before linking but always asks for them again after, so the
// host's own choice works.
static void s_BindAttribLocation(GLuint program, GLuint index, const GLchar *name) {}
static void s_DetachShader(GLuint program, GLuint shader) {}
static void s_DeleteShader(GLuint shader) {}
static void s_DeleteProgram(GLuint program) {}

// Buffers, textures, framebuffers and renderbuffers ----------------------------------------------

#define GEN(name, create) \
    static void name(GLsizei count, GLuint *names) { for (int i = 0; i < count; i++) names[i] = create(); }

GEN(s_GenBuffers, host_create_buffer)
GEN(s_GenTextures, host_create_texture)
GEN(s_GenFramebuffers, host_create_framebuffer)
GEN(s_GenRenderbuffers, host_create_renderbuffer)

// The core deletes everything when the game unloads; until then objects stay.
static void s_DeleteBuffers(GLsizei count, const GLuint *names) {}
static void s_DeleteTextures(GLsizei count, const GLuint *names) {}
static void s_DeleteFramebuffers(GLsizei count, const GLuint *names) {}
static void s_DeleteRenderbuffers(GLsizei count, const GLuint *names) {}

static void s_BufferData(GLenum target, GLsizeiptr size, const void *data, GLenum usage) {
    void *zeros = data ? NULL : calloc(1, (size_t)size);
    host_buffer_data(target, data ? data : zeros, (size_t)size, usage);
    free(zeros);
}

static void s_BufferSubData(GLenum target, GLintptr offset, GLsizeiptr size, const void *data) {
    host_buffer_sub_data(target, (unsigned)offset, data, (size_t)size);
}

static size_t pixel_size(GLenum format, GLenum type) {
    if (type != GL_UNSIGNED_BYTE) return 2;
    switch (format) {
    case GL_RGBA: return 4;
    case GL_RGB: return 3;
    case GL_LUMINANCE_ALPHA: return 2;
    default: return 1;
    }
}

static void s_TexImage2D(GLenum target, GLint level, GLint internal, GLsizei width, GLsizei height, GLint border,
                         GLenum format, GLenum type, const void *pixels) {
    if ((GLenum)internal != format || border != 0) unsupported("glTexImage2D with a different internal format");
    size_t length = pixels ? (size_t)width * (size_t)height * pixel_size(format, type) : 0;
    host_tex_image_2d(target, level, format, width, height, type, pixels, length);
}

// Vertex attributes and uniforms -----------------------------------------------------------------

// rlgl sets every location of its default shader, which is -1 for attributes a custom shader
// doesn't have. GL ignores those, but the host would stop the game.
static void s_VertexAttribPointer(GLuint index, GLint size, GLenum type, GLboolean normalized, GLsizei stride,
                                  const void *offset) {
    if ((GLint)index >= 0) host_vertex_attrib_pointer(index, size, type, normalized, stride, (unsigned)(size_t)offset);
}

static void s_DisableVertexAttribArray(GLuint index) {
    if ((GLint)index >= 0) host_disable_vertex_attrib_array(index);
}

// The host turns an attribute on when it gets a pointer.
static void s_EnableVertexAttribArray(GLuint index) {}

static void attrib(GLuint index, const GLfloat *v, int n) {
    float value[4] = {0, 0, 0, 1};
    memcpy(value, v, n * sizeof(float));
    if ((GLint)index >= 0) host_vertex_attrib4f(index, value[0], value[1], value[2], value[3]);
}

static void s_VertexAttrib1fv(GLuint index, const GLfloat *v) { attrib(index, v, 1); }
static void s_VertexAttrib2fv(GLuint index, const GLfloat *v) { attrib(index, v, 2); }
static void s_VertexAttrib3fv(GLuint index, const GLfloat *v) { attrib(index, v, 3); }
static void s_VertexAttrib4fv(GLuint index, const GLfloat *v) { attrib(index, v, 4); }

#define UNIFORM(name, n, type, host) \
    static void name(GLint location, GLsizei count, const type *value) { host(location, n, value, (size_t)count * n * 4); }

UNIFORM(s_Uniform1fv, 1, GLfloat, host_uniformfv)
UNIFORM(s_Uniform2fv, 2, GLfloat, host_uniformfv)
UNIFORM(s_Uniform3fv, 3, GLfloat, host_uniformfv)
UNIFORM(s_Uniform4fv, 4, GLfloat, host_uniformfv)
UNIFORM(s_Uniform1iv, 1, GLint, host_uniformiv)
UNIFORM(s_Uniform2iv, 2, GLint, host_uniformiv)
UNIFORM(s_Uniform3iv, 3, GLint, host_uniformiv)
UNIFORM(s_Uniform4iv, 4, GLint, host_uniformiv)

static void s_Uniform1i(GLint location, GLint value) { host_uniformiv(location, 1, &value, 4); }

static void s_Uniform4f(GLint location, GLfloat x, GLfloat y, GLfloat z, GLfloat w) {
    const float value[4] = {x, y, z, w};
    host_uniformfv(location, 4, value, 16);
}

static void s_UniformMatrix4fv(GLint location, GLsizei count, GLboolean transpose, const GLfloat *value) {
    if (transpose) unsupported("glUniformMatrix4fv with transpose");
    host_uniform_matrix4fv(location, value, (size_t)count * 64);
}

// Queries ----------------------------------------------------------------------------------------

// No extensions: rlgl then skips VAOs, instancing, compressed and float textures.
static const GLubyte *s_GetString(GLenum name) { return (const GLubyte *)""; }

static void s_GetIntegerv(GLenum name, GLint *value) { *value = name == GL_MAX_TEXTURE_SIZE ? 2048 : 0; }
static void s_GetFloatv(GLenum name, GLfloat *value) { *value = name == GL_LINE_WIDTH ? 1 : 0; }

static void s_GetFramebufferAttachmentParameteriv(GLenum target, GLenum attachment, GLenum name, GLint *value) {
    *value = 0;
}

static GLenum s_GetError(void) { return GL_NO_ERROR; }

// State the host keeps at GL's defaults. rlgl sets these once at start-up -------------------------

static void s_CullFace(GLenum mode) { if (mode != GL_BACK) unsupported("glCullFace other than GL_BACK"); }
static void s_FrontFace(GLenum mode) { if (mode != GL_CCW) unsupported("glFrontFace other than GL_CCW"); }
static void s_ClearDepthf(GLfloat depth) { if (depth != 1) unsupported("glClearDepthf other than 1"); }
static void s_LineWidth(GLfloat width) { if (width != 1) unsupported("glLineWidth other than 1"); }
static void s_PixelStorei(GLenum name, GLint value) {}

static void s_ColorMask(GLboolean r, GLboolean g, GLboolean b, GLboolean a) {
    if (!(r && g && b && a)) unsupported("glColorMask with a channel off");
}

// Calls the host doesn't offer --------------------------------------------------------------------

#define TRAP(name, call, ...) static void name(__VA_ARGS__) { unsupported(call); }

TRAP(s_ReadPixels, "glReadPixels", GLint x, GLint y, GLsizei w, GLsizei h, GLenum f, GLenum t, void *p)
TRAP(s_CompressedTexImage2D, "glCompressedTexImage2D", GLenum t, GLint l, GLenum f, GLsizei w, GLsizei h, GLint b,
     GLsizei s, const void *d)
TRAP(s_TexSubImage2D, "glTexSubImage2D", GLenum t, GLint l, GLint x, GLint y, GLsizei w, GLsizei h, GLenum f,
     GLenum k, const void *p)
TRAP(s_GenerateMipmap, "glGenerateMipmap", GLenum t)
TRAP(s_Scissor, "glScissor", GLint x, GLint y, GLsizei w, GLsizei h)
TRAP(s_BlendFuncSeparate, "glBlendFuncSeparate", GLenum a, GLenum b, GLenum c, GLenum d)
TRAP(s_BlendEquationSeparate, "glBlendEquationSeparate", GLenum a, GLenum b)
TRAP(s_TexParameterf, "glTexParameterf", GLenum t, GLenum n, GLfloat v)

// Pass-through wrappers, for host calls whose types differ from GL's ------------------------------

static void s_ClearColor(GLfloat r, GLfloat g, GLfloat b, GLfloat a) { host_clear_color(r, g, b, a); }
static void s_Clear(GLbitfield mask) { host_clear(mask); }
static void s_BindBuffer(GLenum target, GLuint buffer) { host_bind_buffer(target, buffer); }
static void s_Enable(GLenum capability) { host_enable(capability); }
static void s_Disable(GLenum capability) { host_disable(capability); }
static void s_DrawArrays(GLenum mode, GLint first, GLsizei count) { host_draw_arrays(mode, first, count); }

static void s_DrawElements(GLenum mode, GLsizei count, GLenum type, const void *offset) {
    host_draw_elements(mode, count, type, (unsigned)(size_t)offset);
}

static void s_ActiveTexture(GLenum unit) { host_active_texture(unit); }
static void s_BindTexture(GLenum target, GLuint texture) { host_bind_texture(target, texture); }
static void s_TexParameteri(GLenum target, GLenum name, GLint value) { host_tex_parameteri(target, name, value); }
static void s_BindFramebuffer(GLenum target, GLuint framebuffer) { host_bind_framebuffer(target, framebuffer); }

static void s_FramebufferTexture2D(GLenum target, GLenum attachment, GLenum texture_target, GLuint texture,
                                   GLint level) {
    host_framebuffer_texture_2d(target, attachment, texture_target, texture, level);
}

static void s_BindRenderbuffer(GLenum target, GLuint renderbuffer) { host_bind_renderbuffer(target, renderbuffer); }

static void s_RenderbufferStorage(GLenum target, GLenum format, GLsizei width, GLsizei height) {
    host_renderbuffer_storage(target, format, width, height);
}

static void s_FramebufferRenderbuffer(GLenum target, GLenum attachment, GLenum renderbuffer_target,
                                      GLuint renderbuffer) {
    host_framebuffer_renderbuffer(target, attachment, renderbuffer_target, renderbuffer);
}

static GLenum s_CheckFramebufferStatus(GLenum target) { return host_check_framebuffer_status(target); }
static void s_Viewport(GLint x, GLint y, GLsizei width, GLsizei height) { host_viewport(x, y, width, height); }
static void s_DepthMask(GLboolean on) { host_depth_mask(on); }
static void s_DepthFunc(GLenum function) { host_depth_func(function); }
static void s_BlendFunc(GLenum source, GLenum destination) { host_blend_func(source, destination); }
static void s_BlendEquation(GLenum mode) { host_blend_equation(mode); }

// glad's pointers ---------------------------------------------------------------------------------

// glad's typedefs are upper case, its pointers mixed case, so each pair is spelled out.
#define POINTER(type, name) PFNGL##type##PROC glad_gl##name = s_##name;

POINTER(ACTIVETEXTURE, ActiveTexture)
POINTER(ATTACHSHADER, AttachShader)
POINTER(BINDATTRIBLOCATION, BindAttribLocation)
POINTER(BINDBUFFER, BindBuffer)
POINTER(BINDFRAMEBUFFER, BindFramebuffer)
POINTER(BINDRENDERBUFFER, BindRenderbuffer)
POINTER(BINDTEXTURE, BindTexture)
POINTER(BLENDEQUATION, BlendEquation)
POINTER(BLENDEQUATIONSEPARATE, BlendEquationSeparate)
POINTER(BLENDFUNC, BlendFunc)
POINTER(BLENDFUNCSEPARATE, BlendFuncSeparate)
POINTER(BUFFERDATA, BufferData)
POINTER(BUFFERSUBDATA, BufferSubData)
POINTER(CHECKFRAMEBUFFERSTATUS, CheckFramebufferStatus)
POINTER(CLEAR, Clear)
POINTER(CLEARCOLOR, ClearColor)
POINTER(CLEARDEPTHF, ClearDepthf)
POINTER(COLORMASK, ColorMask)
POINTER(COMPILESHADER, CompileShader)
POINTER(COMPRESSEDTEXIMAGE2D, CompressedTexImage2D)
POINTER(CREATEPROGRAM, CreateProgram)
POINTER(CREATESHADER, CreateShader)
POINTER(CULLFACE, CullFace)
POINTER(DELETEBUFFERS, DeleteBuffers)
POINTER(DELETEFRAMEBUFFERS, DeleteFramebuffers)
POINTER(DELETEPROGRAM, DeleteProgram)
POINTER(DELETERENDERBUFFERS, DeleteRenderbuffers)
POINTER(DELETESHADER, DeleteShader)
POINTER(DELETETEXTURES, DeleteTextures)
POINTER(DEPTHFUNC, DepthFunc)
POINTER(DEPTHMASK, DepthMask)
POINTER(DETACHSHADER, DetachShader)
POINTER(DISABLE, Disable)
POINTER(DISABLEVERTEXATTRIBARRAY, DisableVertexAttribArray)
POINTER(DRAWARRAYS, DrawArrays)
POINTER(DRAWELEMENTS, DrawElements)
POINTER(ENABLE, Enable)
POINTER(ENABLEVERTEXATTRIBARRAY, EnableVertexAttribArray)
POINTER(FRAMEBUFFERRENDERBUFFER, FramebufferRenderbuffer)
POINTER(FRAMEBUFFERTEXTURE2D, FramebufferTexture2D)
POINTER(FRONTFACE, FrontFace)
POINTER(GENBUFFERS, GenBuffers)
POINTER(GENFRAMEBUFFERS, GenFramebuffers)
POINTER(GENRENDERBUFFERS, GenRenderbuffers)
POINTER(GENTEXTURES, GenTextures)
POINTER(GENERATEMIPMAP, GenerateMipmap)
POINTER(GETATTRIBLOCATION, GetAttribLocation)
POINTER(GETERROR, GetError)
POINTER(GETFLOATV, GetFloatv)
POINTER(GETFRAMEBUFFERATTACHMENTPARAMETERIV, GetFramebufferAttachmentParameteriv)
POINTER(GETINTEGERV, GetIntegerv)
POINTER(GETPROGRAMINFOLOG, GetProgramInfoLog)
POINTER(GETPROGRAMIV, GetProgramiv)
POINTER(GETSHADERINFOLOG, GetShaderInfoLog)
POINTER(GETSHADERIV, GetShaderiv)
POINTER(GETSTRING, GetString)
POINTER(GETUNIFORMLOCATION, GetUniformLocation)
POINTER(LINEWIDTH, LineWidth)
POINTER(LINKPROGRAM, LinkProgram)
POINTER(PIXELSTOREI, PixelStorei)
POINTER(READPIXELS, ReadPixels)
POINTER(RENDERBUFFERSTORAGE, RenderbufferStorage)
POINTER(SCISSOR, Scissor)
POINTER(SHADERSOURCE, ShaderSource)
POINTER(TEXIMAGE2D, TexImage2D)
POINTER(TEXPARAMETERF, TexParameterf)
POINTER(TEXPARAMETERI, TexParameteri)
POINTER(TEXSUBIMAGE2D, TexSubImage2D)
POINTER(UNIFORM1FV, Uniform1fv)
POINTER(UNIFORM1I, Uniform1i)
POINTER(UNIFORM1IV, Uniform1iv)
POINTER(UNIFORM2FV, Uniform2fv)
POINTER(UNIFORM2IV, Uniform2iv)
POINTER(UNIFORM3FV, Uniform3fv)
POINTER(UNIFORM3IV, Uniform3iv)
POINTER(UNIFORM4F, Uniform4f)
POINTER(UNIFORM4FV, Uniform4fv)
POINTER(UNIFORM4IV, Uniform4iv)
POINTER(UNIFORMMATRIX4FV, UniformMatrix4fv)
POINTER(USEPROGRAM, UseProgram)
POINTER(VERTEXATTRIB1FV, VertexAttrib1fv)
POINTER(VERTEXATTRIB2FV, VertexAttrib2fv)
POINTER(VERTEXATTRIB3FV, VertexAttrib3fv)
POINTER(VERTEXATTRIB4FV, VertexAttrib4fv)
POINTER(VERTEXATTRIBPOINTER, VertexAttribPointer)
POINTER(VIEWPORT, Viewport)
