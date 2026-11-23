#!/bin/bash
# A stand-in for `docker` in tests/codex.rs: records each `docker run`'s arguments, its
# standard input (the prompt) and whether the turn's token came in its environment; plays
# back a recorded `codex exec --json` output (script-<n>.jsonl, else script.jsonl), where a
# line `CALL <json-rpc>` is sent to the notebook's MCP server as Codex would (its answer is
# recorded), and `SLEEP` waits (for Stop). `debug models` prints models.json.
dir="$FAKE_DOCKER_DIR"
case "$1" in
  image) echo sha256:fake; exit 0 ;;
  kill) echo "kill $2" >> "$dir/kills"; exit 0 ;;
  run) ;;
  *) exit 2 ;;
esac
for a in "$@"; do
  if [ "$a" = debug ]; then cat "$dir/models.json"; exit 0; fi
done
n=$(ls "$dir"/run-*.args 2>/dev/null | wc -l)
printf '%s\n' "$@" > "$dir/run-$n.args"
if [ -n "$NEWLANG_TOOLS_TOKEN" ]; then echo yes > "$dir/run-$n.token"; fi
cat > "$dir/run-$n.prompt"
url=$(printf '%s\n' "$@" | sed -n 's/^mcp_servers\.notebook\.url="\(.*\)"$/\1/p')
mcp() {
  curl -s -X POST -H "Authorization: Bearer $NEWLANG_TOOLS_TOKEN" \
    -H 'Content-Type: application/json' -H 'Accept: application/json, text/event-stream' \
    --data-binary "$1" "$url"
  echo
}
mcp '{"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"fake","version":"0"}}}' >> "$dir/run-$n.mcp"
mcp '{"jsonrpc":"2.0","method":"notifications/initialized"}' >> "$dir/run-$n.mcp"
mcp '{"jsonrpc":"2.0","id":1,"method":"tools/list"}' >> "$dir/run-$n.mcp"
script="$dir/script-$n.jsonl"
[ -f "$script" ] || script="$dir/script.jsonl"
while IFS= read -r line; do
  case "$line" in
    CALL\ *) mcp "${line#CALL }" >> "$dir/run-$n.mcp" ;;
    SLEEP) sleep 60 ;;
    *) printf '%s\n' "$line" ;;
  esac
done < "$script"
