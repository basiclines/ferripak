#ifndef FERRIPAK_HARNESS_PLATFORM_H
#define FERRIPAK_HARNESS_PLATFORM_H

#include "libretro.h"

#ifdef __cplusplus
extern "C" {
#endif
extern unsigned long gpu_jobs;

void platform_open_gpu(void);
retro_proc_address_t platform_proc_address(const char *symbol);
void platform_memory(long *hwm_kb, long *pss_kb);
const char *platform_memory_kind(void);
bool platform_hw_context(struct retro_hw_render_callback *request);
bool platform_environment(unsigned cmd, void *data);
void platform_graphics_open(const struct retro_hw_render_callback *hw, const struct retro_system_av_info *av);
void platform_present(bool valid);
unsigned char *platform_read_frame(unsigned width, unsigned height);
void platform_graphics_close(void);
#ifdef __cplusplus
}
#endif

#endif
