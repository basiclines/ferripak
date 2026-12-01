#include "shader.hpp"
#include <glslang/Public/ShaderLang.h>
#include <glslang/Public/ResourceLimits.h>
#include <glslang/MachineIndependent/localintermediate.h>
#include <glslang/SPIRV/GlslangToSpv.h>
#include <spirv_cross/spirv_glsl.hpp>
#include <memory>
#include <mutex>
#include <stdexcept>

namespace ferripak {
namespace {
void initialize() {
    static std::once_flag once;
    std::call_once(once, [] {
        if (!glslang::InitializeProcess()) throw std::runtime_error("glslang initialization failed");
    });
}
std::unique_ptr<glslang::TShader> parse(unsigned stage, const std::string &source, bool vulkan) {
    auto shader = std::make_unique<glslang::TShader>(stage ? EShLangFragment : EShLangVertex);
    const char *text = source.c_str();
    shader->setStrings(&text, 1);
    shader->setAutoMapBindings(true);
    shader->setAutoMapLocations(true);
    EShMessages messages = EShMsgDefault;
    if (vulkan) {
        shader->setEnvInput(glslang::EShSourceGlsl, stage ? EShLangFragment : EShLangVertex,
                            glslang::EShClientVulkan, 100);
        shader->setEnvClient(glslang::EShClientVulkan, glslang::EShTargetVulkan_1_0);
        shader->setEnvTarget(glslang::EShTargetSpv, glslang::EShTargetSpv_1_0);
        shader->setEnvInputVulkanRulesRelaxed();
        shader->setGlobalUniformBlockName(stage ? "FerripakFragmentUniforms" : "FerripakVertexUniforms");
        shader->setGlobalUniformSet(0);
        shader->setGlobalUniformBinding(stage);
        messages = static_cast<EShMessages>(EShMsgSpvRules | EShMsgVulkanRules);
    }
    if (!shader->parse(GetDefaultResources(), vulkan ? 450 : 100, false, messages))
        throw std::runtime_error(shader->getInfoLog());
    return shader;
}
std::vector<uint32_t> spirv(glslang::TIntermediate &intermediate, bool vulkan) {
    if (!vulkan) {
        glslang::SpvVersion target;
        target.spv = glslang::EShTargetSpv_1_0;
        target.openGl = 450;
        intermediate.setSpv(target);
    }
    std::vector<uint32_t> words;
    glslang::SpvOptions options;
    options.disableOptimizer = true;
    glslang::GlslangToSpv(intermediate, words, &options);
    return words;
}
void link(glslang::TProgram &program) {
    if (!program.link(EShMsgDefault) || !program.mapIO())
        throw std::runtime_error(program.getInfoLog());
}
Uniform &uniform(CompiledProgram &out, const std::string &name) {
    for (auto &item : out.uniforms) if (item.name == name) return item;
    out.uniforms.push_back({name, {}, -1});
    return out.uniforms.back();
}
}

void validate_shader(bool vertex, const std::string &source) {
    initialize();
    parse(vertex ? 0 : 1, source, false);
}

CompiledProgram compile_program(const std::string &vertex, const std::string &fragment) {
    initialize();
    CompiledProgram out;
    auto vs = parse(0, vertex, false), fs = parse(1, fragment, false);
    glslang::TProgram legacy;
    legacy.addShader(vs.get());
    legacy.addShader(fs.get());
    link(legacy);
    std::array<std::string, 2> translated;
    std::map<std::string, unsigned> varying_locations;
    for (unsigned stage = 0; stage < 2; stage++) {
        auto language = stage ? EShLangFragment : EShLangVertex;
        spirv_cross::CompilerGLSL cross(spirv(*legacy.getIntermediate(language), false));
        auto active = cross.get_active_interface_variables();
        cross.set_enabled_interface_variables(active);
        auto resources = cross.get_shader_resources(active);
        if (!stage) {
            for (const auto &output : resources.stage_outputs)
                varying_locations[output.name] = cross.get_decoration(output.id, spv::DecorationLocation);
        } else {
            // Legacy GLSL links varyings by name, including when some vertex outputs are unused.
            for (const auto &input : resources.stage_inputs) {
                auto output = varying_locations.find(input.name);
                if (output == varying_locations.end())
                    throw std::runtime_error("No vertex output for fragment varying " + input.name);
                cross.set_decoration(input.id, spv::DecorationLocation, output->second);
            }
        }
        if (!stage) for (const auto &input : resources.stage_inputs)
            out.attributes[input.name] = cross.get_decoration(input.id, spv::DecorationLocation);
        for (const auto &sample : resources.sampled_images) {
            unsigned binding = 2;
            bool found = false;
            for (const auto &sampler : out.samplers) if (sampler.name == sample.name) {
                binding = sampler.binding;
                found = true;
            }
            if (!found) {
                binding = 2 + out.samplers.size();
                out.samplers.push_back({sample.name, binding});
                uniform(out, sample.name).sampler = out.samplers.size() - 1;
            }
            cross.set_decoration(sample.id, spv::DecorationBinding, binding);
        }
        auto options = cross.get_common_options();
        options.version = 450;
        options.es = false;
        cross.set_common_options(options);
        // Wrap the generated entry point to map GL's -w..w depth range to Vulkan's 0..w.
        if (!stage) cross.add_header_line("#define main ferripak_vertex");
        translated[stage] = cross.compile();
        if (!stage) translated[stage] +=
            "\n#undef main\nvoid main() { ferripak_vertex(); gl_Position.z = "
            "(gl_Position.z + gl_Position.w) * 0.5; }\n";
    }
    auto vkvs = parse(0, translated[0], true), vkfs = parse(1, translated[1], true);
    glslang::TProgram vulkan;
    vulkan.addShader(vkvs.get());
    vulkan.addShader(vkfs.get());
    link(vulkan);
    for (unsigned stage = 0; stage < 2; stage++) {
        out.code[stage] = spirv(*vulkan.getIntermediate(stage ? EShLangFragment : EShLangVertex), true);
        spirv_cross::Compiler cross(out.code[stage]);
        for (const auto &block : cross.get_shader_resources().uniform_buffers) {
            const auto &type = cross.get_type(block.base_type_id);
            out.uniform_size[stage] = cross.get_declared_struct_size(type);
            for (unsigned i = 0; i < type.member_types.size(); i++) {
                const auto &member = cross.get_type(type.member_types[i]);
                unsigned count = member.array.empty() ? 1 : member.array[0];
                uniform(out, cross.get_member_name(block.base_type_id, i)).members.push_back({
                    stage, cross.type_struct_member_offset(type, i), member.columns, member.vecsize, count,
                    member.array.empty() ? 0 : cross.type_struct_member_array_stride(type, i),
                    member.columns == 1 ? 0 : cross.type_struct_member_matrix_stride(type, i),
                });
            }
        }
    }
    return out;
}
}
