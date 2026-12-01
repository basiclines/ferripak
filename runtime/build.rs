//! Links the WAMR runtime built for Cargo's selected target.

use std::env;
use std::path::Path;
use std::process::Command;

fn main() {
    let target = env::var("TARGET").unwrap();
    let build = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.build").join(target).join("wamr-build");
    let library = build.join("libiwasm.a");
    if library.exists() {
        println!("cargo::rustc-link-search=native={}", build.display());
        println!("cargo::rustc-link-lib=static=iwasm");
    } else {
        println!("cargo::warning=WAMR isn't built yet; run scripts/core/build.sh");
    }
    println!("cargo::rerun-if-changed={}", library.display());
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_vulkan();
    }
}

fn build_vulkan() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let graphics = root.join(".build/macos-graphics");
    let source = graphics.join("glslang-16.6.0");
    assert!(source.exists(), "run scripts/core/helpers/mac-graphics.sh first");
    let brew =
        Command::new("brew").arg("--prefix").output().expect("Homebrew is required for Mac graphics dependencies");
    assert!(brew.status.success(), "brew --prefix failed");
    let prefix = String::from_utf8(brew.stdout).unwrap().trim().to_owned();
    let out = env::var("OUT_DIR").unwrap();
    let mut objects = Vec::new();
    for file in ["shader", "vulkan"] {
        let input = format!("src/platform/{file}.cpp");
        let object = format!("{out}/{file}.o");
        let status = Command::new("c++")
            .args([
                "-std=c++17",
                "-O2",
                "-fPIC",
                "-Wall",
                "-Wextra",
                "-Wno-missing-field-initializers",
                "-I",
                &format!("{prefix}/include"),
                "-I",
                source.to_str().unwrap(),
                "-I",
                root.join("vendor/libretro").to_str().unwrap(),
                "-c",
                &input,
                "-o",
                &object,
            ])
            .status()
            .expect("C++ compiler is required");
        assert!(status.success(), "Mac renderer compilation failed: {input}");
        println!("cargo::rerun-if-changed={input}");
        objects.push(object);
    }
    let archive = format!("{out}/libferripak_vulkan.a");
    assert!(Command::new("ar").arg("rcs").arg(&archive).args(&objects).status().unwrap().success());
    println!("cargo::rustc-link-search=native={out}");
    println!("cargo::rustc-link-lib=static=ferripak_vulkan");
    for directory in ["glslang", "SPIRV"] {
        println!("cargo::rustc-link-search=native={}", graphics.join("glslang-build").join(directory).display());
    }
    for library in ["SPIRV", "glslang", "glslang-default-resource-limits"] {
        println!("cargo::rustc-link-lib=static={library}");
    }
    println!("cargo::rustc-link-search=native={prefix}/lib");
    for library in ["spirv-cross-glsl", "spirv-cross-core"] {
        println!("cargo::rustc-link-lib=static={library}");
    }
    println!("cargo::rustc-link-lib=c++");
    for file in ["shader.hpp", "vulkan.h"] {
        println!("cargo::rerun-if-changed=src/platform/{file}");
    }
}
