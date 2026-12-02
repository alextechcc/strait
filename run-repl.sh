#!/usr/bin/env bash
# The web REPL as a user service: on, it runs (and comes back after a reboot or login); off,
# it does not.
#
#   ./run-repl.sh on PORT     build the REPL from this checkout, then run it on 0.0.0.0:PORT
#   ./run-repl.sh off         stop it and take the service away
#   ./run-repl.sh status      say whether it runs, and where
#
# The build and the REPL are capped (CLAUDE.md, "Resource limits"): the build in a 3 GB scope,
# the REPL at 2 GB and two cores. The REPL runs a copy of the binary kept in its own folder,
# so building again does not change the one running until `on` is given again.
# The assistant pane reads NEWLANG_LLM_KEY_FILE (and the other NEWLANG_LLM_* settings) from the
# environment `on` is given in, and `assistant.toml` from the REPL's folder, when there is one.
# Notebooks are opened and saved in ~/notebooks, or in GRAPH_NOTEBOOKS when `on` is given with
# it set (GRAPH_NOTEBOOKS=/path ./run-repl.sh on PORT).
set -euo pipefail

unit=newlang-repl
repo="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
home="${XDG_STATE_HOME:-$HOME/.local/state}/newlang-repl"
units="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user"
file="$units/$unit.service"

usage() {
    sed -n '5,7p' "$0" | sed 's/^# *//'
    exit 2
}

case "${1:-}" in
on)
    port="${2:-}"
    [[ "$port" =~ ^[0-9]+$ ]] && (( port > 0 && port < 65536 )) || usage
    echo "building the REPL (release, capped)…"
    (cd "$repo" && systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 \
        timeout 2400 nice -n 19 cargo build --release -q -j 2 -p graph-web)
    mkdir -p "$home" "$units"
    systemctl --user stop "$unit" 2>/dev/null || true
    install -m 755 "$repo/target/release/graph-web" "$home/graph-web"
    env_lines=""
    for v in $(compgen -e | grep '^NEWLANG_LLM_' || true); do
        env_lines+="Environment=$v=${!v}"$'\n'
    done
    if [[ -n "${GRAPH_NOTEBOOKS:-}" ]]; then
        nb="$(realpath -m "$GRAPH_NOTEBOOKS")"
        # (systemd reads `%` as a specifier and `"` `\` as quoting: escaped)
        nb="${nb//\\/\\\\}"; nb="${nb//\"/\\\"}"; nb="${nb//%/%%}"
        env_lines+="Environment=\"GRAPH_NOTEBOOKS=$nb\""$'\n'
    fi
    cat > "$file" <<EOF
[Unit]
Description=newlang web REPL on 0.0.0.0:$port (run-repl.sh)

[Service]
ExecStart=$home/graph-web 0.0.0.0:$port
WorkingDirectory=$home
${env_lines}Restart=on-failure
RestartSec=2
MemoryMax=2G
MemorySwapMax=0
CPUQuota=200%
Nice=10

[Install]
WantedBy=default.target
EOF
    systemctl --user daemon-reload
    systemctl --user enable --now "$unit" >/dev/null
    sleep 1
    if systemctl --user is-active --quiet "$unit"; then
        echo "on: the REPL runs at http://0.0.0.0:$port/ (comes back after a reboot or login)"
    else
        echo "it did not start:" >&2
        journalctl --user -u "$unit" -n 20 --no-pager >&2
        exit 1
    fi
    ;;
off)
    systemctl --user disable --now "$unit" 2>/dev/null || true
    rm -f "$file"
    systemctl --user daemon-reload
    echo "off: the REPL does not run"
    ;;
status)
    if systemctl --user is-active --quiet "$unit"; then
        echo "on: $(systemctl --user show -p ExecStart --value "$unit" | grep -o '0\.0\.0\.0:[0-9]*' | head -1)"
    else
        echo "off"
    fi
    ;;
*)
    usage
    ;;
esac
