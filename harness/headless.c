/* Headless libretro frontend for checks and measurements. Plays any core without a
 * display: scripted RetroPad input, pixels read back, startup time, frame rate, memory and audio.
 * Software-rendered cores send XRGB8888 frames. Hardware cores get GLES2 on Linux or a Vulkan
 * interface over MoltenVK on macOS. Platform backends own presentation, readback and memory.
 *
 * Usage: headless CORE [CONTENT] [--frames N] [--cycles N] [--paced] [--hold BUTTON@FROM-TO]...
 *                     [--probe FRAME]... [--shot FRAME:FILE.ppm]... [--save-dir DIR] [--save FILE]
 * Frames count from 0. --hold UP@10-20 holds Up during frames 10 to 20 inclusive. --probe prints
 * the centre pixel after that frame. --cycles loads, plays and unloads the game N times. --paced
 * runs at the core's frame rate, like RetroArch with vsync, instead of as fast as possible. --save
 * loads the game's save RAM from FILE after each load and writes it back before each unload,
 * like RetroArch's .srm files. Build and run it with headless.sh. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#include "libretro.h"
#include "platform.h"

#define MAX_LIST 64

static struct {
  void (*init)(void);
  void (*deinit)(void);
  void (*set_environment)(retro_environment_t);
  void (*set_video_refresh)(retro_video_refresh_t);
  void (*set_audio_sample)(retro_audio_sample_t);
  void (*set_audio_sample_batch)(retro_audio_sample_batch_t);
  void (*set_input_poll)(retro_input_poll_t);
  void (*set_input_state)(retro_input_state_t);
  void (*get_system_info)(struct retro_system_info *);
  void (*get_system_av_info)(struct retro_system_av_info *);
  bool (*load_game)(const struct retro_game_info *);
  void (*unload_game)(void);
  void (*run)(void);
  void *(*memory_data)(unsigned);
  size_t (*memory_size)(unsigned);
} core;

static struct { unsigned id, from, to; } holds[MAX_LIST];
static unsigned hold_count, probes[MAX_LIST], probe_count, shot_frames[MAX_LIST], shot_count;
static const char *shot_files[MAX_LIST];
static const char *save_dir = "/tmp", *save_file;

static struct retro_hw_render_callback hw;
static bool hw_requested, frame_valid, xrgb8888;
static unsigned frame, video_width, video_height;
static unsigned long audio_frames, audio_loud;
static unsigned char *software_frame; /* a copy of the last software frame */
static size_t software_pitch, software_size;

static double now_ms(void) {
  struct timespec t;
  clock_gettime(CLOCK_MONOTONIC, &t);
  return t.tv_sec * 1e3 + t.tv_nsec / 1e6;
}

static void die(const char *message) {
  fprintf(stderr, "headless: %s\n", message);
  exit(1);
}

static void core_log(enum retro_log_level level, const char *fmt, ...) {
  (void)level;
  va_list args;
  va_start(args, fmt);
  vfprintf(stderr, fmt, args);
  va_end(args);
}

static struct { char key[64]; char val[64]; } opts[MAX_LIST];
static unsigned opt_count;

static bool environment(unsigned cmd, void *data) {
  switch (cmd) {
  case RETRO_ENVIRONMENT_GET_CORE_OPTIONS_VERSION:
    *(unsigned *)data = 2;
    return true;
  case RETRO_ENVIRONMENT_SET_CORE_OPTIONS_V2:
  case RETRO_ENVIRONMENT_SET_VARIABLES:
    return true;
  case RETRO_ENVIRONMENT_GET_VARIABLE: {
    struct retro_variable *var = (struct retro_variable *)data;
    var->value = NULL;
    for (unsigned i = 0; i < opt_count; i++) {
      if (var->key && !strcmp(opts[i].key, var->key)) {
        var->value = opts[i].val;
        return true;
      }
    }
    return false;
  }
  case RETRO_ENVIRONMENT_GET_VARIABLE_UPDATE:
    *(bool *)data = false;
    return true;
  case RETRO_ENVIRONMENT_GET_LOG_INTERFACE:
    ((struct retro_log_callback *)data)->log = core_log;
    return true;
  case RETRO_ENVIRONMENT_SET_HW_RENDER: {
    struct retro_hw_render_callback *request = data;
    if (!platform_hw_context(request)) return false;
    hw = *request;
    hw_requested = true;
    return true;
  }
  case RETRO_ENVIRONMENT_GET_SAVE_DIRECTORY:
  case RETRO_ENVIRONMENT_GET_SYSTEM_DIRECTORY:
    *(const char **)data = save_dir;
    return true;
  case RETRO_ENVIRONMENT_SET_PIXEL_FORMAT:
    xrgb8888 = *(enum retro_pixel_format *)data == RETRO_PIXEL_FORMAT_XRGB8888;
    return xrgb8888;
  case RETRO_ENVIRONMENT_GET_CAN_DUPE:
    *(bool *)data = true;
    return true;
  case RETRO_ENVIRONMENT_SET_INPUT_DESCRIPTORS:
  case RETRO_ENVIRONMENT_SET_SUPPORT_NO_GAME:
  case RETRO_ENVIRONMENT_SET_GEOMETRY:
    return true;
  default:
    return platform_environment(cmd, data);
  }
}

static void video_refresh(const void *data, unsigned width, unsigned height, size_t pitch) {
  if (!data) return; /* a dupe: the last frame stays on screen */
  frame_valid = true;
  video_width = width;
  video_height = height;
  if (data == RETRO_HW_FRAME_BUFFER_VALID) return;
  if (pitch * height > software_size) software_frame = realloc(software_frame, software_size = pitch * height);
  memcpy(software_frame, data, pitch * height);
  software_pitch = pitch;
}

static void audio_sample(int16_t left, int16_t right) {
  audio_frames++;
  audio_loud += left || right;
}

static size_t audio_batch(const int16_t *data, size_t frames) {
  for (size_t i = 0; i < frames; i++) audio_sample(data[2 * i], data[2 * i + 1]);
  return frames;
}

static void input_poll(void) {}

static bool held(unsigned id) {
  for (unsigned i = 0; i < hold_count; i++)
    if (holds[i].id == id && frame >= holds[i].from && frame <= holds[i].to) return true;
  return false;
}

static int16_t input_state(unsigned port, unsigned device, unsigned index, unsigned id) {
  (void)index;
  if (port != 0 || device != RETRO_DEVICE_JOYPAD) return 0;
  if (id != RETRO_DEVICE_ID_JOYPAD_MASK) return held(id);
  int16_t mask = 0;
  for (unsigned button = 0; button < 16; button++) mask |= held(button) << button;
  return mask;
}

static unsigned button_id(const char *name) {
  static const char *names[] = {"B", "Y", "SELECT", "START", "UP", "DOWN", "LEFT", "RIGHT",
                                "A", "X", "L", "R", "L2", "R2", "L3", "R3"};
  for (unsigned id = 0; id < sizeof names / sizeof *names; id++)
    if (!strcmp(name, names[id])) return id;
  die("unknown button; use B Y SELECT START UP DOWN LEFT RIGHT A X L R L2 R2 L3 R3");
  return 0;
}

static void *symbol(void *library, const char *name) {
  void *address = dlsym(library, name);
  if (!address) die(name);
  return address;
}

/* The last frame as RGB pixels, top row first. */
static unsigned char *read_frame(void) {
  if (hw_requested) return platform_read_frame(video_width, video_height);
  size_t count = (size_t)video_width * video_height;
  unsigned char *rgb = malloc(count * 3);
  if (!software_frame) die("the core has not sent a frame yet");
  if (!xrgb8888) die("the harness reads XRGB8888 frames only");
  for (size_t i = 0; i < count; i++) {
    uint32_t pixel = *(uint32_t *)(software_frame + i / video_width * software_pitch + i % video_width * 4);
    rgb[i * 3] = pixel >> 16;
    rgb[i * 3 + 1] = pixel >> 8;
    rgb[i * 3 + 2] = pixel;
  }
  return rgb;
}

static void probe(void) {
  unsigned char *pixels = read_frame();
  unsigned char *centre = pixels + ((size_t)(video_height / 2) * video_width + video_width / 2) * 3;
  printf("probe %u %u %u %u\n", frame, centre[0], centre[1], centre[2]);
  free(pixels);
}

static void shot(const char *file) {
  unsigned char *pixels = read_frame();
  FILE *out = fopen(file, "wb");
  if (!out) die("cannot write screenshot");
  fprintf(out, "P6\n%u %u\n255\n", video_width, video_height);
  fwrite(pixels, 3, (size_t)video_width * video_height, out);
  fclose(out);
  free(pixels);
}

/* Copies the save RAM from (loading) or to (!loading) the --save file, as RetroArch does with .srm. */
static void sync_save(bool loading) {
  void *memory = core.memory_data(RETRO_MEMORY_SAVE_RAM);
  size_t size = core.memory_size(RETRO_MEMORY_SAVE_RAM);
  if (!save_file || !memory || !size) return;
  FILE *file = fopen(save_file, loading ? "rb" : "wb");
  if (!file) {
    if (loading) return; /* no save yet */
    die("cannot write the save file");
  }
  size_t moved = loading ? fread(memory, 1, size, file) : fwrite(memory, 1, size, file);
  fclose(file);
  if (!loading && moved != size) die("cannot write the save file");
}

static void *read_content(const char *path, size_t *size) {
  FILE *file = fopen(path, "rb");
  if (!file) die("cannot open content");
  fseek(file, 0, SEEK_END);
  *size = ftell(file);
  rewind(file);
  void *data = malloc(*size ? *size : 1);
  if (fread(data, 1, *size, file) != *size) die("cannot read content");
  fclose(file);
  return data;
}

int main(int argc, char **argv) {
  const char *core_path = NULL, *content = NULL;
  unsigned frames = 600, cycles = 1;
  bool paced = false;
  for (int i = 1; i < argc; i++) {
    char name[16];
    if (!strcmp(argv[i], "--frames") && i + 1 < argc) frames = atoi(argv[++i]);
    else if (!strcmp(argv[i], "--cycles") && i + 1 < argc) cycles = atoi(argv[++i]);
    else if (!strcmp(argv[i], "--paced")) paced = true;
    else if (!strcmp(argv[i], "--save-dir") && i + 1 < argc) save_dir = argv[++i];
    else if (!strcmp(argv[i], "--save") && i + 1 < argc) save_file = argv[++i];
    else if (!strcmp(argv[i], "--probe") && i + 1 < argc && probe_count < MAX_LIST) probes[probe_count++] = atoi(argv[++i]);
    else if (!strcmp(argv[i], "--hold") && i + 1 < argc && hold_count < MAX_LIST) {
      if (sscanf(argv[++i], "%15[A-Z0-9]@%u-%u", name, &holds[hold_count].from, &holds[hold_count].to) != 3)
        die("--hold expects BUTTON@FROM-TO");
      holds[hold_count++].id = button_id(name);
    } else if (!strcmp(argv[i], "--shot") && i + 1 < argc && shot_count < MAX_LIST) {
      char *colon = strchr(argv[++i], ':');
      if (!colon) die("--shot expects FRAME:FILE");
      shot_frames[shot_count] = atoi(argv[i]);
      shot_files[shot_count++] = colon + 1;
    } else if (!strcmp(argv[i], "--opt") && i + 1 < argc && opt_count < MAX_LIST) {
      char *eq = strchr(argv[++i], '=');
      if (!eq) die("--opt expects KEY=VALUE");
      size_t klen = (size_t)(eq - argv[i]);
      if (klen >= sizeof opts[0].key) klen = sizeof opts[0].key - 1;
      memcpy(opts[opt_count].key, argv[i], klen);
      opts[opt_count].key[klen] = '\0';
      snprintf(opts[opt_count].val, sizeof opts[0].val, "%s", eq + 1);
      opt_count++;
    } else if (!core_path) core_path = argv[i];
    else if (!content) content = argv[i];
    else die("unexpected argument");
  }
  if (!core_path) die("usage: headless CORE [CONTENT] [options]");

  double start = now_ms();
  void *library = dlopen(core_path, RTLD_NOW | RTLD_LOCAL);
  if (!library) die(dlerror());
  core.init = symbol(library, "retro_init");
  core.deinit = symbol(library, "retro_deinit");
  core.set_environment = symbol(library, "retro_set_environment");
  core.set_video_refresh = symbol(library, "retro_set_video_refresh");
  core.set_audio_sample = symbol(library, "retro_set_audio_sample");
  core.set_audio_sample_batch = symbol(library, "retro_set_audio_sample_batch");
  core.set_input_poll = symbol(library, "retro_set_input_poll");
  core.set_input_state = symbol(library, "retro_set_input_state");
  core.get_system_info = symbol(library, "retro_get_system_info");
  core.get_system_av_info = symbol(library, "retro_get_system_av_info");
  core.load_game = symbol(library, "retro_load_game");
  core.unload_game = symbol(library, "retro_unload_game");
  core.run = symbol(library, "retro_run");
  core.memory_data = symbol(library, "retro_get_memory_data");
  core.memory_size = symbol(library, "retro_get_memory_size");

  core.set_environment(environment);
  core.set_video_refresh(video_refresh);
  core.set_audio_sample(audio_sample);
  core.set_audio_sample_batch(audio_batch);
  core.set_input_poll(input_poll);
  core.set_input_state(input_state);
  core.init();

  struct retro_system_info info = {0};
  core.get_system_info(&info);
  struct retro_game_info game = {0};
  if (content) {
    game.path = content;
    if (!info.need_fullpath) game.data = read_content(content, &game.size);
  }

  for (unsigned cycle = 0; cycle < cycles; cycle++) {
    if (cycle) start = now_ms();
    hw_requested = false;
    if (!core.load_game(content ? &game : NULL)) die("retro_load_game failed");
    sync_save(true);
    audio_frames = audio_loud = 0;
    struct retro_system_av_info av = {0};
    core.get_system_av_info(&av);
    if (hw_requested) {
      platform_graphics_open(&hw, &av);
      hw.context_reset();
    }

    // The first frame starts the game, which compiles its shaders, so it's timed on its own.
    double ready = 0, first = 0, worst = 0, run_start = now_ms();
    double frame_ms = paced && av.timing.fps > 0 ? 1e3 / av.timing.fps : 0;
    gpu_jobs = 0;
    for (frame = 0; frame < frames; frame++) {
      double wait = run_start + frame * frame_ms - now_ms();
      if (wait > 0) usleep(wait * 1e3);
      double before = now_ms();
      frame_valid = false;
      core.run();
      if (hw_requested) {
        platform_present(frame_valid);
      }
      double took = now_ms() - before;
      if (frame == 0) first = took;
      else if (took > worst) worst = took;
      if (frame_valid && !ready) ready = now_ms() - start;
      for (unsigned i = 0; i < probe_count; i++)
        if (probes[i] == frame) probe();
      for (unsigned i = 0; i < shot_count; i++)
        if (shot_frames[i] == frame) shot(shot_files[i]);
    }
    double seconds = (now_ms() - run_start) / 1e3;

    printf("cycle %u\n", cycle);
    printf("ready_ms %.1f\n", ready);
    printf("frames %u seconds %.2f fps %.1f first_ms %.1f worst_ms %.1f\n", frames, seconds, frames / seconds,
           first, worst);
    long hwm_kb, pss_kb;
    platform_memory(&hwm_kb, &pss_kb);
    printf("memory hwm_kb %ld %s %ld\n", hwm_kb, platform_memory_kind(), pss_kb);
    printf("audio_frames %lu loud %lu\n", audio_frames, audio_loud);
    printf("gpu_jobs %lu\n", gpu_jobs);
    fflush(stdout);

    sync_save(false);
    if (hw_requested && hw.context_destroy) hw.context_destroy();
    core.unload_game();
    if (hw_requested) platform_graphics_close();
  }
  core.deinit();
  dlclose(library);
  free((void *)game.data);
  free(software_frame);
  return 0;
}
