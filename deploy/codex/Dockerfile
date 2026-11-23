# The sandbox the notebook assistant runs Codex in: the static `codex` binary, its
# `codex-code-mode-host` (the V8 isolate the models run their tool calls in: every model of
# the subscription is "code mode only", and without the host Codex gives the model no tools)
# and the CA certificates; nothing else (no shell, no package manager, no other programs).
# Built by build.sh, which puts the host's binaries next to this file in a temporary build
# context (they are not kept in the repository).
FROM alpine:latest AS certs

FROM scratch
COPY --from=certs /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY codex /usr/bin/codex
COPY codex-code-mode-host /usr/bin/codex-code-mode-host
ENV SSL_CERT_FILE=/etc/ssl/certs/ca-certificates.crt \
    PATH=/usr/bin \
    HOME=/tmp \
    CODEX_HOME=/codex
# graph-web runs it as its own user (--user); this is for anyone running it by hand
USER 65534:65534
WORKDIR /tmp
ENTRYPOINT ["/usr/bin/codex"]
