# Sourced by build, package, install and check scripts after they set root.
target=${FERRIPAK_TARGET:-${RUSTRO_TARGET:-linux-aarch64}}
case "$target" in
  linux-aarch64)
    rust_target=aarch64-unknown-linux-gnu
    wamr_platform=linux
    wamr_arch=AARCH64
    core_ext=so
    target_host="Linux aarch64"
    aot_flags=(--target=aarch64 --cpu=cortex-a53 --disable-simd)
    ;;
  macos-aarch64)
    rust_target=aarch64-apple-darwin
    wamr_platform=darwin
    wamr_arch=AARCH64
    core_ext=dylib
    target_host="Darwin arm64"
    ;;
  *)
    echo "Unsupported Ferripak target: $target. Supported: linux-aarch64, macos-aarch64." >&2
    exit 1
    ;;
esac

require_target_host() {
  if [[ $(uname -sm) != "$target_host" ]]; then
    echo "$target must be built, installed and checked on $target_host." >&2
    exit 1
  fi
}
