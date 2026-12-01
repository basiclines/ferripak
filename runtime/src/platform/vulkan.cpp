#define VK_NO_PROTOTYPES
#include "vulkan.h"
#include "shader.hpp"
#include "libretro_vulkan.h"
#include <algorithm>
#include <array>
#include <cstring>
#include <functional>
#include <map>
#include <memory>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>

namespace {
#define DEVICE_FUNCTIONS(X) \
 X(CreateBuffer) X(DestroyBuffer) X(GetBufferMemoryRequirements) X(AllocateMemory) X(FreeMemory) \
 X(BindBufferMemory) X(MapMemory) X(UnmapMemory) X(CreateImage) X(DestroyImage) \
 X(GetImageMemoryRequirements) X(BindImageMemory) X(CreateImageView) X(DestroyImageView) \
 X(CreateSampler) X(DestroySampler) X(CreateRenderPass) X(DestroyRenderPass) \
 X(CreateFramebuffer) X(DestroyFramebuffer) X(CreateShaderModule) X(DestroyShaderModule) \
 X(CreateDescriptorSetLayout) X(DestroyDescriptorSetLayout) X(CreatePipelineLayout) \
 X(DestroyPipelineLayout) X(CreateGraphicsPipelines) X(DestroyPipeline) \
 X(CreateCommandPool) X(DestroyCommandPool) X(ResetCommandPool) X(AllocateCommandBuffers) \
 X(BeginCommandBuffer) X(EndCommandBuffer) X(CreateDescriptorPool) X(DestroyDescriptorPool) \
 X(ResetDescriptorPool) X(AllocateDescriptorSets) X(UpdateDescriptorSets) X(DeviceWaitIdle) \
 X(CmdPipelineBarrier) X(CmdCopyBufferToImage) X(CmdBlitImage) X(CmdBeginRenderPass) X(CmdEndRenderPass) \
 X(CmdClearAttachments) X(CmdBindPipeline) X(CmdSetViewport) X(CmdSetScissor) \
 X(CmdBindVertexBuffers) X(CmdBindIndexBuffer) X(CmdBindDescriptorSets) X(CmdDraw) X(CmdDrawIndexed)
#define DECLARE(name) PFN_vk##name vk##name;
DEVICE_FUNCTIONS(DECLARE)
#undef DECLARE
VkDevice device;
VkPhysicalDeviceMemoryProperties memory_properties;
VkPhysicalDeviceProperties properties;
std::string error;
void check(VkResult result, const char *what) {
    if (result != VK_SUCCESS) throw std::runtime_error(std::string(what) + " failed: " + std::to_string(result));
}
template<class F> auto guarded(F action) -> decltype(action()) {
    try { return action(); }
    catch (const std::exception &failure) {
        if (error.empty()) error = failure.what();
        return {};
    }
}
template<class F> void command(F action) {
    try { action(); }
    catch (const std::exception &failure) { if (error.empty()) error = failure.what(); }
}
unsigned memory_type(unsigned bits, VkMemoryPropertyFlags flags) {
    for (unsigned i = 0; i < memory_properties.memoryTypeCount; i++)
        if ((bits & (1u << i)) && (memory_properties.memoryTypes[i].propertyFlags & flags) == flags) return i;
    throw std::runtime_error("Vulkan cannot provide the required GPU memory type");
}
struct Image {
    VkImage image{};
    VkImageView view{};
    VkDeviceMemory memory{};
    VkImageLayout layout = VK_IMAGE_LAYOUT_UNDEFINED;
    unsigned width, height;
    bool depth;
    Image(unsigned w, unsigned h, bool d = false) : width(w), height(h), depth(d) {
        if (!w || !h || w > properties.limits.maxImageDimension2D || h > properties.limits.maxImageDimension2D)
            throw std::runtime_error("Vulkan image dimensions are unsupported");
        VkImageCreateInfo ci{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO};
        ci.flags = d ? 0 : VK_IMAGE_CREATE_MUTABLE_FORMAT_BIT;
        ci.imageType = VK_IMAGE_TYPE_2D;
        ci.format = d ? VK_FORMAT_D32_SFLOAT : VK_FORMAT_R8G8B8A8_UNORM;
        ci.extent = {w, h, 1};
        ci.mipLevels = ci.arrayLayers = 1;
        ci.samples = VK_SAMPLE_COUNT_1_BIT;
        ci.tiling = VK_IMAGE_TILING_OPTIMAL;
        ci.usage = d ? VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT :
            VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT |
            VK_IMAGE_USAGE_TRANSFER_SRC_BIT | VK_IMAGE_USAGE_TRANSFER_DST_BIT;
        check(vkCreateImage(device, &ci, nullptr, &image), "vkCreateImage");
        VkMemoryRequirements req;
        vkGetImageMemoryRequirements(device, image, &req);
        VkMemoryAllocateInfo alloc{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
        alloc.allocationSize = req.size;
        alloc.memoryTypeIndex = memory_type(req.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT);
        check(vkAllocateMemory(device, &alloc, nullptr, &memory), "vkAllocateMemory(image)");
        check(vkBindImageMemory(device, image, memory, 0), "vkBindImageMemory");
        VkImageViewCreateInfo vi{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO};
        vi.image = image;
        vi.viewType = VK_IMAGE_VIEW_TYPE_2D;
        vi.format = ci.format;
        vi.subresourceRange = {d ? VK_IMAGE_ASPECT_DEPTH_BIT : VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
        check(vkCreateImageView(device, &vi, nullptr, &view), "vkCreateImageView");
    }
    ~Image() {
        if (view) vkDestroyImageView(device, view, nullptr);
        if (image) vkDestroyImage(device, image, nullptr);
        if (memory) vkFreeMemory(device, memory, nullptr);
    }
};
struct Texture {
    std::shared_ptr<Image> image;
    std::vector<uint8_t> pixels;
    unsigned min = 0x2601, mag = 0x2601, wrap_s = 0x2901, wrap_t = 0x2901;
};
struct Buffer { std::vector<uint8_t> bytes; unsigned revision = 0; };
struct Shader { unsigned kind = 0; std::string source, log; bool compiled = false; };
struct Program {
    ferripak::CompiledProgram compiled;
    std::array<std::vector<uint8_t>, 2> uniforms;
    std::vector<unsigned> units;
    VkDescriptorSetLayout descriptors{};
    VkPipelineLayout layout{};
    std::array<VkShaderModule, 2> modules{};
    std::map<std::vector<unsigned>, VkPipeline> pipelines;
    std::vector<unsigned> shaders;
    std::string log;
    bool linked = false;
    ~Program() {
        for (auto &[key, pipeline] : pipelines) vkDestroyPipeline(device, pipeline, nullptr);
        for (auto module : modules) if (module) vkDestroyShaderModule(device, module, nullptr);
        if (layout) vkDestroyPipelineLayout(device, layout, nullptr);
        if (descriptors) vkDestroyDescriptorSetLayout(device, descriptors, nullptr);
    }
};
struct Attribute {
    bool enabled = false;
    unsigned buffer = 0, size = 4, type = 0x1406, stride = 0, offset = 0;
    bool normalized = false;
    std::array<float, 4> value{0, 0, 0, 1};
};
struct Framebuffer { unsigned color = 0, depth = 0; };
struct Frame {
    static constexpr size_t CAPACITY = 32 * 1024 * 1024;
    VkCommandPool pool{};
    VkCommandBuffer commands{};
    VkDescriptorPool descriptors{};
    VkBuffer upload{};
    VkDeviceMemory memory{};
    uint8_t *mapped{};
    size_t cursor = 0;
    std::shared_ptr<Image> color, depth, presented;
    retro_vulkan_image submitted{};
    std::vector<std::shared_ptr<Image>> images;
    std::vector<std::shared_ptr<Program>> programs;
    std::vector<VkFramebuffer> targets;
    std::vector<VkSampler> samplers;
    std::map<unsigned, std::pair<unsigned, VkDeviceSize>> uploaded;
    explicit Frame(unsigned family) {
        VkCommandPoolCreateInfo pi{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO};
        pi.queueFamilyIndex = family;
        check(vkCreateCommandPool(device, &pi, nullptr, &pool), "vkCreateCommandPool");
        VkCommandBufferAllocateInfo ai{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO};
        ai.commandPool = pool;
        ai.level = VK_COMMAND_BUFFER_LEVEL_PRIMARY;
        ai.commandBufferCount = 1;
        check(vkAllocateCommandBuffers(device, &ai, &commands), "vkAllocateCommandBuffers");
        VkDescriptorPoolSize sizes[] = {{VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, 8192},
                                       {VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 16384}};
        VkDescriptorPoolCreateInfo di{VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO};
        di.maxSets = 4096;
        di.poolSizeCount = 2;
        di.pPoolSizes = sizes;
        check(vkCreateDescriptorPool(device, &di, nullptr, &descriptors), "vkCreateDescriptorPool");
        VkBufferCreateInfo bi{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO};
        bi.size = CAPACITY;
        bi.usage = VK_BUFFER_USAGE_VERTEX_BUFFER_BIT | VK_BUFFER_USAGE_INDEX_BUFFER_BIT |
                   VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT | VK_BUFFER_USAGE_TRANSFER_SRC_BIT;
        check(vkCreateBuffer(device, &bi, nullptr, &upload), "vkCreateBuffer(upload)");
        VkMemoryRequirements req;
        vkGetBufferMemoryRequirements(device, upload, &req);
        VkMemoryAllocateInfo mi{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO};
        mi.allocationSize = req.size;
        mi.memoryTypeIndex = memory_type(req.memoryTypeBits,
            VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT);
        check(vkAllocateMemory(device, &mi, nullptr, &memory), "vkAllocateMemory(upload)");
        check(vkBindBufferMemory(device, upload, memory, 0), "vkBindBufferMemory");
        check(vkMapMemory(device, memory, 0, VK_WHOLE_SIZE, 0, reinterpret_cast<void **>(&mapped)), "vkMapMemory");
    }
    void clear() {
        for (auto target : targets) vkDestroyFramebuffer(device, target, nullptr);
        for (auto sampler : samplers) vkDestroySampler(device, sampler, nullptr);
        targets.clear(); samplers.clear(); images.clear(); programs.clear(); uploaded.clear(); cursor = 0;
    }
    ~Frame() {
        clear();
        if (mapped) vkUnmapMemory(device, memory);
        if (upload) vkDestroyBuffer(device, upload, nullptr);
        if (memory) vkFreeMemory(device, memory, nullptr);
        if (descriptors) vkDestroyDescriptorPool(device, descriptors, nullptr);
        if (pool) vkDestroyCommandPool(device, pool, nullptr);
    }
    VkDeviceSize write(const void *data, size_t size, size_t alignment = 16) {
        cursor = (cursor + alignment - 1) & ~(alignment - 1);
        if (size > CAPACITY - cursor) throw std::runtime_error("Vulkan frame upload exceeds 32 MiB");
        auto offset = cursor;
        if (size) std::memcpy(mapped + cursor, data, size);
        cursor += size;
        return offset;
    }
};
struct Context {
    retro_hw_render_interface_vulkan api;
    std::map<unsigned, std::unique_ptr<Frame>> frames;
    Frame *frame = nullptr;
    std::map<unsigned, Buffer> buffers;
    std::map<unsigned, Shader> shaders;
    std::map<unsigned, std::shared_ptr<Program>> programs;
    std::map<unsigned, Texture> textures;
    std::map<unsigned, Framebuffer> framebuffers;
    std::map<unsigned, std::shared_ptr<Image>> renderbuffers;
    std::array<Attribute, 16> attributes;
    std::array<unsigned, 16> bound_textures{};
    unsigned serial = 1, array = 0, element = 0, unit = 0, framebuffer = 0, renderbuffer = 0, program = 0;
    bool depth_test = false, depth_write = true, cull = false, blend = false, pass = false, recording = false;
    unsigned depth_func = 0x0201, blend_src = 1, blend_dst = 0, blend_op = 0x8006;
    std::array<float, 4> clear_color{};
    VkViewport viewport{};
    std::array<VkRenderPass, 2> renderpasses{};
    std::shared_ptr<Image> target_color, target_depth;
    std::map<std::array<unsigned, 4>, VkSampler> sampler_cache;
    explicit Context(const retro_hw_render_interface_vulkan &interface) : api(interface) {}
    ~Context() {
        vkDeviceWaitIdle(device);
        frames.clear(); programs.clear(); textures.clear(); renderbuffers.clear();
        target_color.reset(); target_depth.reset();
        for (auto renderpass : renderpasses) if (renderpass) vkDestroyRenderPass(device, renderpass, nullptr);
    }
    void transition(const std::shared_ptr<Image> &image, VkImageLayout layout) {
        if (image->layout == layout) return;
        VkImageMemoryBarrier barrier{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER};
        barrier.oldLayout = image->layout;
        barrier.newLayout = layout;
        barrier.srcAccessMask = image->layout == VK_IMAGE_LAYOUT_UNDEFINED ? 0 :
            VK_ACCESS_MEMORY_READ_BIT | VK_ACCESS_MEMORY_WRITE_BIT;
        barrier.dstAccessMask = VK_ACCESS_MEMORY_READ_BIT | VK_ACCESS_MEMORY_WRITE_BIT;
        barrier.srcQueueFamilyIndex = barrier.dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED;
        barrier.image = image->image;
        barrier.subresourceRange = {image->depth ? VK_IMAGE_ASPECT_DEPTH_BIT : VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
        vkCmdPipelineBarrier(frame->commands, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT,
            VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, 0, 0, nullptr, 0, nullptr, 1, &barrier);
        image->layout = layout;
        frame->images.push_back(image);
    }
    void end_pass() {
        if (!pass) return;
        vkCmdEndRenderPass(frame->commands);
        pass = false;
        transition(target_color, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    }
    VkRenderPass render_pass(bool depth) {
        auto &renderpass = renderpasses[depth];
        if (renderpass) return renderpass;
        VkAttachmentDescription attachments[2]{};
        attachments[0].format = VK_FORMAT_R8G8B8A8_UNORM;
        attachments[0].samples = VK_SAMPLE_COUNT_1_BIT;
        attachments[0].loadOp = VK_ATTACHMENT_LOAD_OP_LOAD;
        attachments[0].storeOp = VK_ATTACHMENT_STORE_OP_STORE;
        attachments[0].initialLayout = attachments[0].finalLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL;
        attachments[1] = attachments[0];
        attachments[1].format = VK_FORMAT_D32_SFLOAT;
        attachments[1].initialLayout = attachments[1].finalLayout = VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL;
        VkAttachmentReference color{0, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
        VkAttachmentReference z{1, VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL};
        VkSubpassDescription subpass{};
        subpass.pipelineBindPoint = VK_PIPELINE_BIND_POINT_GRAPHICS;
        subpass.colorAttachmentCount = 1;
        subpass.pColorAttachments = &color;
        subpass.pDepthStencilAttachment = depth ? &z : nullptr;
        VkRenderPassCreateInfo ci{VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO};
        ci.attachmentCount = depth ? 2 : 1;
        ci.pAttachments = attachments;
        ci.subpassCount = 1;
        ci.pSubpasses = &subpass;
        check(vkCreateRenderPass(device, &ci, nullptr, &renderpass), "vkCreateRenderPass");
        return renderpass;
    }
    void begin_pass() {
        if (pass) return;
        if (!recording) throw std::runtime_error("Vulkan drawing outside a frame");
        if (!framebuffer) { target_color = frame->color; target_depth = frame->depth; }
        else {
            const auto &fb = framebuffers.at(framebuffer);
            target_color = textures.at(fb.color).image;
            target_depth = fb.depth ? renderbuffers.at(fb.depth) : nullptr;
        }
        if (!target_color) throw std::runtime_error("Vulkan framebuffer has no color image");
        transition(target_color, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL);
        if (target_depth) transition(target_depth, VK_IMAGE_LAYOUT_DEPTH_STENCIL_ATTACHMENT_OPTIMAL);
        VkImageView views[] = {target_color->view, target_depth ? target_depth->view : VK_NULL_HANDLE};
        VkFramebufferCreateInfo fi{VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO};
        fi.renderPass = render_pass(bool(target_depth));
        fi.attachmentCount = target_depth ? 2 : 1;
        fi.pAttachments = views;
        fi.width = target_color->width; fi.height = target_color->height; fi.layers = 1;
        VkFramebuffer fb;
        check(vkCreateFramebuffer(device, &fi, nullptr, &fb), "vkCreateFramebuffer");
        frame->targets.push_back(fb);
        VkRenderPassBeginInfo bi{VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO};
        bi.renderPass = fi.renderPass;
        bi.framebuffer = fb;
        bi.renderArea.extent = {fi.width, fi.height};
        vkCmdBeginRenderPass(frame->commands, &bi, VK_SUBPASS_CONTENTS_INLINE);
        pass = true;
    }
    VkDeviceSize upload_buffer(unsigned name) {
        auto &buffer = buffers.at(name);
        auto found = frame->uploaded.find(name);
        if (found != frame->uploaded.end() && found->second.first == buffer.revision) return found->second.second;
        auto offset = frame->write(buffer.bytes.data(), buffer.bytes.size());
        frame->uploaded[name] = {buffer.revision, offset};
        return offset;
    }
    VkSampler sampler(const Texture &texture) {
        std::array<unsigned, 4> key{texture.min, texture.mag, texture.wrap_s, texture.wrap_t};
        auto found = sampler_cache.find(key);
        if (found != sampler_cache.end()) return found->second;
        VkSamplerCreateInfo si{VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO};
        si.minFilter = texture.min == 0x2600 ? VK_FILTER_NEAREST : VK_FILTER_LINEAR;
        si.magFilter = texture.mag == 0x2600 ? VK_FILTER_NEAREST : VK_FILTER_LINEAR;
        auto wrap = [](unsigned value) {
            return value == 0x812F ? VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE :
                value == 0x8370 ? VK_SAMPLER_ADDRESS_MODE_MIRRORED_REPEAT : VK_SAMPLER_ADDRESS_MODE_REPEAT;
        };
        si.addressModeU = wrap(texture.wrap_s); si.addressModeV = wrap(texture.wrap_t);
        si.addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE;
        VkSampler result;
        check(vkCreateSampler(device, &si, nullptr, &result), "vkCreateSampler");
        frame->samplers.push_back(result);
        sampler_cache[key] = result;
        return result;
    }
    void sample(Texture &texture) {
        if (!texture.image) throw std::runtime_error("Sampling an uninitialized texture");
        if (!texture.pixels.empty()) {
            end_pass();
            transition(texture.image, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL);
            VkBufferImageCopy copy{};
            copy.bufferOffset = frame->write(texture.pixels.data(), texture.pixels.size(), 4);
            copy.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
            copy.imageExtent = {texture.image->width, texture.image->height, 1};
            vkCmdCopyBufferToImage(frame->commands, frame->upload, texture.image->image,
                VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &copy);
            texture.pixels.clear();
        }
        if (texture.image->layout != VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL) end_pass();
        transition(texture.image, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    }
    VkPipeline pipeline(Program &p, unsigned mode);
    void draw(unsigned mode, int first, int count, bool indexed, unsigned type, size_t offset);
};
std::unique_ptr<Context> context;
Context &ctx() { if (!context) throw std::runtime_error("Vulkan context is not ready"); return *context; }

VkBlendFactor blend_factor(unsigned value) {
    switch (value) {
    case 0: return VK_BLEND_FACTOR_ZERO;
    case 1: return VK_BLEND_FACTOR_ONE;
    case 0x0300: return VK_BLEND_FACTOR_SRC_COLOR;
    case 0x0301: return VK_BLEND_FACTOR_ONE_MINUS_SRC_COLOR;
    case 0x0302: return VK_BLEND_FACTOR_SRC_ALPHA;
    case 0x0303: return VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA;
    case 0x0304: return VK_BLEND_FACTOR_DST_ALPHA;
    case 0x0305: return VK_BLEND_FACTOR_ONE_MINUS_DST_ALPHA;
    case 0x0306: return VK_BLEND_FACTOR_DST_COLOR;
    case 0x0307: return VK_BLEND_FACTOR_ONE_MINUS_DST_COLOR;
    default: throw std::runtime_error("Unsupported Vulkan blend factor");
    }
}
VkPipeline Context::pipeline(Program &p, unsigned mode) {
    std::vector<unsigned> key{mode, bool(target_depth), depth_test, depth_write, depth_func, cull,
        blend, blend_src, blend_dst, blend_op};
    std::vector<VkVertexInputBindingDescription> bindings;
    std::vector<VkVertexInputAttributeDescription> inputs;
    for (auto &[name, index] : p.compiled.attributes) {
        const auto &a = attributes.at(index);
        unsigned stride = 0;
        VkFormat format = VK_FORMAT_R32G32B32A32_SFLOAT;
        if (a.enabled) {
            if (a.size < 1 || a.size > 4) throw std::runtime_error("Unsupported vertex attribute size");
            if (a.type == 0x1406) {
                VkFormat formats[] = {VK_FORMAT_R32_SFLOAT, VK_FORMAT_R32G32_SFLOAT,
                    VK_FORMAT_R32G32B32_SFLOAT, VK_FORMAT_R32G32B32A32_SFLOAT};
                format = formats[a.size - 1];
                stride = a.stride ? a.stride : a.size * 4;
            } else if (a.type == 0x1401 && a.normalized) {
                VkFormat formats[] = {VK_FORMAT_R8_UNORM, VK_FORMAT_R8G8_UNORM, VK_FORMAT_R8G8B8_UNORM, VK_FORMAT_R8G8B8A8_UNORM};
                format = formats[a.size - 1];
                stride = a.stride ? a.stride : a.size;
            } else throw std::runtime_error("Unsupported Vulkan vertex attribute format");
        }
        bindings.push_back({index, stride, VK_VERTEX_INPUT_RATE_VERTEX});
        inputs.push_back({index, index, format, 0});
        key.insert(key.end(), {index, stride, unsigned(format)});
    }
    auto found = p.pipelines.find(key);
    if (found != p.pipelines.end()) return found->second;
    VkPipelineVertexInputStateCreateInfo vi{VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO};
    vi.vertexBindingDescriptionCount = bindings.size(); vi.pVertexBindingDescriptions = bindings.data();
    vi.vertexAttributeDescriptionCount = inputs.size(); vi.pVertexAttributeDescriptions = inputs.data();
    VkPipelineInputAssemblyStateCreateInfo ia{VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO};
    switch (mode) {
    case 0: ia.topology = VK_PRIMITIVE_TOPOLOGY_POINT_LIST; break;
    case 1: ia.topology = VK_PRIMITIVE_TOPOLOGY_LINE_LIST; break;
    case 3: ia.topology = VK_PRIMITIVE_TOPOLOGY_LINE_STRIP; break;
    case 4: ia.topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST; break;
    case 5: ia.topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_STRIP; break;
    default: throw std::runtime_error("Unsupported Vulkan primitive mode");
    }
    VkPipelineViewportStateCreateInfo vp{VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO};
    vp.viewportCount = vp.scissorCount = 1;
    VkPipelineRasterizationStateCreateInfo rs{VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO};
    rs.polygonMode = VK_POLYGON_MODE_FILL; rs.lineWidth = 1;
    rs.cullMode = cull ? VK_CULL_MODE_BACK_BIT : VK_CULL_MODE_NONE;
    rs.frontFace = VK_FRONT_FACE_CLOCKWISE;
    VkPipelineMultisampleStateCreateInfo ms{VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO};
    ms.rasterizationSamples = VK_SAMPLE_COUNT_1_BIT;
    VkPipelineDepthStencilStateCreateInfo ds{VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO};
    ds.depthTestEnable = depth_test; ds.depthWriteEnable = depth_write;
    if (depth_func < 0x0200 || depth_func > 0x0207) throw std::runtime_error("Unsupported depth comparison");
    ds.depthCompareOp = static_cast<VkCompareOp>(depth_func - 0x0200);
    VkPipelineColorBlendAttachmentState color{};
    color.blendEnable = blend; color.colorWriteMask = 15;
    color.srcColorBlendFactor = color.srcAlphaBlendFactor = blend_factor(blend_src);
    color.dstColorBlendFactor = color.dstAlphaBlendFactor = blend_factor(blend_dst);
    color.colorBlendOp = color.alphaBlendOp = blend_op == 0x800A ? VK_BLEND_OP_SUBTRACT :
        blend_op == 0x800B ? VK_BLEND_OP_REVERSE_SUBTRACT : VK_BLEND_OP_ADD;
    VkPipelineColorBlendStateCreateInfo cb{VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO};
    cb.attachmentCount = 1; cb.pAttachments = &color;
    VkDynamicState dynamic[] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR};
    VkPipelineDynamicStateCreateInfo dy{VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO};
    dy.dynamicStateCount = 2; dy.pDynamicStates = dynamic;
    VkPipelineShaderStageCreateInfo stages[2]{};
    for (unsigned i = 0; i < 2; i++) {
        stages[i].sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO;
        stages[i].stage = i ? VK_SHADER_STAGE_FRAGMENT_BIT : VK_SHADER_STAGE_VERTEX_BIT;
        stages[i].module = p.modules[i]; stages[i].pName = "main";
    }
    VkGraphicsPipelineCreateInfo ci{VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO};
    ci.stageCount = 2; ci.pStages = stages; ci.pVertexInputState = &vi;
    ci.pInputAssemblyState = &ia; ci.pViewportState = &vp; ci.pRasterizationState = &rs;
    ci.pMultisampleState = &ms; ci.pDepthStencilState = &ds; ci.pColorBlendState = &cb;
    ci.pDynamicState = &dy; ci.layout = p.layout; ci.renderPass = render_pass(bool(target_depth));
    VkPipeline result;
    check(vkCreateGraphicsPipelines(device, VK_NULL_HANDLE, 1, &ci, nullptr, &result), "vkCreateGraphicsPipelines");
    p.pipelines.emplace(std::move(key), result);
    return result;
}
void Context::draw(unsigned mode, int first, int count, bool indexed, unsigned type, size_t offset) {
    if (count < 0 || first < 0) throw std::runtime_error("Negative draw range");
    if (!count || (mode == 4 && count < 3)) return;
    auto p = programs.at(program);
    if (!p->linked) throw std::runtime_error("Drawing with an unlinked program");
    std::vector<VkDescriptorImageInfo> images;
    for (unsigned i = 0; i < p->compiled.samplers.size(); i++) {
        auto unit = p->units[i];
        if (unit >= bound_textures.size()) throw std::runtime_error("Sampler unit is out of range");
        auto bound = textures.find(bound_textures[unit]);
        if (bound == textures.end())
            throw std::runtime_error("Vulkan sampler " + p->compiled.samplers[i].name +
                                     " has no texture on unit " + std::to_string(unit));
        auto &texture = bound->second;
        sample(texture);
        images.push_back({sampler(texture), texture.image->view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL});
        frame->images.push_back(texture.image);
    }
    begin_pass();
    auto native_pipeline = pipeline(*p, mode);
    VkDescriptorSetAllocateInfo ai{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO};
    ai.descriptorPool = frame->descriptors; ai.descriptorSetCount = 1; ai.pSetLayouts = &p->descriptors;
    VkDescriptorSet set;
    check(vkAllocateDescriptorSets(device, &ai, &set), "vkAllocateDescriptorSets");
    std::array<VkDescriptorBufferInfo, 2> buffers_info;
    std::vector<VkWriteDescriptorSet> writes;
    for (unsigned i = 0; i < 2; i++) {
        auto &bytes = p->uniforms[i];
        buffers_info[i] = {frame->upload, frame->write(bytes.data(), bytes.size(),
            std::max<VkDeviceSize>(16, properties.limits.minUniformBufferOffsetAlignment)), bytes.size()};
        VkWriteDescriptorSet write{VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET};
        write.dstSet = set; write.dstBinding = i; write.descriptorCount = 1;
        write.descriptorType = VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER; write.pBufferInfo = &buffers_info[i];
        writes.push_back(write);
    }
    for (unsigned i = 0; i < images.size(); i++) {
        VkWriteDescriptorSet write{VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET};
        write.dstSet = set; write.dstBinding = p->compiled.samplers[i].binding;
        write.descriptorCount = 1; write.descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER;
        write.pImageInfo = &images[i]; writes.push_back(write);
    }
    vkUpdateDescriptorSets(device, writes.size(), writes.data(), 0, nullptr);
    vkCmdBindPipeline(frame->commands, VK_PIPELINE_BIND_POINT_GRAPHICS, native_pipeline);
    vkCmdSetViewport(frame->commands, 0, 1, &viewport);
    VkRect2D scissor{{0, 0}, {target_color->width, target_color->height}};
    vkCmdSetScissor(frame->commands, 0, 1, &scissor);
    vkCmdBindDescriptorSets(frame->commands, VK_PIPELINE_BIND_POINT_GRAPHICS, p->layout, 0, 1, &set, 0, nullptr);
    for (auto &[name, index] : p->compiled.attributes) {
        auto &a = attributes.at(index);
        auto position = a.enabled ? upload_buffer(a.buffer) + a.offset : frame->write(a.value.data(), sizeof(a.value));
        vkCmdBindVertexBuffers(frame->commands, index, 1, &frame->upload, &position);
    }
    if (indexed) {
        VkIndexType index_type = type == 0x1403 ? VK_INDEX_TYPE_UINT16 : VK_INDEX_TYPE_UINT32;
        if (type != 0x1403 && type != 0x1405) throw std::runtime_error("Unsupported index format");
        if (offset + size_t(count) * (type == 0x1403 ? 2 : 4) > buffers.at(element).bytes.size())
            throw std::runtime_error("Index draw exceeds its buffer");
        vkCmdBindIndexBuffer(frame->commands, frame->upload, upload_buffer(element) + offset, index_type);
        vkCmdDrawIndexed(frame->commands, count, 1, 0, 0, 0);
    } else vkCmdDraw(frame->commands, count, 1, first, 0);
    frame->programs.push_back(p);
}

void set_uniform(int location, unsigned components, int count, const void *data, bool matrix = false) {
    if (location < 0) return;
    auto &c = ctx();
    auto &p = *c.programs.at(c.program);
    auto &uniform = p.compiled.uniforms.at(location);
    if (uniform.sampler >= 0) {
        p.units.at(uniform.sampler) = *static_cast<const unsigned *>(data);
        return;
    }
    for (const auto &member : uniform.members) {
        if (count < 0 || unsigned(count) > member.count || components != member.components ||
            (matrix ? member.columns != 4 : member.columns != 1))
            throw std::runtime_error("Uniform data does not match " + uniform.name);
        auto *source = static_cast<const uint8_t *>(data);
        for (int i = 0; i < count; i++) for (unsigned col = 0; col < member.columns; col++) {
            auto offset = member.offset + i * member.array_stride + col * member.matrix_stride;
            std::memcpy(p.uniforms[member.stage].data() + offset,
                source + (i * member.columns + col) * components * 4, components * 4);
        }
    }
}

#define VOID(name, args, ...) void name args { command([&] { __VA_ARGS__; }); }
VOID(glBindFramebuffer, (unsigned, unsigned name), ctx().end_pass(); ctx().framebuffer = name)
VOID(glViewport, (int x, int y, int w, int h),
    if (w < 0 || h < 0) throw std::runtime_error("Negative viewport");
    ctx().viewport = {float(x), float(y), float(w), float(h), 0, 1})
VOID(glClearColor, (float r, float g, float b, float a), ctx().clear_color = {r, g, b, a})
VOID(glClear, (unsigned bits),
    auto &c = ctx(); c.begin_pass();
    std::vector<VkClearAttachment> clears;
    if (bits & 0x4000) {
        VkClearAttachment color{}; color.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT;
        std::copy(c.clear_color.begin(), c.clear_color.end(), color.clearValue.color.float32); clears.push_back(color);
    }
    if ((bits & 0x0100) && c.depth_write && c.target_depth) {
        VkClearAttachment depth{}; depth.aspectMask = VK_IMAGE_ASPECT_DEPTH_BIT;
        depth.clearValue.depthStencil.depth = 1; clears.push_back(depth);
    }
    VkClearRect rect{{{0, 0}, {c.target_color->width, c.target_color->height}}, 0, 1};
    if (!clears.empty()) vkCmdClearAttachments(c.frame->commands, clears.size(), clears.data(), 1, &rect))
const unsigned char *glGetString(unsigned name) {
    return reinterpret_cast<const unsigned char *>(name == 0x1F02 ? "Ferripak GLES2 compatibility over Vulkan" : properties.deviceName);
}
VOID(glGetIntegerv, (unsigned name, int *out), *out = name == 0x8869 ? 16 : name == 0x8B4D ? 16 : 0)
VOID(glEnable, (unsigned cap),
    if (cap == 0x0B71) ctx().depth_test = true;
    else if (cap == 0x0BE2) ctx().blend = true; else if (cap == 0x0B44) ctx().cull = true)
VOID(glDisable, (unsigned cap),
    if (cap == 0x0B71) ctx().depth_test = false;
    else if (cap == 0x0BE2) ctx().blend = false; else if (cap == 0x0B44) ctx().cull = false)
VOID(glDepthMask, (unsigned char on), ctx().depth_write = on)
VOID(glColorMask, (unsigned char r, unsigned char g, unsigned char b, unsigned char a),
    if (!(r && g && b && a)) throw std::runtime_error("Partial color masks are unsupported"))
VOID(glGenBuffers, (int count, unsigned *names), for (int i = 0; i < count; i++) { names[i] = ctx().serial++; ctx().buffers[names[i]] = {}; })
VOID(glBindBuffer, (unsigned target, unsigned name), (target == 0x8892 ? ctx().array : ctx().element) = name)
VOID(glBufferData, (unsigned target, intptr_t size, const void *data, unsigned),
    auto &buffer = ctx().buffers.at(target == 0x8892 ? ctx().array : ctx().element);
    buffer.bytes.resize(size); if (size) std::memcpy(buffer.bytes.data(), data, size); buffer.revision++)
VOID(glBufferSubData, (unsigned target, intptr_t offset, intptr_t size, const void *data),
    auto &buffer = ctx().buffers.at(target == 0x8892 ? ctx().array : ctx().element);
    if (offset < 0 || size < 0 || size_t(offset + size) > buffer.bytes.size()) throw std::runtime_error("Buffer update exceeds its storage");
    std::memcpy(buffer.bytes.data() + offset, data, size); buffer.revision++)
VOID(glDeleteBuffers, (int count, const unsigned *names), for (int i = 0; i < count; i++) ctx().buffers.erase(names[i]))
unsigned glCreateShader(unsigned kind) { return guarded([&] { auto name = ctx().serial++; ctx().shaders[name].kind = kind; return name; }); }
VOID(glShaderSource, (unsigned name, int count, const char *const *sources, const int *lengths),
    auto &shader = ctx().shaders.at(name); shader.source.clear();
    for (int i = 0; i < count; i++) shader.source.append(sources[i], lengths && lengths[i] >= 0 ? lengths[i] : std::strlen(sources[i])))
void glCompileShader(unsigned name) {
    auto &shader = ctx().shaders.at(name);
    try { ferripak::validate_shader(shader.kind == 0x8B31, shader.source); shader.compiled = true; }
    catch (const std::exception &failure) { shader.log = failure.what(); shader.compiled = false; }
}
VOID(glGetShaderiv, (unsigned name, unsigned, int *status), *status = ctx().shaders.at(name).compiled)
void copy_log(const std::string &log, int size, int *length, char *out) {
    *length = std::min<size_t>(log.size(), std::max(0, size - 1));
    std::memcpy(out, log.data(), *length); if (size) out[*length] = 0;
}
VOID(glGetShaderInfoLog, (unsigned name, int size, int *length, char *out), copy_log(ctx().shaders.at(name).log, size, length, out))
VOID(glDeleteShader, (unsigned name), ctx().shaders.erase(name))
unsigned glCreateProgram() { return guarded([] { auto name = ctx().serial++; ctx().programs[name] = std::make_shared<Program>(); return name; }); }
VOID(glAttachShader, (unsigned program, unsigned shader), ctx().programs.at(program)->shaders.push_back(shader))
void glLinkProgram(unsigned name) {
    auto &p = *ctx().programs.at(name);
    try {
        std::string vertex, fragment;
        for (auto id : p.shaders) {
            auto &shader = ctx().shaders.at(id);
            (shader.kind == 0x8B31 ? vertex : fragment) = shader.source;
        }
        p.compiled = ferripak::compile_program(vertex, fragment);
        std::vector<VkDescriptorSetLayoutBinding> bindings;
        for (unsigned i = 0; i < 2; i++) {
            p.uniforms[i].resize(std::max(16u, p.compiled.uniform_size[i]));
            bindings.push_back({i, VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, 1, VK_SHADER_STAGE_ALL_GRAPHICS, nullptr});
            VkShaderModuleCreateInfo si{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO};
            si.codeSize = p.compiled.code[i].size() * 4; si.pCode = p.compiled.code[i].data();
            check(vkCreateShaderModule(device, &si, nullptr, &p.modules[i]), "vkCreateShaderModule");
        }
        for (auto &sampler : p.compiled.samplers)
            bindings.push_back({sampler.binding, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_ALL_GRAPHICS, nullptr});
        p.units.resize(p.compiled.samplers.size());
        VkDescriptorSetLayoutCreateInfo di{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO};
        di.bindingCount = bindings.size(); di.pBindings = bindings.data();
        check(vkCreateDescriptorSetLayout(device, &di, nullptr, &p.descriptors), "vkCreateDescriptorSetLayout");
        VkPipelineLayoutCreateInfo li{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO};
        li.setLayoutCount = 1; li.pSetLayouts = &p.descriptors;
        check(vkCreatePipelineLayout(device, &li, nullptr, &p.layout), "vkCreatePipelineLayout");
        p.linked = true;
    } catch (const std::exception &failure) { p.log = failure.what(); p.linked = false; }
}
VOID(glGetProgramiv, (unsigned name, unsigned, int *status), *status = ctx().programs.at(name)->linked)
VOID(glGetProgramInfoLog, (unsigned name, int size, int *length, char *out), copy_log(ctx().programs.at(name)->log, size, length, out))
VOID(glUseProgram, (unsigned name), ctx().program = name)
VOID(glDeleteProgram, (unsigned name), ctx().programs.erase(name))
int glGetAttribLocation(unsigned name, const char *attribute) { return guarded([&] {
    auto &attributes = ctx().programs.at(name)->compiled.attributes;
    auto found = attributes.find(attribute); return found == attributes.end() ? -1 : int(found->second);
}); }
int glGetUniformLocation(unsigned name, const char *uniform) { return guarded([&] {
    auto &uniforms = ctx().programs.at(name)->compiled.uniforms;
    std::string key(uniform);
    if (key.size() > 3 && key.substr(key.size() - 3) == "[0]") key.resize(key.size() - 3);
    for (unsigned i = 0; i < uniforms.size(); i++) if (uniforms[i].name == key) return int(i);
    return -1;
}); }
VOID(glEnableVertexAttribArray, (unsigned index), ctx().attributes.at(index).enabled = true)
VOID(glDisableVertexAttribArray, (unsigned index), ctx().attributes.at(index).enabled = false)
VOID(glVertexAttribPointer, (unsigned index, int size, unsigned type, unsigned char normalized, int stride, const void *offset),
    auto &a = ctx().attributes.at(index); a.buffer = ctx().array; a.size = size; a.type = type;
    a.normalized = normalized; a.stride = stride; a.offset = reinterpret_cast<uintptr_t>(offset))
VOID(glVertexAttrib4f, (unsigned index, float x, float y, float z, float w), ctx().attributes.at(index).value = {x, y, z, w})
VOID(glUniform1f, (int location, float x), set_uniform(location, 1, 1, &x))
VOID(glUniform3f, (int location, float x, float y, float z), float data[]{x, y, z}; set_uniform(location, 3, 1, data))
VOID(glUniform4f, (int location, float x, float y, float z, float w), float data[]{x, y, z, w}; set_uniform(location, 4, 1, data))
VOID(glUniformMatrix4fv, (int location, int count, unsigned char, const float *data), set_uniform(location, 4, count, data, true))
#define UNIFORM(n, suffix, type) VOID(glUniform##n##suffix, (int location, int count, const type *data), set_uniform(location, n, count, data))
UNIFORM(1, fv, float) UNIFORM(2, fv, float) UNIFORM(3, fv, float) UNIFORM(4, fv, float)
UNIFORM(1, iv, int) UNIFORM(2, iv, int) UNIFORM(3, iv, int) UNIFORM(4, iv, int)
VOID(glDrawArrays, (unsigned mode, int first, int count), ctx().draw(mode, first, count, false, 0, 0))
VOID(glDrawElements, (unsigned mode, int count, unsigned type, const void *offset),
    ctx().draw(mode, 0, count, true, type, reinterpret_cast<uintptr_t>(offset)))
VOID(glActiveTexture, (unsigned unit), ctx().unit = unit - 0x84C0)
VOID(glBindTexture, (unsigned, unsigned name), ctx().bound_textures.at(ctx().unit) = name)
VOID(glGenTextures, (int count, unsigned *names), for (int i = 0; i < count; i++) { names[i] = ctx().serial++; ctx().textures[names[i]] = {}; })
VOID(glDeleteTextures, (int count, const unsigned *names), for (int i = 0; i < count; i++) ctx().textures.erase(names[i]))
VOID(glPixelStorei, (unsigned, int), )
VOID(glTexImage2D, (unsigned, int level, int, int w, int h, int, unsigned format, unsigned type, const void *data),
    if (level != 0) throw std::runtime_error("Vulkan texture mip levels are unsupported");
    auto &texture = ctx().textures.at(ctx().bound_textures.at(ctx().unit));
    texture.image = std::make_shared<Image>(w, h); texture.pixels.clear();
    if (data) {
        texture.pixels.resize(size_t(w) * h * 4);
        auto *source = static_cast<const uint8_t *>(data);
        for (size_t i = 0; i < size_t(w) * h; i++) {
            auto *out = texture.pixels.data() + 4 * i;
            if (type == 0x1401) {
                if (format == 0x1908) std::memcpy(out, source + 4 * i, 4);
                else if (format == 0x1907) { std::memcpy(out, source + 3 * i, 3); out[3] = 255; }
                else if (format == 0x190A) { out[0] = out[1] = out[2] = source[2 * i]; out[3] = source[2 * i + 1]; }
                else { out[0] = out[1] = out[2] = format == 0x1906 ? 255 : source[i]; out[3] = format == 0x1906 ? source[i] : 255; }
            } else {
                uint16_t pixel; std::memcpy(&pixel, source + 2 * i, 2);
                if (type == 0x8363) { out[0] = ((pixel >> 11) & 31) * 255 / 31; out[1] = ((pixel >> 5) & 63) * 255 / 63; out[2] = (pixel & 31) * 255 / 31; out[3] = 255; }
                else if (type == 0x8033) for (unsigned j = 0; j < 4; j++) out[j] = ((pixel >> (12 - 4 * j)) & 15) * 17;
                else { out[0] = ((pixel >> 11) & 31) * 255 / 31; out[1] = ((pixel >> 6) & 31) * 255 / 31; out[2] = ((pixel >> 1) & 31) * 255 / 31; out[3] = pixel & 1 ? 255 : 0; }
            }
        }
    })
VOID(glTexParameteri, (unsigned, unsigned name, int value),
    auto &texture = ctx().textures.at(ctx().bound_textures.at(ctx().unit));
    if (name == 0x2801) texture.min = value; else if (name == 0x2800) texture.mag = value;
    else if (name == 0x2802) texture.wrap_s = value; else if (name == 0x2803) texture.wrap_t = value;
    else throw std::runtime_error("Unsupported texture parameter"))
VOID(glDepthFunc, (unsigned function), ctx().depth_func = function)
VOID(glBlendFunc, (unsigned source, unsigned destination), ctx().blend_src = source; ctx().blend_dst = destination)
VOID(glBlendEquation, (unsigned mode), ctx().blend_op = mode)
VOID(glGenFramebuffers, (int count, unsigned *names), for (int i = 0; i < count; i++) { names[i] = ctx().serial++; ctx().framebuffers[names[i]] = {}; })
VOID(glDeleteFramebuffers, (int count, const unsigned *names), for (int i = 0; i < count; i++) ctx().framebuffers.erase(names[i]))
VOID(glFramebufferTexture2D, (unsigned, unsigned, unsigned, unsigned texture, int),
    ctx().end_pass(); ctx().framebuffers.at(ctx().framebuffer).color = texture)
unsigned glCheckFramebufferStatus(unsigned) { return guarded([] {
    if (!ctx().framebuffer) return 0x8CD5u;
    const auto &fb = ctx().framebuffers.at(ctx().framebuffer);
    return fb.color && ctx().textures.at(fb.color).image ? 0x8CD5u : 0x8CD7u;
}); }
VOID(glGenRenderbuffers, (int count, unsigned *names), for (int i = 0; i < count; i++) { names[i] = ctx().serial++; ctx().renderbuffers[names[i]] = nullptr; })
VOID(glDeleteRenderbuffers, (int count, const unsigned *names), for (int i = 0; i < count; i++) ctx().renderbuffers.erase(names[i]))
VOID(glBindRenderbuffer, (unsigned, unsigned name), ctx().renderbuffer = name)
VOID(glRenderbufferStorage, (unsigned, unsigned format, int w, int h),
    if (format != 0x81A5 && format != 0x81A6 && format != 0x8CAC) throw std::runtime_error("Unsupported renderbuffer format");
    ctx().renderbuffers.at(ctx().renderbuffer) = std::make_shared<Image>(w, h, true))
VOID(glFramebufferRenderbuffer, (unsigned, unsigned, unsigned, unsigned renderbuffer),
    ctx().end_pass(); ctx().framebuffers.at(ctx().framebuffer).depth = renderbuffer)
#undef VOID
}

extern "C" bool ferripak_vk_open(const void *interface) {
    return guarded([&] {
        const auto &api = *static_cast<const retro_hw_render_interface_vulkan *>(interface);
        if (api.interface_type != RETRO_HW_RENDER_INTERFACE_VULKAN || api.interface_version < 5)
            throw std::runtime_error("Ferripak requires libretro Vulkan interface version 5");
        device = api.device;
#define LOAD(name) vk##name = reinterpret_cast<PFN_vk##name>(api.get_device_proc_addr(device, "vk" #name)); \
        if (!vk##name) throw std::runtime_error("Vulkan lacks vk" #name);
        DEVICE_FUNCTIONS(LOAD)
#undef LOAD
        auto memory = reinterpret_cast<PFN_vkGetPhysicalDeviceMemoryProperties>(api.get_instance_proc_addr(api.instance, "vkGetPhysicalDeviceMemoryProperties"));
        auto info = reinterpret_cast<PFN_vkGetPhysicalDeviceProperties>(api.get_instance_proc_addr(api.instance, "vkGetPhysicalDeviceProperties"));
        memory(api.gpu, &memory_properties); info(api.gpu, &properties);
        context = std::make_unique<Context>(api);
        return true;
    });
}
extern "C" void ferripak_vk_close() { command([] { context.reset(); }); }
extern "C" bool ferripak_vk_begin(unsigned width, unsigned height) {
    return guarded([&] {
        auto &c = ctx();
        c.api.wait_sync_index(c.api.handle);
        auto index = c.api.get_sync_index(c.api.handle);
        auto &slot = c.frames[index];
        if (!slot) slot = std::make_unique<Frame>(c.api.queue_index);
        c.frame = slot.get(); c.frame->clear(); c.sampler_cache.clear();
        check(vkResetCommandPool(device, c.frame->pool, 0), "vkResetCommandPool");
        check(vkResetDescriptorPool(device, c.frame->descriptors, 0), "vkResetDescriptorPool");
        if (!c.frame->color || c.frame->color->width != width || c.frame->color->height != height) {
            c.frame->color = std::make_shared<Image>(width, height);
            c.frame->depth = std::make_shared<Image>(width, height, true);
            c.frame->presented = std::make_shared<Image>(width, height);
        }
        VkCommandBufferBeginInfo begin{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
        begin.flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT;
        check(vkBeginCommandBuffer(c.frame->commands, &begin), "vkBeginCommandBuffer");
        c.recording = true; c.pass = false;
        return true;
    });
}
extern "C" bool ferripak_vk_finish() {
    return guarded([] {
        auto &c = ctx(); c.end_pass();
        // Vulkan frontends expect top-left images; keep game render textures in GL orientation.
        c.transition(c.frame->color, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL);
        c.transition(c.frame->presented, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL);
        VkImageBlit flip{};
        flip.srcSubresource = flip.dstSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1};
        auto width = static_cast<int>(c.frame->color->width);
        auto height = static_cast<int>(c.frame->color->height);
        flip.srcOffsets[0] = {0, height, 0};
        flip.srcOffsets[1] = {width, 0, 1};
        flip.dstOffsets[1] = {width, height, 1};
        vkCmdBlitImage(c.frame->commands, c.frame->color->image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
            c.frame->presented->image, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &flip, VK_FILTER_NEAREST);
        c.transition(c.frame->presented, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
        check(vkEndCommandBuffer(c.frame->commands), "vkEndCommandBuffer");
        c.recording = false;
        c.frame->submitted.image_view = c.frame->presented->view;
        c.frame->submitted.image_layout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL;
        auto &ci = c.frame->submitted.create_info;
        ci = {VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO};
        ci.image = c.frame->presented->image; ci.viewType = VK_IMAGE_VIEW_TYPE_2D;
        ci.format = VK_FORMAT_R8G8B8A8_UNORM; ci.subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1};
        c.api.set_command_buffers(c.api.handle, 1, &c.frame->commands);
        c.api.set_image(c.api.handle, &c.frame->submitted, 0, nullptr, VK_QUEUE_FAMILY_IGNORED);
        return true;
    });
}
extern "C" const char *ferripak_vk_error() { return error.empty() ? nullptr : error.c_str(); }
extern "C" void ferripak_vk_clear_error() { error.clear(); }
extern "C" const void *ferripak_vk_proc(const char *name) {
#define PROC(fn) if (std::strcmp(name, #fn) == 0) return reinterpret_cast<const void *>(&fn);
    PROC(glBindFramebuffer) PROC(glViewport) PROC(glClearColor) PROC(glClear) PROC(glGetString)
    PROC(glGetIntegerv) PROC(glEnable) PROC(glDisable) PROC(glDepthMask) PROC(glColorMask)
    PROC(glGenBuffers) PROC(glBindBuffer) PROC(glBufferData) PROC(glDeleteBuffers)
    PROC(glCreateShader) PROC(glShaderSource) PROC(glCompileShader) PROC(glGetShaderiv)
    PROC(glGetShaderInfoLog) PROC(glDeleteShader) PROC(glCreateProgram) PROC(glAttachShader)
    PROC(glLinkProgram) PROC(glGetProgramiv) PROC(glGetProgramInfoLog) PROC(glUseProgram)
    PROC(glDeleteProgram) PROC(glGetAttribLocation) PROC(glGetUniformLocation)
    PROC(glEnableVertexAttribArray) PROC(glDisableVertexAttribArray) PROC(glVertexAttribPointer)
    PROC(glUniform1f) PROC(glUniform3f) PROC(glUniform4f) PROC(glUniformMatrix4fv)
    PROC(glDrawArrays) PROC(glDrawElements) PROC(glActiveTexture) PROC(glBindTexture)
    PROC(glGenTextures) PROC(glDeleteTextures) PROC(glPixelStorei) PROC(glTexImage2D)
    PROC(glTexParameteri) PROC(glBufferSubData) PROC(glUniform1fv) PROC(glUniform2fv)
    PROC(glUniform3fv) PROC(glUniform4fv) PROC(glUniform1iv) PROC(glUniform2iv)
    PROC(glUniform3iv) PROC(glUniform4iv) PROC(glVertexAttrib4f) PROC(glDepthFunc)
    PROC(glBlendFunc) PROC(glBlendEquation) PROC(glGenFramebuffers) PROC(glDeleteFramebuffers)
    PROC(glFramebufferTexture2D) PROC(glCheckFramebufferStatus) PROC(glGenRenderbuffers)
    PROC(glDeleteRenderbuffers) PROC(glBindRenderbuffer) PROC(glRenderbufferStorage) PROC(glFramebufferRenderbuffer)
#undef PROC
    return nullptr;
}
