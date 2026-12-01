#ifndef FERRIPAK_VULKAN_H
#define FERRIPAK_VULKAN_H
#include <stdbool.h>
#include <stdint.h>
#ifdef __cplusplus
extern "C" {
#endif
bool ferripak_vk_open(const void *interface);
void ferripak_vk_close(void);
bool ferripak_vk_begin(unsigned width, unsigned height);
bool ferripak_vk_finish(void);
const char *ferripak_vk_error(void);
void ferripak_vk_clear_error(void);
const void *ferripak_vk_proc(const char *name);
#ifdef __cplusplus
}
#endif
#endif
