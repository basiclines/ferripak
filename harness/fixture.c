/* A tiny software-rendered libretro core that check.sh plays through the harness. It draws grey,
 * or red while Up is held, under a white band at the top, and repeats its last frame while B is
 * held, as cores do when nothing changed. */
#include <stdint.h>
#include <string.h>

#include "libretro.h"

enum { WIDTH = 64, HEIGHT = 36, BAND = WIDTH * 4 };
static uint32_t picture[WIDTH * HEIGHT];
static retro_environment_t environment;
static retro_video_refresh_t video;
static retro_input_poll_t input_poll;
static retro_input_state_t input_state;
static bool can_dupe;

void retro_set_environment(retro_environment_t callback) { environment = callback; }
void retro_set_video_refresh(retro_video_refresh_t callback) { video = callback; }
void retro_set_audio_sample(retro_audio_sample_t callback) { (void)callback; }
void retro_set_audio_sample_batch(retro_audio_sample_batch_t callback) { (void)callback; }
void retro_set_input_poll(retro_input_poll_t callback) { input_poll = callback; }
void retro_set_input_state(retro_input_state_t callback) { input_state = callback; }
void retro_init(void) {}
void retro_deinit(void) {}
void retro_get_system_info(struct retro_system_info *info) {
  memset(info, 0, sizeof *info);
  info->library_name = "fixture";
}
void retro_get_system_av_info(struct retro_system_av_info *info) {
  *info = (struct retro_system_av_info){{WIDTH, HEIGHT, WIDTH, HEIGHT, 0}, {60, 48000}};
}
bool retro_load_game(const struct retro_game_info *game) {
  (void)game;
  environment(RETRO_ENVIRONMENT_GET_CAN_DUPE, &can_dupe);
  enum retro_pixel_format format = RETRO_PIXEL_FORMAT_XRGB8888;
  return environment(RETRO_ENVIRONMENT_SET_PIXEL_FORMAT, &format);
}
void retro_unload_game(void) {}
void retro_run(void) {
  input_poll();
  if (can_dupe && input_state(0, RETRO_DEVICE_JOYPAD, 0, RETRO_DEVICE_ID_JOYPAD_B)) {
    video(NULL, WIDTH, HEIGHT, 0);
    return;
  }
  uint32_t colour = input_state(0, RETRO_DEVICE_JOYPAD, 0, RETRO_DEVICE_ID_JOYPAD_UP) ? 0xe61a1a : 0x26262b;
  for (unsigned i = 0; i < WIDTH * HEIGHT; i++) picture[i] = i < BAND ? 0xffffff : colour;
  video(picture, WIDTH, HEIGHT, WIDTH * 4);
}
void *retro_get_memory_data(unsigned id) {
  (void)id;
  return NULL;
}
size_t retro_get_memory_size(unsigned id) {
  (void)id;
  return 0;
}
