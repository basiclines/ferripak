#define _GNU_SOURCE
#include <EGL/egl.h>
#include <EGL/eglext.h>
#include <GLES2/gl2.h>
#include <dlfcn.h>
#include <drm/vc4_drm.h>
#include <fcntl.h>
#include <gbm.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../platform.h"

unsigned long gpu_jobs;

/* Exported with -rdynamic so Mesa's VC4 submissions pass through this counter. */
int ioctl(int fd, unsigned long request, ...) {
  static int (*real)(int, unsigned long, ...);
  if (!real) real = (int (*)(int, unsigned long, ...))dlsym(RTLD_NEXT, "ioctl");
  va_list args;
  va_start(args, request);
  void *argument = va_arg(args, void *);
  va_end(args);
  if (request == DRM_IOCTL_VC4_SUBMIT_CL) gpu_jobs++;
  return real(fd, request, argument);
}

static void die(const char *message) {
  fprintf(stderr, "headless: %s\n", message);
  exit(1);
}

retro_proc_address_t platform_proc_address(const char *symbol) {
  retro_proc_address_t address = (retro_proc_address_t)eglGetProcAddress(symbol);
  return address ? address : (retro_proc_address_t)dlsym(RTLD_DEFAULT, symbol);
}

void platform_open_gpu(void) {
  int fd = open("/dev/dri/renderD128", O_RDWR | O_CLOEXEC);
  if (fd < 0) die("cannot open /dev/dri/renderD128");
  struct gbm_device *gbm = gbm_create_device(fd);
  PFNEGLGETPLATFORMDISPLAYEXTPROC platform_display =
      (PFNEGLGETPLATFORMDISPLAYEXTPROC)eglGetProcAddress("eglGetPlatformDisplayEXT");
  EGLDisplay display = platform_display(EGL_PLATFORM_GBM_KHR, gbm, NULL);
  if (!eglInitialize(display, NULL, NULL)) die("eglInitialize failed");
  eglBindAPI(EGL_OPENGL_ES_API);
  EGLint config_attributes[] = {EGL_RENDERABLE_TYPE, EGL_OPENGL_ES2_BIT, EGL_NONE};
  EGLConfig config;
  EGLint configs = 0;
  if (!eglChooseConfig(display, config_attributes, &config, 1, &configs) || !configs)
    die("no OpenGL ES 2.0 config");
  EGLint context_attributes[] = {EGL_CONTEXT_CLIENT_VERSION, 2, EGL_NONE};
  EGLContext context = eglCreateContext(display, config, EGL_NO_CONTEXT, context_attributes);
  if (context == EGL_NO_CONTEXT || !eglMakeCurrent(display, EGL_NO_SURFACE, EGL_NO_SURFACE, context))
    die("cannot make a surfaceless OpenGL ES 2.0 context current");
  printf("gl %s | %s\n", glGetString(GL_VERSION), glGetString(GL_RENDERER));
}

static long status_kb(const char *path, const char *key) {
  FILE *file = fopen(path, "r");
  char line[256];
  long value = -1;
  size_t length = strlen(key);
  while (file && fgets(line, sizeof line, file))
    if (!strncmp(line, key, length)) value = atol(line + length);
  if (file) fclose(file);
  return value;
}

void platform_memory(long *hwm_kb, long *pss_kb) {
  *hwm_kb = status_kb("/proc/self/status", "VmHWM:");
  *pss_kb = status_kb("/proc/self/smaps_rollup", "Pss:");
}
const char *platform_memory_kind(void) { return "pss_kb"; }
