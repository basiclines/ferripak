# wamrc, WAMR's ahead-of-time compiler, built against Debian's LLVM 18.
# Build context: the WAMR source from scripts/core/helpers/fetch-wamr.sh.
FROM debian:trixie-slim
RUN apt-get update \
  && apt-get install -y --no-install-recommends cmake make g++ llvm-18-dev zlib1g-dev libzstd-dev \
  && rm -rf /var/lib/apt/lists/*
COPY . /wamr
RUN cmake -S /wamr/wamr-compiler -B /build -DCMAKE_BUILD_TYPE=Release \
    -DWAMR_BUILD_WITH_CUSTOM_LLVM=1 -DLLVM_DIR=/usr/lib/llvm-18/lib/cmake/llvm \
  && cmake --build /build -j"$(nproc)" \
  && install -m 755 /build/wamrc /usr/local/bin/wamrc \
  && rm -rf /build
WORKDIR /work
ENTRYPOINT ["wamrc"]
