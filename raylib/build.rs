//! Compiles raylib's C source for wasm32 with Ferripak's platform layer (c/platform.c) and OpenGL ES
//! shim (c/gl.c), and links it with WASI's libc. The first build downloads the pinned sources into
//! ../.build. Needs a clang that targets wasm32 (set CC to pick one) and rustup's llvm-tools.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

const RAYLIB: [&str; 4] = ["rshapes.c", "rtextures.c", "rtext.c", "rmodels.c"];
const OURS: [&str; 2] = ["c/platform.c", "c/gl.c"];

fn main() {
    if env::var("CARGO_CFG_TARGET_ARCH").as_deref() != Ok("wasm32") {
        panic!("ferripak-raylib only builds for wasm32-unknown-unknown");
    }
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let build = here.join("../.build");
    run(&mut Command::new(here.join("../scripts/games/helpers/fetch-raylib.sh")));
    let raylib = build.join("raylib/src");
    let sysroot = build.join("wasi-sysroot");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());

    let sources = RAYLIB.iter().map(|file| raylib.join(file)).chain(OURS.iter().map(|file| here.join(file)));
    let mut objects = Vec::new();
    for source in sources {
        let object = out.join(source.file_name().unwrap()).with_extension("o");
        run(&mut Command::new(env::var("CC").unwrap_or("clang".into()))
            .args(["--target=wasm32-wasi", "-O2", "-DNDEBUG", "-ffunction-sections", "-fdata-sections"])
            .arg(format!("--sysroot={}", sysroot.display()))
            .arg(format!("-I{}", here.join("c/include").display()))
            .arg(format!("-I{}", raylib.display()))
            // raylib's defaults, minus the parts that need a clock, files or a sound device.
            .args(["-DGRAPHICS_API_OPENGL_ES2", "-DSUPPORT_MODULE_RAUDIO=0", "-DSUPPORT_TRACELOG=0"])
            .args(["-DSUPPORT_SCREEN_CAPTURE=0", "-DSUPPORT_AUTOMATION_EVENTS=0", "-DSUPPORT_GIF_RECORDING=0"])
            .args(["-DSUPPORT_PARTIALBUSY_WAIT_LOOP=0", "-DSUPPORT_BUSY_WAIT_LOOP=0", "-Wno-#pragma-messages"])
            // Skinning puts bone weights in vertex attribute 8, and the Pi 3's GPU has 8 (0 to 7).
            .arg("-DSUPPORT_GPU_SKINNING=0")
            .arg("-c")
            .arg(&source)
            .arg("-o")
            .arg(&object));
        println!("cargo::rerun-if-changed={}", source.display());
        objects.push(object);
    }
    println!("cargo::rerun-if-changed={}", here.join("c/include").display());

    let library = out.join("libraylib.a");
    let _ = std::fs::remove_file(&library);
    run(&mut Command::new(llvm_ar()).arg("crs").arg(&library).args(&objects));
    println!("cargo::rustc-link-search=native={}", out.display());
    println!("cargo::rustc-link-lib=static=raylib");
    println!("cargo::rustc-link-search=native={}", sysroot.join("lib/wasm32-wasi").display());
    println!("cargo::rustc-link-lib=static=c");
}

/// Apple's ar can't index wasm objects, so use the llvm-ar from rustup's llvm-tools component.
fn llvm_ar() -> PathBuf {
    let rustc = env::var("RUSTC").unwrap();
    let sysroot = Command::new(rustc).args(["--print", "sysroot"]).output().unwrap().stdout;
    let host = env::var("HOST").unwrap();
    let ar = Path::new(String::from_utf8(sysroot).unwrap().trim()).join(format!("lib/rustlib/{host}/bin/llvm-ar"));
    if !ar.exists() {
        panic!("{} is missing; run rustup component add llvm-tools", ar.display());
    }
    ar
}

fn run(command: &mut Command) {
    let status = command.status().unwrap_or_else(|error| panic!("{command:?}: {error}"));
    if !status.success() {
        panic!("{command:?} failed");
    }
}
