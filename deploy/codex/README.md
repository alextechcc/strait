# Codex for the notebook assistant, sandboxed

The Assistant panel can answer with OpenAI's Codex on the ChatGPT subscription the `codex`
CLI on the server is logged in with, instead of the local model. The panel's picker chooses
the provider (local or Codex), the model and the thinking level; the browser remembers them.

## How a turn runs

Each message is one run of `codex exec --json` (the first message of a conversation) or
`codex exec resume <thread> --json` (every later one), in a Docker container of its own,
started by graph-web and removed when the turn ends. The thread's id comes back to the
browser with the answer and is sent with the next message; graph-web resumes a thread only
for the browser session that started it. "clear" in the panel starts a new thread; a
different model or thinking level applies from the next message on, in the same thread.

The model's tools are the notebook's (read the cells, run them in graph-web's sandboxed
worker, search and read the book and the library, change cells). graph-web serves them as
an MCP server on its *sandbox port*; Codex calls them from inside the container. A change to
a cell is made in the browser at once, and shown in the conversation with an undo.

Codex's own tools are turned off as far as it allows: `--disable shell_tool unified_exec
apps plugins image_generation browser_use computer_use multi_agent …`, `web_search =
"disabled"`, `sandbox_mode = "read-only"`, `approval_policy = "never"`. What is left runs
inside the container, which has nothing to read or change.

Every model of the subscription is "code mode only": the model does not call tools directly,
it writes a little JavaScript that `exec` runs in a V8 isolate (no files, no network, no
console), and that script calls the tools (`await tools.mcp__notebook__run_cells({...})`).
The isolate is a separate program, `codex-code-mode-host`, which is why the image has it:
without it Codex "fails closed" and the model has no tools at all. Codex lists MCP tools as
*deferred* (in the isolate's `ALL_TOOLS`, not in `exec`'s description), so the developer
instructions graph-web passes name them and show the call form.

## What the container can see and reach

| | |
|---|---|
| Image | `FROM scratch`: the static `codex` and `codex-code-mode-host` binaries and CA certificates. No shell, no other program. |
| Root file system | read-only (`--read-only`); `/tmp` is a 64 MB tmpfs |
| Host paths | `home` (the sandbox's own Codex home: its sessions and logs) at `/codex`, and the login file `auth_file` at `/codex/auth.json`. Nothing else: not the repository, not `~/.codex`. |
| Network | the Docker network `newlang-codex`, made with `--internal`: no route to the internet or the LAN. It reaches only the host at the network's gateway (`172.31.240.1`). |
| graph-web's sandbox port (`listen`, on the gateway) | `POST /mcp` with the turn's token: the notebook's tools. `CONNECT <host>:443` for the hosts in `allow_hosts` only (OpenAI's: `chatgpt.com`, `openai.com` and their subdomains): Codex's own connection to the model, TLS end to end (graph-web sees only the host name). Anything else is refused. |
| Limits | `--memory` (no swap), `--cpus`, `--pids-limit`, `--cap-drop ALL`, `no-new-privileges`, run as graph-web's own user, no log driver |
| Time | the turn's limit (`turn_minutes`); Stop kills the container (`docker kill`) |

Docker makes the mountpoint of the login file as an empty file, `home/auth.json` (owned by
root, size 0); the login itself stays in `~/.codex/auth.json`.

The turn's MCP token is made at random for each turn and reaches the container as the
environment variable `NEWLANG_TOOLS_TOKEN` (inherited by `docker run -e NEWLANG_TOOLS_TOKEN`
from graph-web's environment for that one process), never on a command line.

**Other host services.** An internal network still lets the container reach the host's own
address on that network, so a service on the host that listens on *every* address
(`0.0.0.0`, e.g. sshd) answers there too. Those are services the LAN reaches already. To
close it, the host's firewall can drop the network's traffic to anything but the sandbox
port (as root, once; adjust the port to `listen`):

```sh
nft add table inet newlang
nft add chain inet newlang input '{ type filter hook input priority 0; }'
nft add rule inet newlang input iifname nl-codex0 tcp dport != 8795 drop
nft add rule inet newlang input iifname nl-codex0 udp dport 0-65535 drop
```

## The login

graph-web never reads the login. The `codex` binary in the container uses the file the
designer's `codex login` wrote (`~/.codex/auth.json`), bind-mounted read-write (it refreshes
its tokens in it; the file is mounted, not copied). Codex's settings file (`config.toml`) is
not used: everything is given on the command line (`--ignore-user-config`, `-c …`), and the
designer's `~/.codex` is otherwise untouched.

If the login expires, the panel says Codex failed to authenticate; the designer logs in
again on the server, in a terminal of their own:

```sh
codex login            # or: codex login --device-auth   (on a machine without a browser)
```

## Building

```sh
deploy/codex/build.sh
```

copies the installed `codex` binary into a temporary build context, builds
`newlang-codex:<version>` (and `:latest`), and makes the network `newlang-codex`
(`172.31.240.0/24`, gateway `172.31.240.1`, bridge `nl-codex0`) if it is not there. After
updating Codex (`pacman -Syu`, …) build again and set the new tag in `assistant.toml`.

## Setting it up in graph-web

`assistant.toml` in graph-web's working directory (or `--assistant-config <file>`), e.g.:

```toml
default_provider = "local"

[local]
label = "Local: Swift-Bonsai-2"
efforts = ["low", "medium", "high", "xhigh"]

[codex]
label = "Codex (ChatGPT)"
image = "newlang-codex:0.167.2"
network = "newlang-codex"
listen = "172.31.240.1:8795"            # graph-web's sandbox port, on the network's gateway
home = "/srv/newlang/codex-home"        # the sandbox's sessions (made by graph-web's user, mode 700)
auth_file = "/home/alex/.codex/auth.json"
allow_hosts = ["chatgpt.com", "openai.com"]
# used when Codex cannot be asked for its list (`codex debug models`, asked in the sandbox
# once an hour)
models = ["gpt-6.2-sol", "gpt-6.2-astra", "gpt-6-luna"]
default_model = "gpt-6.2-sol"
efforts = ["low", "medium", "high", "xhigh"]
default_effort = "low"
memory = "1g"
cpus = "1"
pids = 256
max_running = 2                         # Codex turns at once, over all notebooks
turn_minutes = 15
```

No secret goes in this file. Anyone who can open the REPL can pick Codex, and its turns
count against the subscription: the limits that bound them are `max_running`, the panel's
turns per client in ten minutes, and `turn_minutes`. A turn costs more than its words: Codex
sends its own instructions and the notebook's with every turn (about 40 000 input tokens,
most of them cached, for a two-cell notebook).

`NEWLANG_CODEX_RECORD=<file>` in graph-web's environment appends what Codex prints (its
JSON events: the model's words and tool calls, no keys) to that file; the tests' recorded
turn (`crates/graph-web/tests/codex/turn-1.jsonl`) was made so. The picker lists the models Codex reports for the account
(`codex debug models`, those it lists for people) with the thinking levels each takes; the
file's `models` are the fallback.
