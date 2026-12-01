#pragma once
#include <array>
#include <cstdint>
#include <map>
#include <string>
#include <vector>

namespace ferripak {
struct Member {
    unsigned stage, offset, columns, components, count, array_stride, matrix_stride;
};
struct Uniform {
    std::string name;
    std::vector<Member> members;
    int sampler = -1;
};
struct Sampler {
    std::string name;
    unsigned binding;
};
struct CompiledProgram {
    std::array<std::vector<uint32_t>, 2> code;
    std::array<unsigned, 2> uniform_size{};
    std::map<std::string, unsigned> attributes;
    std::vector<Uniform> uniforms;
    std::vector<Sampler> samplers;
};
void validate_shader(bool vertex, const std::string &source);
CompiledProgram compile_program(const std::string &vertex, const std::string &fragment);
}
