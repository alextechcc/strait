# graph-web: the web REPL

    cargo run -p graph-web -- 0.0.0.0:8790

## The Assistant panel

The **Assistant** panel (Panels… → Assistant) is a chat with a local model about the
notebook. Ask it for a change ("add a field doubling x") or a question about the language.
It reads the cells, the book and the library, tries its change in the same sandbox every
compile runs in, and proposes it. A proposal shows as a diff against the cell, with
whether the notebook still runs with it. Nothing changes until you press **Accept**, and
an accepted change is applied as your own edit would be, so the notebook runs again.
**Accept all** takes every pending proposal. **Stop** ends an answer. The conversation is
kept in the browser for the notebook's session; **clear** forgets it.

What it can do: read the cells, run a changed copy of the notebook in the sandbox (same
limits as any compile, `include` refused), search and read the book (`Language.md`, built
into the program), read the library's entries, and propose edits, new cells and deletions.
What it cannot do: change anything without you, read or write files, run commands, or
reach the network. Its only way out is the proposals you see.

### Starting the model

The model is Swift Bonsai 2, served by llama.cpp's server in Docker
(`deploy/llm/docker-compose.yml`, container `newlang-llm`, on `127.0.0.1:8091` only):

    NEWLANG_LLM_KEY_FILE=/path/to/api_key docker compose -f deploy/llm/docker-compose.yml up -d

Then start the REPL with the same key file:

    NEWLANG_LLM_KEY_FILE=/path/to/api_key cargo run -p graph-web -- 0.0.0.0:8790

The key is read from that file at each request, sent only to the model server, and never
logged or sent to the browser. Other settings, as environment variables or flags:

| Variable | Flag | Default |
| --- | --- | --- |
| `NEWLANG_LLM_KEY_FILE` | `--llm-key-file` | none (the panel says the key is missing) |
| `NEWLANG_LLM_URL` | `--llm-url` | `http://127.0.0.1:8091` |
| `NEWLANG_LLM_MODEL` | `--llm-model` | `swift-bonsai-2` |
| `NEWLANG_LLM_EFFORT` | `--llm-effort` | `medium` (`low`, `medium`, `high`, `xhigh`) |

The panel's dot says how the model is: ready (green), asleep or loading (amber: the server
sleeps after 15 minutes idle, and the next request wakes it, which takes a little while),
busy with someone else's request (with your place in the queue), or offline (red, with the
command to start it).

### Limits

One request per notebook session at a time, and one at the model at a time (the others
wait in a queue of at most 6, told their place); 40 requests per client in ten minutes; a
message of at most 8000 characters; at most 12 model steps per request, each at most 8192
tokens; each tool result at most 6000 characters; old tool results and then old turns are
cut to keep the prompt within the model's 32k window. Waiting for the first token allows 5
minutes (the model may be waking), 90 s between tokens, 20 minutes for a whole request.
While the server loads (503) or is not up yet, the request is tried again with backoff for
up to 5 minutes.

The code is `src/assistant.rs` (the endpoint and the agent loop), `src/assistant/llm.rs`
(the HTTP client and the streamed answer), `src/assistant/tools.rs` (the tools, their
schemas and checks), and `src/assistant.js` / `src/assistant.css` (the panel). Tests:
`tests/assistant.rs`, against a mock server; `real_model_proposes_a_field` there runs
against the real one when `NEWLANG_LLM_KEY_FILE` is set (`cargo test -p graph-web --test
assistant -- --ignored`).
