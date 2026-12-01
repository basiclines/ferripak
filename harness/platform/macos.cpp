#define VK_NO_PROTOTYPES
#include "libretro_vulkan.h"
#include "../platform.h"
#include <dlfcn.h>
#include <mach/mach.h>
#include <sys/resource.h>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <vector>

unsigned long gpu_jobs;
namespace {
void *library;
VkInstance instance;
VkPhysicalDevice gpu;
VkDevice device;
VkQueue queue;
unsigned family;
VkCommandPool pool;
retro_hw_render_interface_vulkan api{};
retro_vulkan_image image{};
retro_hw_render_callback hardware{};
std::vector<VkCommandBuffer> pending;
PFN_vkGetInstanceProcAddr get_instance;
PFN_vkGetDeviceProcAddr get_device;
#define FUNCTIONS(X) X(DestroyInstance) X(EnumeratePhysicalDevices) X(GetPhysicalDeviceProperties) \
 X(GetPhysicalDeviceQueueFamilyProperties) X(GetPhysicalDeviceMemoryProperties) X(CreateDevice) \
 X(DestroyDevice) X(GetDeviceQueue) X(QueueWaitIdle) X(QueueSubmit) X(CreateCommandPool) \
 X(DestroyCommandPool) X(AllocateCommandBuffers) X(FreeCommandBuffers) X(BeginCommandBuffer) \
 X(EndCommandBuffer) X(CreateBuffer) X(DestroyBuffer) X(GetBufferMemoryRequirements) \
 X(AllocateMemory) X(FreeMemory) X(BindBufferMemory) X(MapMemory) X(UnmapMemory) \
 X(CmdPipelineBarrier) X(CmdCopyImageToBuffer)
#define DECLARE(name) PFN_vk##name vk##name;
FUNCTIONS(DECLARE)
#undef DECLARE
[[noreturn]] void die(const char *text) { std::fprintf(stderr, "headless: %s\n", text); std::exit(1); }
void check(VkResult result, const char *what) {
    if (result != VK_SUCCESS) {
        std::fprintf(stderr, "headless: %s failed: %d\n", what, result);
        std::exit(1);
    }
}
void wait_gpu(void *) { check(vkQueueWaitIdle(queue), "vkQueueWaitIdle"); }
unsigned sync_index(void *) { return 0; }
unsigned sync_mask(void *) { return 1; }
void lock_queue(void *) {}
void set_image(void *, const retro_vulkan_image *submitted, unsigned count, const VkSemaphore *, unsigned) {
    if (count) die("the Mac harness requires command-buffer submission, not external semaphores");
    image = *submitted;
}
void set_commands(void *, unsigned count, const VkCommandBuffer *commands) { pending.assign(commands, commands + count); }
void submit(unsigned count, const VkCommandBuffer *commands) {
    VkSubmitInfo info{VK_STRUCTURE_TYPE_SUBMIT_INFO};
    info.commandBufferCount = count;
    info.pCommandBuffers = commands;
    check(vkQueueSubmit(queue, 1, &info, VK_NULL_HANDLE), "vkQueueSubmit");
    wait_gpu(nullptr);
}
}

bool platform_hw_context(retro_hw_render_callback *request) {
    if (request->context_type != RETRO_HW_CONTEXT_VULKAN) return false;
    hardware = *request;
    return true;
}
bool platform_environment(unsigned cmd, void *data) {
    if (cmd == RETRO_ENVIRONMENT_GET_HW_RENDER_INTERFACE) {
        *static_cast<const retro_hw_render_interface **>(data) =
            reinterpret_cast<const retro_hw_render_interface *>(&api);
        return device != VK_NULL_HANDLE;
    }
    return false;
}
void platform_open_gpu() {
    const char *path = std::getenv("FERRIPAK_MOLTENVK");
    if (!path) path = std::getenv("RUSTRO_MOLTENVK");
    if (!path) path = "/Applications/RetroArch.app/Contents/Frameworks/MoltenVK.framework/MoltenVK";
    library = dlopen(path, RTLD_NOW | RTLD_LOCAL);
    if (!library) die(dlerror());
    get_instance = reinterpret_cast<PFN_vkGetInstanceProcAddr>(dlsym(library, "vkGetInstanceProcAddr"));
    if (!get_instance) die("MoltenVK lacks vkGetInstanceProcAddr");
    auto create = reinterpret_cast<PFN_vkCreateInstance>(get_instance(VK_NULL_HANDLE, "vkCreateInstance"));
    VkApplicationInfo app{VK_STRUCTURE_TYPE_APPLICATION_INFO};
    app.pApplicationName = "Ferripak headless";
    app.apiVersion = VK_API_VERSION_1_0;
    VkInstanceCreateInfo ci{VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO};
    ci.pApplicationInfo = &app;
    check(create(&ci, nullptr, &instance), "vkCreateInstance");
#define LOAD(name) vk##name = reinterpret_cast<PFN_vk##name>(get_instance(instance, "vk" #name)); \
    if (!vk##name) die("MoltenVK lacks vk" #name);
    FUNCTIONS(LOAD)
#undef LOAD
    get_device = reinterpret_cast<PFN_vkGetDeviceProcAddr>(get_instance(instance, "vkGetDeviceProcAddr"));
    unsigned count = 0;
    check(vkEnumeratePhysicalDevices(instance, &count, nullptr), "vkEnumeratePhysicalDevices");
    if (!count) die("MoltenVK found no Metal GPU");
    std::vector<VkPhysicalDevice> devices(count);
    check(vkEnumeratePhysicalDevices(instance, &count, devices.data()), "vkEnumeratePhysicalDevices");
    gpu = devices[0];
    VkPhysicalDeviceProperties properties;
    vkGetPhysicalDeviceProperties(gpu, &properties);
    if (properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_CPU) die("refusing a software Vulkan renderer");
    std::printf("vulkan %u.%u.%u | %s | MoltenVK\n", VK_VERSION_MAJOR(properties.apiVersion),
        VK_VERSION_MINOR(properties.apiVersion), VK_VERSION_PATCH(properties.apiVersion), properties.deviceName);
    vkGetPhysicalDeviceQueueFamilyProperties(gpu, &count, nullptr);
    std::vector<VkQueueFamilyProperties> families(count);
    vkGetPhysicalDeviceQueueFamilyProperties(gpu, &count, families.data());
    for (family = 0; family < count; family++) if (families[family].queueFlags & VK_QUEUE_GRAPHICS_BIT) break;
    if (family == count) die("MoltenVK has no graphics queue");
    float priority = 1;
    VkDeviceQueueCreateInfo qi{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO};
    qi.queueFamilyIndex = family; qi.queueCount = 1; qi.pQueuePriorities = &priority;
    const char *device_extensions[] = {"VK_KHR_portability_subset"};
    VkDeviceCreateInfo di{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO};
    di.queueCreateInfoCount = 1; di.pQueueCreateInfos = &qi;
    di.enabledExtensionCount = 1; di.ppEnabledExtensionNames = device_extensions;
    check(vkCreateDevice(gpu, &di, nullptr, &device), "vkCreateDevice");
    vkGetDeviceQueue(device, family, 0, &queue);
    VkCommandPoolCreateInfo pi{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
    pi.queueFamilyIndex = family;
    check(vkCreateCommandPool(device, &pi, nullptr, &pool), "vkCreateCommandPool");
    api = {};
    api.interface_type = RETRO_HW_RENDER_INTERFACE_VULKAN;
    api.interface_version = RETRO_HW_RENDER_INTERFACE_VULKAN_VERSION;
    api.instance = instance; api.gpu = gpu; api.device = device;
    api.queue = queue; api.queue_index = family;
    api.get_device_proc_addr = get_device; api.get_instance_proc_addr = get_instance;
    api.set_image = set_image; api.get_sync_index = sync_index; api.get_sync_index_mask = sync_mask;
    api.set_command_buffers = set_commands; api.wait_sync_index = wait_gpu;
    api.lock_queue = api.unlock_queue = lock_queue;
}
retro_proc_address_t platform_proc_address(const char *) { return nullptr; }
void platform_graphics_open(const retro_hw_render_callback *, const retro_system_av_info *) { platform_open_gpu(); }
void platform_present(bool) {
    if (!pending.empty()) {
        submit(pending.size(), pending.data());
        pending.clear();
    }
}
unsigned char *platform_read_frame(unsigned width, unsigned height) {
    if (!image.create_info.image) die("the Vulkan core has not submitted a frame");
    VkBuffer buffer;
    VkBufferCreateInfo bi{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO};
    bi.size = size_t(width) * height * 4;
    bi.usage = VK_BUFFER_USAGE_TRANSFER_DST_BIT;
    check(vkCreateBuffer(device, &bi, nullptr, &buffer), "vkCreateBuffer(capture)");
    VkMemoryRequirements req;
    vkGetBufferMemoryRequirements(device, buffer, &req);
    VkPhysicalDeviceMemoryProperties memory;
    vkGetPhysicalDeviceMemoryProperties(gpu, &memory);
    unsigned type;
    for (type = 0; type < memory.memoryTypeCount; type++)
        if ((req.memoryTypeBits & (1u << type)) &&
            (memory.memoryTypes[type].propertyFlags & (VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT |
                VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)) ==
            (VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)) break;
    if (type == memory.memoryTypeCount) die("no host-visible capture memory");
    VkMemoryAllocateInfo mi{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
    mi.allocationSize = req.size; mi.memoryTypeIndex = type;
    VkDeviceMemory allocation;
    check(vkAllocateMemory(device, &mi, nullptr, &allocation), "vkAllocateMemory(capture)");
    check(vkBindBufferMemory(device, buffer, allocation, 0), "vkBindBufferMemory(capture)");
    VkCommandBufferAllocateInfo ai{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
    ai.commandPool = pool; ai.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY; ai.commandBufferCount = 1;
    VkCommandBuffer commands;
    check(vkAllocateCommandBuffers(device, &ai, &commands), "vkAllocateCommandBuffers(capture)");
    VkCommandBufferBeginInfo begin{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
    check(vkBeginCommandBuffer(commands, &begin), "vkBeginCommandBuffer(capture)");
    VkImageMemoryBarrier barrier{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER};
    barrier.srcAccessMask = VK_ACCESS_MEMORY_WRITE_BIT | VK_ACCESS_MEMORY_READ_BIT;
    barrier.dstAccessMask = VK_ACCESS_TRANSFER_READ_BIT;
    barrier.oldLayout = image.image_layout; barrier.newLayout = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
    barrier.srcQueueFamilyIndex = barrier.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
    barrier.image = image.create_info.image; barrier.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
    vkCmdPipelineBarrier(commands, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT,
        0, 0, nullptr, 0, nullptr, 1, &barrier);
    VkBufferImageCopy copy{};
    copy.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
    copy.imageExtent = {width, height, 1};
    vkCmdCopyImageToBuffer(commands, image.create_info.image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, buffer, 1, &copy);
    std::swap(barrier.oldLayout, barrier.newLayout);
    barrier.srcAccessMask = VK_ACCESS_TRANSFER_READ_BIT; barrier.dstAccessMask = VK_ACCESS_SHADER_READ_BIT;
    vkCmdPipelineBarrier(commands, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT,
        0, 0, nullptr, 0, nullptr, 1, &barrier);
    check(vkEndCommandBuffer(commands), "vkEndCommandBuffer(capture)");
    submit(1, &commands);
    void *mapped;
    check(vkMapMemory(device, allocation, 0, VK_WHOLE_SIZE, 0, &mapped), "vkMapMemory(capture)");
    auto *rgb = static_cast<unsigned char *>(std::malloc(size_t(width) * height * 3));
    for (size_t y = 0; y < height; y++) for (size_t x = 0; x < width; x++) {
        auto source_y = hardware.bottom_left_origin ? height - 1 - y : y;
        std::memcpy(rgb + (y * width + x) * 3,
            static_cast<unsigned char *>(mapped) + (source_y * width + x) * 4, 3);
    }
    vkUnmapMemory(device, allocation);
    vkFreeCommandBuffers(device, pool, 1, &commands);
    vkDestroyBuffer(device, buffer, nullptr);
    vkFreeMemory(device, allocation, nullptr);
    return rgb;
}
void platform_graphics_close() {
    wait_gpu(nullptr);
    pending.clear(); image = {};
    vkDestroyCommandPool(device, pool, nullptr);
    vkDestroyDevice(device, nullptr);
    vkDestroyInstance(instance, nullptr);
    device = VK_NULL_HANDLE;
    dlclose(library);
}
void platform_memory(long *hwm, long *footprint) {
    rusage usage{};
    getrusage(RUSAGE_SELF, &usage);
    *hwm = usage.ru_maxrss / 1024;
    task_vm_info_data_t info{};
    mach_msg_type_number_t count = TASK_VM_INFO_COUNT;
    if (task_info(mach_task_self(), TASK_VM_INFO, reinterpret_cast<task_info_t>(&info), &count) != KERN_SUCCESS)
        die("cannot read the process memory footprint");
    *footprint = info.phys_footprint / 1024;
}
const char *platform_memory_kind() { return "footprint_kb"; }
