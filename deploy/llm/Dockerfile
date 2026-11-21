# llama-server from PrismML's llama.cpp fork, Vulkan build, for the Bonsai 2 ternary packs
# (PQ2_0 / PTQ1_0). Stock llama.cpp rejects those tensor types; the fork has native Vulkan
# kernels for them and the Hadamard (FWHT) transforms Bonsai 2 needs.
# Release: https://github.com/PrismML-Eng/llama.cpp/releases/tag/prism-b12128-d7b2896
FROM ubuntu:24.04

ARG PRISM_TAG=prism-b12128-d7b2896
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      libvulkan1 mesa-vulkan-drivers libgomp1 curl ca-certificates \
 && rm -rf /var/lib/apt/lists/*

ADD --checksum=sha256:a73a76f26b161e2fff3815cc3ae6f1daeee5991e1269982561aa620e8e07cca4 \
    https://github.com/PrismML-Eng/llama.cpp/releases/download/${PRISM_TAG}/llama-${PRISM_TAG}-bin-ubuntu-vulkan-x64.tar.gz \
    /tmp/llama.tar.gz
ENV LD_LIBRARY_PATH=/app
RUN mkdir -p /app && tar xzf /tmp/llama.tar.gz -C /app --strip-components=1 \
 && rm /tmp/llama.tar.gz \
 && (ldd /app/llama-server | grep "not found" && exit 1 || true) \
 && /app/llama-server --version

ENTRYPOINT ["/app/llama-server"]
