# The outside world

The world is the stateful place; the program describes what should change. Nothing from
outside is read freely: no member read opens a file, reads the environment or the arguments.
A value **asks**, by sending a request to a value that lives outside the program, and the
**answers come back to it** as events, a stream it takes like any other, ending in success or
`Failed` (OPEN_QUESTIONS 140). The library names the values outside (`events.graph`;
`browser` is `html.graph`'s):

```text
files:   Entity  files.read, files.read_lines, files.write; OpenFile
env:     Entity  env.get; EnvWatch
args:    Entity  args.get
clock:   Entity  StartTimer, StopTimer, TickRequest; Ticks go back to whoever asked
browser: Entity  Patch: the page's commands
```

An `Entity` nobody handles is outside: what is sent to it, or sent with no `to` when no handler
around the sender takes it, is what `app.handle(e)` returns. A program names its own the same
way (`pager: Entity: { id }`), and a client arrives as data inside the request it sent. Each
event sent out carries `from`, the id of the handler that sent it, and the host's answers
(`app.reply`) go into that handler's input. There are no callbacks and no `await`: waiting is
a state, and a test gives a value its answers by hand, newest first.

## Asking: a request out, a stream back

`files.read[{ path }]` is a member of `files` worked out by a rule: the request,
`ReadFile: { to: files, path }`. Sent, it is answered with `Opened: { size }`, a `Chunk: {
text }` for each part of the file, in order, then `Ended`; or `Failed: { reason, message }` at
any point, after which nothing more comes:

```graph
Show: { id, value: Str };
Viewer: EventHandler: {
    event: Init | Show | Opened | Chunk | Ended | Failed,
    send:  match event { s: Show => files.read[{ path: s.value }], _ => None },
    shown: match event {
        s: Show   => f"loading {s.value}",
        Opened    => "",
        c: Chunk  => f"{state.shown}{c.text}",
        f: Failed => f"could not read: {f.message}",
        Init      => "",
        _         => state.shown,
    },
};
viewer: Viewer: { id };
```

```text
app.handle(Show: { to: viewer, value: "a.txt" })  → [ReadFile: { to: files, path: "a.txt" }], from viewer
app.reply(read, Opened: { size: 5 })              → []    viewer.shown is ""
app.reply(read, Chunk: { text: "abc" })           → []    viewer.shown is "abc"
app.reply(read, Chunk: { text: "de" })            → []    viewer.shown is "abcde"
app.reply(read, Ended)                            → []
```

Each chunk is added to what the viewer showed one step ago (`state.shown`), so it shows the
file's whole text, every chunk in order. `state` is `None` at `Init` only, and the arm
`c: Chunk` is never taken at `Init`, so it reads `state.shown` without a `match`
([Failures are values](../match/failures-are-values.md)). The library's `FileText` (below) is
this fold, written once.

The requests and their answers:

| Asked with | The request | Answered with |
| --- | --- | --- |
| `files.read[{ path }]` | `ReadFile` | `Opened: { size }`, `Chunk: { text }`…, `Ended` |
| `files.read_lines[{ path }]` | `ReadLines` | `Opened: { size }`, `Line: { text }`… (each without its end), `Ended` |
| `files.write[{ path, text }]` | `WriteFile` | `Written` |
| `env.get[{ name }]` | `EnvGet` | `Found: { value }`, or `Failed: { reason: Missing }` |
| `args.get` | `ArgsGet` | `Arguments: { list }` (not the program's own name) |

Any of them may be answered `Failed: { reason, message }`: `reason` is `NotFound`, `Denied`,
`Missing` or `IoError`, `message` what the host's system said, for a person. How big a `Chunk`
is, is the host's choice: a program reads the chunks in order and never counts on their size.

## The library's folds: `FileText` and `FileLines`

The common folds are written in the language, each a small state machine that asks at its
first look and ends in `Loaded` or `Missing`:

```graph
settings: FileText: { id, path: "settings.toml" };
log:      FileLines: { id, path: "app.log" };
```

`settings` has `text`, `status` and `reason`; `log` has `lines`, `count`, `status` and
`reason`. `status` is `Waiting`, then `Loaded` (everything came) or `Missing` (`reason` says why).
`FileLines`' `lines` is newest first, as `events` is (`log.lines.reversed` is the file's order),
and `count` how many have come. What the program reads decides what is kept
([Step by step](machines.md), "What is kept"): a program that reads `log.count` keeps one
number, so a file of any length is read in constant memory, a line at a time; one that reads
`settings.text` keeps the text. In Rust the host carries a `ReadLines` out with a `BufRead`
loop ([In Rust](in-rust.md), "Asking the world").

## Holding something open: `OpenFile` and `EnvWatch`

A file written to while the program runs, or a variable followed as it changes, is held open,
and what holds it is **a value with an identity**: it is opened when the value is made and
closed when the value stops being part of the program (OPEN_QUESTIONS 141):

```graph
out:  OpenFile: { id, path: "out.log", mode: Append };  // or Replace
Note: { id, text: Str };
writer: EventHandler: {
    id,
    send: match event { n: Note => Write: { to: out, text: n.text }, _ => None },
};

home: EnvWatch: { id, name: "HOME" };  // home.value: Waiting, the value, or Missing
```

- `OpenFile` sends `OpenRequest: { to: files, path, mode }` at its first look; a value writes
  to it by sending it `Write: { text }`, which it sends on to `files`. The file's answers
  (`Opened`, `Written`, `Failed`) come back to `out`: `out.open`, `out.written` (how many writes
  were done), `out.reason`. `Close: { to: out }` closes it early.
- `EnvWatch` sends `WatchEnv: { to: env, name }` at its first look; the variable is answered now
  (`Found` or `Failed: { reason: Missing }`) and again each time it changes, while the value
  exists.

Each writes `closing`, what it sends when it stops being part of the program (`Close: { to:
files }`, `Close: { to: env }`). Once a run is over, a held value that a walk of the program no
longer reaches has its `closing` sent, from it: the host lets go of the file or the watch.

**What is subscribed is what the program holds.** A value that exists keeps its subscription
whether or not a page shows it; to stop the events, the program makes the value conditional:

```graph
Toggle: { id };
switch: EventHandler: {
    id,
    event: Init | Toggle,
    on:    [t for t: Toggle in events].len % 2 == 1,
};
panel: match switch.on {
    true  => { home: EnvWatch: { id: id[switch.events.len], name: "HOME" } },
    false => None,
};
```

When `switch.on` becomes true, `panel.home` is made and subscribes; when it becomes false,
`panel` is `None`, and its `closing` unsubscribes it. A value's identity is where it is made
([Identity](../structs/identity.md)): one that comes back at the same place is the same value,
with what it took, so it does not ask again; the id keyed by the toggles (`id[…]`) makes each
coming back a value of its own, which asks again (OPEN_QUESTIONS 165 C).

## The hosts

`cargo graph run <file> [argument…]` carries the requests out on the computer it runs on:
files beside the program, the terminal's environment, and the arguments after the file
(`cargo graph run app.graph -- a b`); `:env NAME=value` sets a variable for the program, as
`setenv` would, and each `EnvWatch` of it is answered. A notebook's page reads only its own tabs
and the libraries, writes nothing, and has no environment and no arguments: such a request is
answered `Failed`. Both carry the requests out with `graph_compiler::book::world`.

## A timer while a door is open

A garage door, the door of [Step by step](machines.md), is watched by a timer that asks the
clock for a tick each second while the door is open:

```graph
Tick:       { id };
StartTimer: { id, every_ms: Int64 };  // to clock; Ticks go to whoever started it
StopTimer:  { id };

garage: Door: { id };
timer: EventHandler: {
    id,
    send: match event {
        Changed: { watched: garage.status, new: Open } => StartTimer: {
            to:       clock,
            every_ms: 1000,
        },
        Changed: { watched: garage.status, new: Closed } => StopTimer: { to: clock },
        Tick => None,
        _ => None,
    },
};
```

The change of status is the request, so nothing has to be cancelled by hand. At the start the
door is closed, so the first look sends a `StopTimer`. The `Tick`s the clock sends back go
into the timer's input, which takes them (its `Tick =>` arm names them); a tick changes no
status.

## Clients

```graph
Request: { id, conn: Entity, method: Str, path: Str };  // conn is the client
Reply:   { id, status: Int32, body: Str };              // to the client

http: [Request; _];
hello: EventHandler: {
    events: http,
    send: match event {
        r: Request => Reply: { to: r.conn, status: 200, body: f"hello {r.path}" },
        _          => None,
    },
};
```

The host adds each request to the topic `http`, and `hello` steps over it. Each reply goes
to the client that asked, which arrived inside the request. A host makes its clients; a test
stands one in with `client: Entity: { id }`, and hands in
`Request: { to: http, conn: client, … }`.
