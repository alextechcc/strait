> Superseded by `Language.md` (the book), which governs; kept for its history. It uses older terms ("function", "call") and an older notation.

# Unified Types, Values, and Borrowing — Design v2

Nov 18, 2026 · @Alex

This tab is the design and its reasons. The precise definition of version 1 is in Specification, and where the two differ the specification governs. Its section 19 lists every difference. Three things to know when reading this tab after that one: the code samples here predate the final grammar, so they lack the semicolons that end statements and use older pattern forms; sections 7, 8 and 11 describe run-time types, wrappers and providers that version 1 leaves out; and the open questions of section 15 that the specification settled are listed there.

**Abstract.** This document designs a purely functional language built on three ideas. First, types are ordinary values that denote sets, and an operation is valid when its obligations are established: a specified prover establishes what it can, and the rest must be written as explicit tests. Second, a computation is done at the earliest moment its inputs are known, at compile time if possible; a function is simply a computation whose inputs are not known yet. Third, a compiled program is a computation graph. When an input changes, only the nodes that depend on the change run, in parallel where they are independent, and the outputs stay consistent with the inputs. The program contains no concurrency constructs: inputs, actions and time meet it at ports, and the runtime schedules the rest. It is realized as a sublanguage embedded in Rust through a macro (section 16). Status: design draft; the syntax is provisional.

## 1. Introduction

The language is purely functional: a function's result depends only on its arguments, and nothing observes a mutation. Two questions then organize the whole design. Is this operation allowed? And when must this computation be done?

### 1.1 Is it allowed: obligations

1. A type is a value that denotes a set of values, so building, passing and inspecting types is ordinary programming.
2. Every operation carries obligations, such as "this value is in that set".
3. An obligation is either proven at compile time, and then costs nothing, or checked at run time by code the programmer can see.

### 1.2 When is it computed: as early as possible, and never twice

1. Every value has a content identity: equal values have equal identities.
2. A computation runs at the earliest moment the identities it reads are known. If they are known at compile time, it runs at compile time. No `const` or stage marker is needed.
3. A computation is repeated only when an identity it read has changed. Otherwise its earlier result is reused.

Compile-time evaluation, memoization and incremental recomputation are therefore one mechanism seen at three moments. The compiler is simply the first evaluator: it runs everything whose inputs are in the source text.

### 1.3 Why purity

| Purity gives | Because |
| --- | --- |
| Reuse of any earlier result | The same arguments always give the same result |
| Evaluation at any time, in any order, in parallel | No computation can observe another |
| Facts that never expire | A value that was above two stays above two |
| In-place update as a pure optimization | A change to a value nobody else holds cannot be seen |

### 1.4 Three layers

| Layer | What it contains | Who writes it |
| --- | --- | --- |
| **Core** | Programs in which every obligation is proven. No runtime checks or type descriptors | The programmer |
| **Surface** | Core plus type patterns that have to be tested at run time | The programmer |
| **Internal** | Every check, wrapper and memo point written out explicitly | The compiler, by elaboration |
| **Graph** | Nodes, edges and stored results: what actually runs | The compiler, from the Internal program |

The meaning of a Surface program is the meaning of the Internal program it elaborates to. The Graph computes that meaning, and recomputes it when inputs change.

### 1.5 How to read this document

| If you want | Read |
| --- | --- |
| A feel for the language | Section 2 |
| The terms used everywhere else | Section 3 |
| The formal shape: grammar, meaning of types, typing, elaboration, evaluation | Sections 4 to 8 |
| Memory: reuse, lifetimes, bounds and providers | Section 9 |
| The compiled graph: reactivity, parallelism, concurrency and the outside world | Section 10 |
| The runtime machinery, what must be proven, and why each choice was made | Sections 11 to 13 |
| Where the ideas come from, what is unresolved, and how it is embedded in Rust | Sections 14 to 16 |

## 2. The language by example

Seven short programs show every mechanism. Data is written as in Clojure: `{:x 1.0 :y 2.0}` is a map, `[10 20 30]` is a map by position, `:x` is a keyword. Parentheses hold computation. `->` sends a value onward or names it, and `: T` after a term states its type.

### 2.1 A pipeline runs as far as its inputs are known

```text
30 -> n                              // n names the value 30
n -> (n + 1)            -> a         // n is bound: the computation runs, and a is 31
x -> (x + 1)            -> inc       // x is not bound: this is a function of x
x: Int32 -> (x + 1)     -> inc32     // the same, saying what x may be
30 -> inc               -> b         // b is 31

{:m 30} -> (m + 1)      -> c         // a map supplies names to a computation: c is 31
```

A name that is not bound stands for an input that has not arrived. A function is a pipeline with such a name in it; a value is a pipeline with nothing left to wait for.

### 2.2 Types are sets, and they are data like everything else

```text
(Int where v -> (v > 2))  -> AboveTwo     // a type, named like any value

3: AboveTwo  -> c        // the literal 3 has type =3; {3} ⊆ AboveTwo is proven
c: Int       -> d        // AboveTwo ⊆ Int is proven; widening is free

n: Int -> (
    n -> (
        x: AboveTwo => x,           // cannot be proven for every n: a test at run time
        _           => Mismatch,
    )
): (AboveTwo | Mismatch) -> parse
```

An unknown membership is not an error, but it must be handled: a typed name in a list of cases is the only thing that tests it. The library function `check` wraps exactly this, so `[AboveTwo n] -> check` has type `AboveTwo | Mismatch`. A `?` after a step passes a failure up to the caller, and `!` stops the program.

### 2.3 Whatever can run early does, including half a call

```text
{lo: Int hi: Int} -> (Int where v -> (lo <= v && v <= hi)): type  -> Bounded

[0 100]          -> Bounded  -> Percent        // inputs by position; the compiler evaluates it
{:lo 0 :hi 100}  -> Bounded  -> Percent2       // the same, by key
{:lo 0}          -> Bounded  -> AtLeastZero    // one key supplied: a function waiting for :hi

input: Input -> (
    [0, input -> :limit]         -> Bounded  -> Capped    // :limit arrives at run time
    [Capped, input -> :request]  -> check?   -> x
    ...
): Output -> main
```

`Bounded` is a function that returns a type, `Percent` is a type, and `AtLeastZero` is a function again. All are named the same way, and no marker says which of them the compiler evaluates. Whatever depends only on keys already supplied is computed at once: `AtLeastZero` has `0 <= v` built in.

### 2.4 Machine integers are refinements, so overflow is an ordinary obligation

```text
[a: Int32 b: Int32] -> (a + b): Int32   -> bad          // compile error: the sum may not fit
[a: Int32 b: Int32] -> (a + b): Int     -> add32        // proven: the exact sum, in 64 bits
[a: Int32 b: Int32] -> (check(Int32, a + b))
                                        -> add_checked  // Int32 | Mismatch

n: Int32 -> (
    if n < 2 then n else fib(n - 1) + fib(n - 2)
): Int -> fib

30 -> fib -> k           // known input: the program contains 832040
```

`Int32` is the set of integers that fit in 32 bits, defined in the library as a refinement of `Int`. Addition is exact, so whether a sum is still an `Int32` is a question for the prover like any other. There is no separate notion of checked arithmetic (section 5.6).

### 2.5 One result feeding two functions, recomputed minimally

```text
{orders: List(Order) rates: Rates style: Style} -> (
    [orders rates]  -> summarize     -> totals     // f
    [totals style]  -> render_table  -> table      // g
    totals          -> find_alerts   -> alerts     // h
    {:table table :alerts alerts} -> Page
): Page -> report
```

The left column shows what each step depends on: `totals` is visibly the input of both `render_table` and `find_alerts`. The compiler turns this into a graph with one node per step. When an input changes, this is what runs:

| What changed | `summarize` | `render_table` | `find_alerts` |
| --- | --- | --- | --- |
| Nothing | idle | idle | idle |
| `style` | idle | runs | idle |
| A comment field on one order, which `summarize` never reads | idle | idle | idle |
| One order's amount; the totals change | runs | runs | runs |
| One order's amount; the totals come out the same | runs | idle | idle |

Nothing in the source asks for this. Section 10 explains how it follows from the graph.

### 2.6 Every composite value is a map

```text
{:x 1.0 :y 2.0}   -> p                   // a map with keys :x and :y
{:x 5.0 ..p}      -> q                   // q shares everything but :x with p
[10 20 30]        -> t                   // a map with keys 0, 1 and 2

p -> :x           -> px                  // a keyword is a function that reads its key
1 -> t            -> second              // a map is a function of its keys: 20

{amount: Money currency: Currency} -> (...): Money  -> price
order -> price                           // order has many more keys; price needs these two

row: {Str Str} -> (                      // a map whose keys are only known at run time
    row -> (
        r: {:name Str} => r -> :name,    // tested once: the key exists
        _              => "anonymous",
    )
) -> display_name
```

Arguments and results are maps too. `{amount: Money currency: Currency}` says which keys `price` needs, and any map that has them can be sent. A key that is known to exist costs nothing to read. A key that might not exist has to be tested, by the same rule as every other unknown (section 5.7).

### 2.7 Half a value known at compile time

```text
tag Unit     {:scale Rational :dims {Keyword Int}}       // how big, and of what
tag Quantity {:value Float64 :unit Unit}

{:scale 1000 :dims {:m 1}}        -> Unit  -> km
{:scale 3600 :dims {:s 1}}        -> Unit  -> hour
{:scale 1    :dims {:m 1 :s -1}}  -> Unit  -> m_per_s

[a: Quantity b: Quantity] -> (
    {:value (a -> :value) / (b -> :value)
     :unit  [a -> :unit, b -> :unit] -> unit_div} -> Quantity
) -> div

[q: Quantity u: Unit] -> (
    [q -> :unit, u] -> factor -> f                       // a Rational
    {:value (q -> :value) * f, :unit u} -> Quantity
) -> to

[{:value d :unit km} -> Quantity, {:value t :unit hour} -> Quantity] -> div -> speed
[speed m_per_s] -> to -> si_speed                        // d and t arrive at run time
```

Each quantity is a map with two keys, and the two keys never mix. Everything on the `:unit` side is constants, so the compiler does all of it, exactly: the unit of `speed`, the check that it can be converted, and the factor 1000/3600 = 5/18. That factor is rounded once to a `Float64`. What runs is one division and one multiplication on floats. No unit, no map and no function call exists at run time. This is the pattern of the [yadc](https://github.com/alextechcc/yadc) crate, obtained here without const generics or a code generator (sections 5.6 and 10.2).

## 3. Vocabulary

Thirty-four words carry the whole design. Each is defined once here and used in exactly this sense afterwards.

### Things you write

| Word | Definition | Example |
| --- | --- | --- |
| **Term** | Any expression. Types are terms too; there is one syntactic category | `x + 1`, `Int \| Float64`, `[0 100] -> Bounded` |
| **Value** | A term that is finished evaluating. Values never change | `3`, `[1 2]`, a function, a type value |
| **Literal** | A term with no inputs that evaluates to itself. Its most precise type is its singleton | `3` has type `=3` |
| **Map** | The one composite value: keys leading to values | `{:x 1.0 :y 2.0}`, `[10 20]` |
| **Key** | What a map is indexed by: a keyword, a position, or any value | `:x`, `0`, a string |
| **Keyword** | A key written in the source. Also a function that reads that key | `:amount` |
| **Input** | A name on the left of an arrow that is not bound: a key the pipeline still needs | `x` in `x -> (x + 1)` |
| **Computation** | Statements and a value, in parentheses | `(n + 1)` |
| **Pipeline** | Terms joined by arrows, usually ending in a name | `[0 100] -> Bounded -> Percent` |
| **Function** | A pipeline with at least one input still open | `x: Int32 -> (x + 1)` |
| **Tag** | A mark on a value saying what it is. Every value has exactly one | `Rational`, `Float64`, `Some`, `Point` |
| **Type** | A value that denotes a set of values | `AboveTwo` denotes {3, 4, 5, …} |
| **Type constructor** | An ordinary function that returns a type | `Optional`, `Bounded` |
| **Interface** | A type whose members are types | `Ord` denotes the set of types with `:cmp` |

### Things about when work happens

| Word | Definition | Example |
| --- | --- | --- |
| **Identity** | A fingerprint of a value's content. Equal values have equal identities | Two separately built `Point { x: 1.0, y: 2.0 }` share one |
| **Program input** | A value the program receives from outside. The only thing that differs between runs | The argument of `main` |
| **Memo point** | A call whose result is remembered | `[orders rates] -> summarize` |
| **Footprint** | The parts of its arguments that a call actually reads, including what its callees read | `orders[*].amount` and `rates`, but not `orders[*].comment` |
| **Trace** | A stored record of one call: the identities in its footprint and the identity of its result | See section 10 |
| **Store** | Where traces and results are kept. Shared by the compiler and the running program | In memory, on disk, or remote |

### Things the compiler reasons about

| Word | Definition | Example |
| --- | --- | --- |
| **Fact** | A proposition known to hold at a program point. Facts about values never expire | `x > 5` inside `if x > 5 { … }` |
| **Obligation** | A proposition an operation needs before it may run | `{values of n} ⊆ AboveTwo` |
| **Verdict** | The prover's answer to an obligation: proven, refuted or unknown | See section 6 |
| **Edition** | A version of the language that fixes exactly what the prover can prove | Edition 1: tags, constants, linear integer arithmetic |
| **Unique** | Held by exactly one binding. A unique value may be updated in place | A freshly built list |

### Things that exist at run time

| Word | Definition | Example |
| --- | --- | --- |
| **Check** | A test of one value against one type, made by a type pattern in a match. It yields the value or a failure | `[AboveTwo n] -> check` |
| **Failure** | A tagged value produced by a failed check | `Mismatch` |
| **Provider** | Library code that implements a piece of runtime machinery behind a fixed protocol | A `Store`; a `Repr` for runtime-typed values |

### Things about time and the outside world

| Word | Definition | Example |
| --- | --- | --- |
| **Propagation** | One pass in which the graph brings its outputs up to date with a batch of changed inputs | See section 10.5 |
| **Snapshot** | The values of all inputs for one propagation. Immutable |  |
| **Port** | A key of `main`'s input or output. An input port is a value, a stream of events, or kept state | `clicks: Events(Click)` |
| **Driver** | Host code that feeds a port from the outside world, or carries out the actions an output describes | The network, the clock |

### Three relations that are easy to confuse

| Relation | Question | Decided by |
| --- | --- | --- |
| **Membership**, `v ∈ T` | Is this one value in the set? | Running the check. Always possible at run time |
| **Inclusion**, `S ⊆ T` | Is every value of S in T? | The prover only. No single value can settle it |
| **Identity**, `a ≡ b` | Are these the same value? For types: the same description? | Comparing identities. Cheap, in either phase |

### How a program is processed

&#91;embedded content: compilation pipeline · three verdict outcomes\]

A proven obligation leaves the program unchanged. An unknown one either becomes a visible check or stops the build. During elaboration the compiler also evaluates every call whose inputs are already known and puts the results in the store.

## 4. Syntax

Three brackets and two marks. Braces and square brackets hold data, in Clojure's notation. Parentheses hold computation. The arrow connects them, and a colon after a term states its type.

### 4.1 The pieces

| Written | Is |
| --- | --- |
| `:name` | A keyword: a key written in the source. Also a function that reads that key from a map |
| `{:x 1.0 :y 2.0}` | A map: keys and values in pairs. Commas are optional and mean nothing |
| `[10 20 30]` | A map by position: keys 0, 1, 2 |
| `( … )` | A computation: statements, then a value. Also plain grouping |
| `a -> b` | Send the value of `a` to `b`. If `b` is a new name in last position, `b` names the value |
| `t: T` | The value of `t` is a member of the type `T` |

The two colons do not collide, and spacing is not what tells them apart. A colon followed by a name is a keyword, `:lo`. A name followed by a colon is a typed name, `lo: Int`. Because the language is read from Rust tokens (16.7), which carry no whitespace, three rules keep maps and vectors unambiguous:

| Rule | Example |
| --- | --- |
| An element with no comma around it is one atom: a name, a literal, a keyword, a call, or a bracketed group. Anything longer is set off by commas or parentheses | `[0 100]`; `[0, input -> :limit]`; `{:total (a + b)}` |
| At the start of an element, a name followed by a colon begins a typed name. A keyword placed right after a bare name needs a comma before it | `[a: Int32 b: Int32]`; `[a, :k]` |
| A name followed by a parenthesis is a call. A computed key that comes before a parenthesized value is itself parenthesized | `[fib(3) fib(4)]`; `{(word) (n + 1)}` |

Naming and typing are separate acts. A type is said about a term; a name is given by an arrow.

```text
30               -> n          // name it; the type is inferred
30: Int32        -> n          // say its type, then name it
(a + b): Int     -> total      // the same for a computation
```

### 4.2 One rule: a pipeline runs as far as its inputs are known

A name on the left of an arrow is read by whether it is bound.

```text
30 -> n
n -> (n + 1)              // n is bound: the computation runs. This is the value 31
x -> (x + 1)              // x is not bound: an input still to come. This is a function
x: Int32 -> (x + 1)       // the same function, with the type of x stated
{:m 30} -> (m + 1)        // a map sent to a computation: its keys are the names. 31
```

These lines are one construct. A function is not a separate kind of thing with its own keyword. It is a pipeline that mentions a name nobody has supplied yet, and a value is a pipeline with nothing left to wait for.

This is the evaluation rule of section 6.6 read as syntax: a term is evaluated as soon as what it reads is known. Because an unbound name becomes an input, a misspelt name does not produce "unknown name". It produces a function where a value was expected, which the next use rejects on its type.

### 4.3 Maps carry arguments and results

What is sent along an arrow is a value, and when there is more than one thing to send, it is a map.

| Entry in a map | Means |
| --- | --- |
| `:k v` | Key `:k`, value `v` |
| `k v`, where `k` is any other term | A key computed at run time |
| `name: T` | Key `:name`, whose value is the name `name`, stated to be a `T`. If `name` is not bound, this is an input |
| `..m` | Every entry of `m` not given here |

In a vector the keys are positions, so an entry is just a value, or `name: T` for an input.

```text
{lo: Int hi: Int} -> (...)  -> Bounded       // declares inputs: needs keys :lo and :hi

[0 100]           -> Bounded        -> Percent         // by position, in declared order
{:lo 0 :hi 100}   -> Bounded        -> Percent         // by key
{:hi 100}         -> Bounded        -> AtMostHundred   // any subset: still a function
0                 -> AtMostHundred  -> Percent         // the remaining input, and it runs
{n: AboveTwo}     -> fib            -> fib_above_two   // an input left open, with a narrower type

{:table table :alerts alerts}                          // a result with two named parts
```

`{lo: Int hi: Int}` and `{:lo Int :hi Int}` are close on purpose. The second is a type: the set of maps with those keys (5.7). The first is one unknown member of that set, with its two values named.

Supplying some keys and not others is currying with named arguments, and it needs no definition of its own. It is the evaluation rule again: whatever depends only on the keys supplied so far is computed at once. `AtMostHundred` has `v <= 100` built in. `fib_above_two` is checked and compiled knowing `n > 2`.

### 4.4 Reading from a map

As in Clojure, keywords and maps are both functions, so reading needs no extra syntax.

```text
p -> :x                     // send the map to the keyword
order -> :customer -> :name // reads chain like any pipeline
word -> counts              // send a computed key to the map
1 -> t                      // the same for a position
```

Both forms require the key to be proven present (5.7). `[m k] -> get` is the library function for when it is not, and yields the value or `Missing`.

### 4.5 Functions are data

```text
n: Int32 -> (
    if n < 2 then n else fib(n - 1) + fib(n - 2)
): Int -> fib

T: type -> (T -> Some | None): type     -> Optional

v -> (v > 2)                            -> above_two

x: Float64 -> double -> increment       -> double_then_increment
```

- **The inputs are the unbound names on the left.** A name used in the computation that is neither bound nor on the left is an error; inputs are never implied by the body alone.
- **`: T` after the computation states the type of its value.** Like every such statement outside a list of cases, it must be proven.
- **The name comes last,** and is given exactly as a number's would be. It is visible inside its own pipeline, so `fib` can call itself.
- **Steps can be existing functions.** The last line is a pipeline of two functions with an input still open: their composition.

### 4.6 Naming, and how a computation is read

Whether a name on the right of an arrow is applied or given is decided by position alone:

| Position | Reading |
| --- | --- |
| Any step that is not last | Applied |
| The last step of a statement that is not the last in its computation | Given: a new name |
| The last statement of a computation | Its value; nothing is named |

In a language without effects a statement that names nothing is work thrown away, so the compiler rejects it. At the top level every statement ends in a name.

- A name is given once in a scope and never shadowed.
- A name is visible throughout its scope, whatever the order of the lines. Order of evaluation follows the data, not the page. A value may not depend on itself; a function may.
- A statement may end by taking a map apart: `-> [c d]` by position, `-> {c: _ d: _}` by key.

So "bound" has one definition: some statement in an enclosing scope ends in `-> name`, or a map sent to this computation has the key. Every other occurrence of a name is a use if it is bound and an input if it is not.

### 4.7 Cases

```text
v -> (
    0               => "zero",
    x: AboveTwo     => "big",
    [y]: Some       => "wrapped",
    m: {:name Str}  => m -> :name,
    _               => "other",
)
```

A computation written as a list of cases takes one value and chooses by the first pattern that fits. There is no separate match construct. A pattern reads as it does on the left of an arrow: new names, with types said about them.

A case is the only place where a type is tested instead of proven:

| Where `t: T` appears | Verdict needed | If unknown |
| --- | --- | --- |
| After any term, including an input | Proven | Compile error |
| A case with a later case to fall to | Any | A test at run time |

Everything else is library code written with that rule:

```text
[T: type v: any] -> (
    v -> (
        x: T => x,
        _    => Mismatch,
    )
): (T | Mismatch) -> check

[AboveTwo n]  -> check?  -> x       // x is an AboveTwo, or the caller receives Mismatch
[AboveTwo n]  -> check!  -> y       // y is an AboveTwo, or the program stops
```

`?` and `!` are not part of checking. They work on any union that contains a failure tag.

### Shorthands for nested terms

The arrow is good at steps and poor at nesting: `[(n - 1) -> fib, (n - 2) -> fib] -> add` is correct and hard to read. Two shorthands cover nesting. Both are defined by what they stand for, and nothing after the parser knows they exist.

| Shorthand | Stands for |
| --- | --- |
| `f(a)` | `a -> f` |
| `f(a, b)` | `[a b] -> f` |
| `f({:lo 0 :hi 100})` | `{:lo 0 :hi 100} -> f` |
| `a + b` | `[a b] -> add` |
| `a - b`, `a * b`, `a / b` | `sub`, `mul`, `div` in the same way |
| `a < b`, `a <= b`, `a == b` | `lt`, `le`, `eq` |
| `a && b`, `a \|\| b`, `!a` | `and`, `or`, `not` |
| `-a` | `a -> neg` |

```text
if n < 2 then n else fib(n - 1) + fib(n - 2)
// stands for
if [n 2] -> lt then n else [[n 1] -> sub -> fib, [n 2] -> sub -> fib] -> add
```

- **Operators are ordinary functions with ordinary names.** `add` is found through the tag of its inputs, like any behaviour (4.10). A tag that defines `mul`, such as the `Quantity` of section 2.7, gets `*` with it.
- **A name followed by a parenthesis is always a call.** Spacing does not matter. To list a name and then a parenthesized term in a vector, put a comma between them.
- **Use arrows for the steps of a computation and shorthands inside a step.** Each line of a pipeline still reads input, function, name; what flows in may be written with operators and calls.

### 4.8 Grammar

```text
t, T ::=                              (T is used when a term is meant as a type)
    x                                 name: its value if bound, an input if not
    c                                 literal:  3   2.5   "abc"   true
    :k                                keyword
    { e … }                           map
    [ t … ]                           map by position
    ( s …  t )                        computation: statements, then the value
    ( p => t, … )                     computation by cases
    t -> t                            arrow
    t: T                              the value of t is a member of T
    if t then t else t                choice
    t?  |  t!                         pass a failure to the caller; stop on a failure

  -- shorthands
    t(t, …)                           call:  f(a) is a -> f
    t + t,  t < t,  t && t,  -t,  …   operators:  a + b is [a b] -> add

  -- describing sets
    K                                 all values with tag K
    =t                                singleton: exactly the value of t
    T | T                             union
    T where t                         refinement; t is a function from T to bool
    { :k T … }  |  [ T … ..T ]        a map of types; `..T` is any number more, each a T
    { x: T … } => T                   function type; the result may mention x
    type  |  any  |  never            all types; all values; no values

e ::= :k t                            an entry at a written key
    | :k? T                           in a map type only: the key may be absent
    | t t                             an entry at a computed key; in a map type, at every key of that type
    | x: T                            key :x, value the name x
    | ..t                             every entry of t that is not given here

s ::= t -> x  |  t -> [x …]  |  t -> {x: T …}      statement: ends by naming its result
p ::= x  |  _  |  c  |  [p …]  |  {x: T …}  |  p: T  |  p where t
```

Binding strength, tightest first: a call and `?` `!`; the type colon; arithmetic; comparison; logic; the arrow. The arrow binds loosest, so a whole expression flows along it: `a + b -> total` names the sum, and `fib(n - 1) + fib(n - 2)` needs no arrows at all. Inside a map or vector, an element that contains an operator or an arrow is set off with commas or parentheses (4.1).

### 4.9 Values and type values

```text
v ::= c  |  :k  |  map of keys to values  |  a tagged v  |  function  |  D

D ::= K  |  =v  |  D | D  |  Refine(D, function)  |  map of keys to D  |  Fn({x: D …}) => D
    | type  |  any  |  never
```

A function value is a computation together with the inputs it is still waiting for and what has been supplied so far. A type term evaluates to a descriptor `D`. Both are values like any other, so both have identities like any other.

### 4.10 The keywords that remain

```text
tag Meters Float64                        // a new tag over an existing type
tag Point {:x Float64 :y Float64}         // a new tag over a map type
tag Some any
tag None

interface Ord { :cmp ({self: Self other: Self} => Ordering) }
impl Ord for Meters { ... }               // behaviour attaches to tags
```

`tag` creates a new kind of value, which nothing else can do. A tag is applied like any function, `3.0 -> Meters` and `{:x 1.0 :y 2.0} -> Point`, and matched by saying it about a pattern, `{x: _ y: _}: Point`. A tagged map is closed: it has the keys in its declaration and no others. The program itself is an ordinary name, `main`.

### 4.11 What is absent

| Absent | Instead |
| --- | --- |
| `fn`, `let`, `=` | `inputs -> (computation) -> name` |
| A separate call mechanism | `a -> f`; `f(a)` is shorthand for it |
| A parameter list, an argument list | A map |
| Field access `p.x`, indexing `xs[i]` | `p -> :x`, `i -> xs` |
| `match` | `value -> (cases)` |
| `as`, casts | A typed name in a case; `check` in the library |
| Assignment, `mut`, references | Build a new value: `{:x 5.0 ..p} -> q` |
| `const`, `comptime`, stage markers | A pipeline runs as far as its inputs are known |
| A syntax for partial application or generics | Supply some keys; supply a type |
| `i32`, `u8`, checked and wrapping operators | `Int` and refinements of it (5.6) |

Two optional assertions exist for programmers who want a guarantee about cost. Neither changes any result.

| Assertion | Meaning | If it does not hold |
| --- | --- | --- |
| `static t` | `t` is evaluated by the compiler | Build error |
| `#[memo]` on a name | That step stays a node of its own in the graph | It always holds; this pins a choice the compiler otherwise makes |

## 5. What types mean

A type denotes a set of values. Everything else about types follows from the set and from the fact that every data value carries one tag.

### 5.1 Denotation

```text
[[ K ]]                = all values with tag K
[[ =v ]]               = { v }
[[ A | B ]]            = [[A]] ∪ [[B]]
[[ T where p ]]        = { x ∈ [[T]] | x -> p evaluates to true }
[[ {:k T …} ]]         = maps m in which each listed key exists and (m -> :k) ∈ [[T]]
[[ {x: A} => B ]]      = functions that map each a ∈ [[A]] into [[ B with x := a ]]
[[ any ]]              = every value
[[ never ]]            = ∅
[[ type ]]             = every type value, including type itself
```

### 5.2 Literals and variables have singleton types

The most precise type of the literal `3` is `=3`, and of a variable `x` is `=x`. Primitive operations state their result exactly, as in Sage:

```text
3      :  =3
x      :  =x
add    :  [a: Rational b: Rational] => (Rational where z -> (z == a + b))     // a + b is [a b] -> add
```

This is also what a pipeline relies on (4.2). After `30 -> n`, the name `n` has the type `=30`: everything about it is known. An input written `n: Int32` has the type `Int32`: only its set is known. Supplying an input and declaring one differ only in how small the set is.

This is what makes "the possible values of an expression" a precise notion: it is the denotation of the expression's synthesized type. Every use then reduces to one inclusion question, `S ⊆ T`.

### 5.3 Tags versus types

Tags say what a value is. Types say which values are allowed. Keeping them apart resolves several problems at once.

| Question | Answer |
| --- | --- |
| Is `IOError` different from `Int`? | Only if declared `tag IOError Int`. Naming a type, `Int -> IOError`, gives the same set |
| Does an optional of an optional collapse? | No. `T -> Optional` is `T -> Some \| None`, so each level keeps its own `Some` |
| What does a case `v: Float64` do on a union at run time? | A tag test. A union of several tags is laid out as a tagged union |
| Which method runs on an `AboveTwo`? | The one for its tag, `Rational`. Behaviour attaches to tags; a refinement adds none |
| Are two maps with the same keys the same kind of thing? | Yes, unless one is tagged. A tag is what makes a `Point` different from any other map with `:x` and `:y` |
| What is `any`? | The largest set. It needs no special rule; a tag test narrows it |

Untagged unions such as `T | None` remain legal. They flatten, as sets do.

### 5.4 Membership, inclusion, identity

**Membership** is about one value. "Is 7 in `AboveTwo`?" Run the predicate on 7.

**Inclusion** is about all values. Let `A` be the multiples of four and `B` the even numbers, each written as a refinement of `Int`. Is `A ⊆ B`? No single value answers that. A test would have to run both predicates on every integer. Inclusion is the prover's job.

**Identity** compares descriptors: the same constructor, applied to equal arguments, with equal captured values.

```text
[0 100] -> Bounded   ≡   [0 100] -> Bounded            // identical

(Int where v -> (v > 2))   ≡   (Int where v -> (v >= 3))
                                                       // not identical, although the sets are equal
```

Identity can say "different" for two descriptions of one set. That is the price of being decidable and usable at run time. Sage compares function values syntactically for the same reason, and GDTL reuses its compile-time equality at run time.

### 5.5 Interfaces and `type : type`

An interface is a type whose members are types, so a bound is a refinement on `type`:

```text
[T: Ord a: T b: T] -> (...): T  -> max
// T: Ord  says T is a member of Ord: a type that has :cmp
```

`type` is a member of itself, as in Sage. A universe hierarchy is unnecessary: it exists to keep a logic consistent when a program of a type counts as a proof. Here proofs come from the prover deciding boolean predicates, so self-membership can only make a type computation loop, and the evaluation budget (section 6.6) bounds that.

### 5.6 Numbers: exact by default, machine types as refinements

There is one exact number tag, `Rational`: fractions of integers of any size. Every numeric literal is one. `Int` is the rationals with denominator one, and the machine-sized integer types are further refinements, all written in the library with the ordinary refinement syntax.

```text
(Rational where v -> (v -> is_whole))                    -> Int
(Int where v -> (-2147483648 <= v && v <= 2147483647))   -> Int32
(Int where v -> (0 <= v && v <= 255))                    -> UInt8
(Int where v -> (0 <= v))                                -> Nat
(Rational where v -> (v != 0))                           -> NonZero
n -> (Int where v -> (0 <= v && v < n))                  -> Index      // valid positions below n
```

#### Exact arithmetic, and obligations in place of checked operators

Arithmetic on exact numbers is exact (5.2). The sum of two `Int32` values is an `Int` somewhere between −2³² and 2³²−2, and whether it is still an `Int32` is an obligation like any other.

| Written | Verdict | Outcome |
| --- | --- | --- |
| `[a: Int32 b: Int32] -> (a + b): Int32` | ? | Compile error: the sum may not fit |
| `[a: Int32 b: Int32] -> (a + b): Int` | ✓ | The exact sum |
| `[Int32, a + b] -> check` | tested | `Int32 \| Mismatch`: what other languages call checked addition |
| `(a + b) -> wrap32` | ✓ | Wrapping addition: `wrap32` is a total library function from `Int` to `Int32` |
| `if n >= 2 then n - 1 …`, with `n: Int32` | ✓ | An `Int32`: the range follows from the fact |
| `[Int32, a + b + c] -> check` | tested | One test for the whole expression, since the intermediate sums are exact |

- **There is no checked, unchecked or wrapping dialect of arithmetic.** There is addition, and there are obligations. The interval reasoning of the edition prover removes the tests wherever ranges are known, and leaves exactly one where they are not.
- **Bounds and division are the same mechanism.** Reading position `i` of a vector asks that `i` be a member of `Index` for its length. `a / b` asks that `b` be a `NonZero`. Each is proven, or tested once in a case.
- **Representation follows the proven range.** A value proven to be an `Int32` occupies 32 bits. The sum of two of them is proven to fit in 64 and is computed there. A refinement never adds bits; for numbers it is what lets the compiler use fewer.
- **No suffixes or conversions between exact types.** `7` has type `=7`, which is inside `Int32`, `UInt8`, `Nat` and `Rational` at once. A value moves between them whenever the inclusion is proven.

#### Floating point, and where exact meets approximate

`Float64` and `Float32` are tags of their own. Their arithmetic rounds, in the way the machine format defines, so they are a different kind of number and not a subset of the exact ones.

| Situation | What happens |
| --- | --- |
| Constants combined with constants: `1000 / 3600` | Exact, by the compiler. The result is the rational 5/18 |
| A known exact number sent where a float is required: `x * 2.5` with `x: Float64` | Promoted automatically. It is rounded once, by the compiler, to the float type required |
| Floats combined with floats at run time | Floating-point operations, in the order written |
| A run-time exact number sent where a float is required | Not automatic: `n -> to_float64`. The rounding is a real operation and is written |
| A run-time float sent where an exact number is required | Not automatic: `x -> exact`, or a rounding function. A float may be infinite or not a number |

Three guarantees follow.

- **Constants never lose precision before they have to.** However long a chain of constant arithmetic is, it is exact, and a float sees only its final value, rounded once.
- **The type you state is the arithmetic you get.** Values declared `Float64` are computed in floating point in the order written. Values declared `Int` or `Rational` are computed exactly. The compiler does not regroup floating-point operations, because `(x * a) * b` and `x * (a * b)` can differ; it may fuse them only where it proves the result identical to the last bit.
- **Exactness does not leak into run time unnoticed.** An exact value with no proven bound needs arbitrary-precision arithmetic when it is not known until run time. That is correct but slow, so the compiler reports each place it happens with an `unbounded_exact` lint. Stating a bounded type, or a float, removes it.

When a literal meets a value whose number type is not yet known, as in a function over any numeric type, the literal stays exact until the type is supplied. No default float type is ever guessed.

### 5.7 Maps: one data structure, and its types

Every composite value is a map from keys to values. Vectors, records, lists, sets, dictionaries and the arguments and results of a call are maps that differ only in what is known about their keys. The notation is Clojure's.

```text
{:x 1.0 :y 2.0}                     // keys :x and :y
[10 20 30]                          // keys 0, 1 and 2: a vector is a map
{:x 1.0 :y 2.0} -> Point            // a tag applied to a map
{:x 5.0 ..p}                        // p with :x replaced; everything else is shared with p
{word 1}                            // a key computed at run time
{(word) (n + 1) ..counts}           // counts with one entry added or replaced

p -> :x                             // a keyword is a function of a map
word -> counts                      // a map is a function of its keys
```

A key that starts with a colon is written in the source. Any other term in key position is computed.

| Familiar thing | As a map |
| --- | --- |
| Tuple, vector | Keys 0, 1, 2, … |
| Record | Keys are keywords |
| List | Keys 0 to n−1, with n not fixed |
| Set | The members are the keys; the values carry nothing |
| Dictionary | Keys of any one type |
| The arguments of a call, and its result | The map on the left of the arrow, and the one that comes out |
| A tagged value | A map with a tag |

#### A map of types is the type of maps

Write types where the values would be, and the map describes every map of that shape. This needs no new construct: types are values, so a map can hold them.

```text
{:x Float64 :y Float64}                // maps that have :x and :y, both Float64
[Int Str]                              // pairs of an Int and a Str
{:name Str :age? Int}                  // :name must exist; :age may be absent, and is an Int if present
{Str Int}                              // every Str key leads to an Int: a dictionary

[K: type V: type] -> ({K V}): type     -> Map     // the collection types are library definitions
T: type -> ({T []}): type              -> Set
```

| Entry in a map type | Says |
| --- | --- |
| `:k T` | Key `:k` must exist, with a value in `T` |
| `:k? T` | Key `:k` may be absent; if present its value is in `T` |
| `K T`, where `K` is a type | Every key that is a member of `K` has a value in `T` |
| Nothing about a key | It may be present, with any value. Map types are open |
| `any never`, written last | No other keys exist. The map type is closed |

Openness is what set semantics gives. Every map with `:x` and `:y` is also a map with `:x`, so `{:x Float64 :y Float64} ⊆ {:x Float64}` holds without a rule for it. The same applies to tags: a tag applied to a map of types, `{:x Float64 :y Float64} -> Point`, is the type of points.

#### Tuples and arrays are one thing

A tuple and an array are both a map by position. They are not two types with a conversion between them. They are one kind of value about which more or less is known, in the same way that a map with keyword keys and a map with computed keys are one kind of value.

```text
[Int Str]                       // two positions: an Int, then a Str
[Float64 Float64 Float64]       // three positions, all Float64
[..Float64]                     // any number of positions, all Float64
[Str ..Int]                     // a Str, then any number of Ints

T: type -> ([..T]): type  -> List      // List is a library name for the third form
```

| What is known | Usually called | Written | Stored as |
| --- | --- | --- | --- |
| The length, and a type per position | Tuple | `[Int Str]` | Fields at fixed offsets |
| The length, and one type for all positions | Fixed-size array | `[Float64 Float64 Float64]` | A flat array |
| One type for all positions; the length only at run time | List, vector, slice | `[..Float64]` | A persistent vector |
| A known start, then any number more | Variadic arguments | `[Str ..Int]` | Fields, then a vector |

- **They include one another as sets do.** `[Float64 Float64 Float64] ⊆ [..Float64]` is proven, so three numbers can be sent wherever a list of numbers is wanted. Nothing is converted, because nothing was different.
- **Length is a fact like any other.** Going the other way needs the length to be known: proven, or tested once in a case such as `p: [Float64 Float64 Float64]`. After that test every position can be read with no bounds test.
- **The same functions work on all of them.** `map`, `fold` and concatenation are written once. Over a vector of known length they are unrolled by the compiler, and by the flattening rule (10.2) each position becomes its own flow. Over one of unknown length they become templates.
- **Arguments by position are this.** `[0 100] -> Bounded` sends a vector of known length, which is why it costs nothing.

#### The types are the spec

Clojure's spec 2 separates a schema, which says what keys mean wherever they travel, from a selection, which says what one context requires. Here both are types, and the second is already written down as a function's inputs.

```text
{:amount? Money :currency? Currency :comment? Str :customer? Customer}  -> OrderInfo

{amount: Money currency: Currency} -> (...): Money  -> price     // needs these two keys
order -> price                                                   // any map that has them will do
```

`OrderInfo` is the schema: every key optional, each with a meaning. The inputs of `price` are a selection: these keys must exist here. Nothing else about the map matters to `price`, which is exactly its footprint in section 10.3. The keys a function requires, the part of its input it depends on, and the edges into its node in the graph are one fact.

#### Arguments and results are maps

```text
{lo: Int hi: Int} -> (...)  -> Bounded       // needs keys :lo and :hi

{:lo 0 :hi 100}  -> Bounded                  // a map with those keys
[0 100]          -> Bounded                  // keys 0 and 1 stand for the inputs in declared order
limits           -> Bounded                  // any map proven to have :lo and :hi; other keys are ignored
{:lo 0}          -> Bounded                  // :hi is missing: not an error, a function still waiting

stats -> summarize -> {total: _ count: _}    // a result taken apart by key
```

There is no argument list as a separate idea, and no multiple-return mechanism. A call sends a map and may get one back.

#### Keys known at compile time, and keys that are not

| What the map's type says about the key | Reading it with `m -> :k` or `k -> m` | Cost |
| --- | --- | --- |
| Required | Allowed | None: a fixed offset |
| Optional, or covered only by a key type | Compile error: the key may be absent |  |
| The same, inside a case that tested for it | Allowed | One test, in the case |
| The same, through the library | `[m k] -> get` yields the value or `Missing` | One lookup |

A key that must exist is an obligation like any other: proven from the type, or tested once in a case. A function that accepts maps with dynamic keys therefore contains the test, and one that declares its keys does not.

```text
row: {Str Str} -> (                                  // any text-to-text map
    row -> (
        r: {:name Str :email Str} => r -> send_welcome,   // one test: both keys exist
        _                         => Skipped,
    )
) -> welcome
```

#### Representation

The structures are Clojure's: wide trees that share everything they can between versions. Which one is used follows from what is proven about the keys, as integer width does in 5.6.

| What is proven | Representation | Reading a key |
| --- | --- | --- |
| Every key is a keyword named in the type, as for arguments, records and tagged values | Fields at fixed offsets; arguments travel in registers | A load |
| Keys 0 to n−1, n known | A flat array | An indexed load |
| Keys 0 to n−1, n not known | A persistent vector: a 32-way tree indexed by position | A few steps down the tree |
| Keys of any kind | A hash array mapped trie: a 32-way tree indexed by pieces of the key's hash | A few steps down the tree |
| Some keys named, others not | Fields for the named keys, plus a trie for the rest | Whichever applies |

- **A changed map shares all untouched subtrees with the original.** `{:x 5.0 ..p}` copies the nodes from the root to `:x` and nothing else.
- **When the original is unique, the change is made in place** (section 9). Clojure asks the programmer to request this with transients; here the uniqueness question answers it.
- **Every tree node carries its identity** (8.3). Two maps are compared, and their differences found, by descending only where identities differ.
- **Keywords cost nothing at run time.** A keyword in the source is resolved to an offset or a precomputed hash by the compiler.

## 6. Static semantics

Typing synthesizes the most precise type of each term, then asks the prover one question per use. Alongside, the compiler evaluates every term whose inputs it already knows.

### 6.1 Contexts

```text
Γ ::= ·  |  Γ, x: T  |  Γ, p        bindings and facts (p is a boolean term)
U ::= a set of bindings known to be unique
```

`Γ` only grows along a path: values do not change, so a fact about a value is never withdrawn. `U` shrinks when a binding is shared and is used only to decide in-place update (section 9).

### 6.2 Judgments

| Judgment | Reads | Borrowed from |
| --- | --- | --- |
| `Γ ⊢ t ⇒ T` | `t` synthesizes type `T` | Bidirectional typing (GDTL) |
| `Γ ⊢ t ⇐ T` | `t` checks against the expected type `T` | Same |
| `Γ ⊢ S ⊆ T ⇝ a` | Inclusion, with verdict `a ∈ {✓, ✗, ?}` | Sage's algorithmic subtyping |
| `Γ ⊨ p ⇝ a` | The fact `p` holds for every value allowed by `Γ` | Sage's theorem-proving judgment |
| `Γ ⊢ t ⇓ r` | Compile-time evaluation: `r` is a value, or a residual term when some input is not yet known | GDTL's two evaluators; partial evaluation |
| `f reads π` | The footprint of `f`: the set of paths `π` into its arguments that a call may read | New; section 10 |
| `U ⊢ unique(x) ⇝ a` | The binding `x` holds the only reference to its value | Flow-sensitive permissions (typestate) |

Verdicts: ✓ proven, ✗ refuted, ? unknown. "Unknown" never means "false".

### 6.3 Key rules

```text
Literal        Γ ⊢ c ⇒ =c

Variable       x: T ∈ Γ
               ─────────────
               Γ ⊢ x ⇒ =x                     (and =x ⊆ T)

Function       Γ, x: A ⊢ t ⇐ B
               ─────────────────────────────────────
               Γ ⊢ x: A -> (t): B  ⇒  {x: A} => B

Application    Γ ⊢ f ⇒ {x: A} => B     Γ ⊢ t ⇐ A
               ────────────────────────────────────
               Γ ⊢ t -> f  ⇒  B with x := t

Narrowing      Γ ⊢ f ⇒ {x: A} => B     Γ ⊢ A′ ⊆ A ⇝ ✓
               ─────────────────────────────────────────
               Γ ⊢ {x: A′} -> f  ⇒  {x: A′} => B with x: A′

Naming         Γ ⊢ t ⇒ S
               ──────────────────────────────────────────
               after  `t -> x`,  the scope is typed under  Γ, x: S

Use            Γ ⊢ t ⇒ S     Γ ⊢ S ⊆ T ⇝ a
               ──────────────────────────────
               a = ✓ :  Γ ⊢ t ⇐ T
               a = ✗ :  error, with the reason
               a = ? :  error "cannot establish"

Case           for the case  `x: T => t`  of  `s -> ( … )`,  with  Γ ⊢ s ⇒ S  and  Γ ⊢ S ⊆ T ⇝ a
               a = ✓ :  the case always fits; later cases are unreachable
               a = ✗ :  the case never fits
               a = ? :  the case is tested at run time
               in every case t is typed under  Γ, x: T

Refinement     Γ ⊢ S ⊆ T ⇝ a     Γ, x: S ⊨ x -> p ⇝ b
               ─────────────────────────────────────────
               Γ ⊢ S ⊆ (T where p) ⇝ a ∧ b

Map            Γ ⊢ Sₖ ⊆ Tₖ ⇝ aₖ   for every key k that T requires, where S gives k the type Sₖ
               ───────────────────────────────────────────────────────────────────────────
               Γ ⊢ S ⊆ T ⇝ the conjunction of the aₖ;   ? for any key S does not prove present

Union          Γ ⊢ S ⊆ A ⇝ ✓   or   Γ ⊢ S ⊆ B ⇝ ✓
               ─────────────────────────────────────
               Γ ⊢ S ⊆ A | B ⇝ ✓

Branch         Γ, p ⊢ t₁ ⇐ T     Γ, ¬p ⊢ t₂ ⇐ T
               ───────────────────────────────────
               Γ ⊢ if p then t₁ else t₂ ⇐ T
```

Application is Narrowing with a singleton: when `A′` is `=v`, nothing is left to wait for and the result is a value. A head with several names narrows them one at a time, in any order.

"Use" is the centre of the system. It covers binding, argument passing, returns and widening. The three-valued conjunction `a ∧ b` is ✗ if either side is ✗, otherwise ? if either is ?, otherwise ✓.

```text
x: Int -> (
    if x > 5 then (
        x: AboveTwo -> y
        // x ⇒ =x.   Is =x ⊆ (Int where v > 2)?
        // =x ⊆ Int: ✓.   Γ = { x: Int, x > 5 } ⊨ x > 2: ✓.   Verdict ✓.
        ...
    ) else (...)
) -> use_value
```

"Use" and "Case" are the same question asked in two places. A use has nowhere to go if the answer is unknown, so it must be proven. A case has the next case.

### 6.4 Two provers with different jobs

- **The edition prover produces the verdicts above.** It is specified, deterministic, and bounded by a step count, never by wall-clock time. It alone decides which programs compile and which lints fire.
- **The optimizer only erases.** Any sound analysis may delete a check it shows redundant. It can never change acceptance.

Edition 1 proves: tag membership and match exhaustiveness; anything settled by compile-time evaluation (6.6); integer intervals and linear arithmetic over the facts in `Γ`; equalities between names; facts stated by the signatures of called functions; one level of unfolding for predicates marked `transparent`. Everything else is `?` by definition.

### 6.5 Editions

A later edition may extend the prover under one rule: every ✓ of edition N is a ✓ of edition N+1. Upgrading never breaks a build.

- A check the new edition proves is erased, and a `redundant_check` lint offers to delete it and its failure arm.
- A check the new edition refutes raises an `always_fails` lint, not an error, because the code already handles the failure.
- Each edition's prover must be a decision procedure for a stated fragment. A heuristic could prove something today and miss it after a refactor.

### 6.6 Evaluation as early as possible

A term is **known** when every identity it reads is known. The compiler evaluates every known term. What remains, the residual program, is exactly the part that depends on inputs.

```text
[0 100]                -> Bounded  -> Percent      // known: evaluated to a descriptor
30                     -> fib      -> k            // known: evaluated to 832040
[0, input -> :limit]   -> Bounded  -> Capped       // partly known: residual
//   becomes  Int where v -> (0 <= v && v <= input -> :limit)
{:lo 0}                -> Bounded  -> AtLeastZero  // partly known on purpose: a function
x                      -> (x + 1)  -> inc          // nothing known: a function
```

The last two lines are the same event. In one, an input happens to arrive late; in the other, the programmer chose to leave it open. Either way the compiler evaluates what it can and keeps the rest, and what it keeps is a function. Partial application, specialization and instantiating a generic are this one rule applied to different inputs.

- **One rule for types and values.** A generic function called with a known type is specialized. Called with a type that arrives at run time, it receives a descriptor. The source is the same.
- **Partial knowledge is used.** In `Capped` the lower bound is folded in and only the comparison with `input.limit` is left for run time.
- **The budget moves work, never meaning.** Compile-time evaluation is bounded by a step count. A known term that exceeds it is left in the residual program and evaluated on first use, with the same result. A `deferred` lint reports it, and `static t` turns it into a build error.
- **It cannot fail by itself.** Following GDTL, an evaluation the compiler cannot finish yields "not known yet", and obligations that depend on it get verdict `?`.
- **It is the same evaluator as section 10.** A result computed by the compiler is an ordinary entry in the store. Constant folding is a memo hit that happened early.

Purity is what makes this sound: evaluating a term earlier cannot change what any other term sees.

### 6.7 Boundaries

| Rule | Effect |
| --- | --- |
| Public signatures are declared, not inferred | An inferred refinement does not become an accidental promise |
| Predicates are opaque across modules unless `transparent` | Callers do not depend on a predicate's body |
| Footprints are inferred and part of a function's compiled interface | Callers can compute memo keys without the callee's body |

### 6.8 Hybrid mode

Inside an item marked `#[hybrid]`, the `?` case of "Use" inserts a trapping check instead of reporting an error, as Sage does everywhere. A lint lists each inserted check. Outside such items nothing is inserted silently.

### 6.9 The fact algebra

The prover is a set of theories. Each theory is a kind of fact with four operations: combine two facts that hold on the same path, merge facts where branches rejoin, carry a fact through an operation, and decide whether one fact implies another. An edition is a list of theories.

| Theory | Facts it holds | Edition |
| --- | --- | --- |
| Tags | Which tags a value may have | 1 |
| Equalities | Which names are the same value. This is the part that unifies | 1 |
| Intervals and linear arithmetic | Ranges of exact numbers, and linear relations between them | 1 |
| Map shape | For each key: present, possibly absent, or unknown; and the type of its value. For vectors, the same per position, plus what is known of the length | 1 |
| Evaluation | Anything settled by running known terms within the budget | 1 |
| Regular languages | That text matches a pattern. Closed under union, intersection, complement and concatenation, with decidable inclusion | Candidate |
| Inserted keys | That one particular computed key is now present in a map | Candidate |
| Bit patterns | Facts about wrapping and masking | Candidate |

The value type inside a map fact is an ordinary type, so the theories nest: `{:age Int32 :address {:zip Str}}` holds a range for `:age` and a key fact one level down. Building a map gives exact knowledge of its keys; `{:x 5.0 ..p}` keeps what is known of `p` and replaces what is known of `:x`; a case on a map type adds presence and type inside its branch.

Regular languages are the clearest example of what a new theory buys. With them, text matching `[a-z]+` is proven to match `[a-z0-9]*`, a text literal is a one-element language, and concatenation of refined texts is refined. Sage's own example of this kind fell back to a runtime cast because its matcher was an ordinary function. Patterns with backreferences or lookaround are not regular and stay outside the theory.

#### What is hard to prove

| Rank | Kind of fact | Why |
| --- | --- | --- |
| 1 | Facts that need induction: the sum of naturals is a natural; a sorted list stays sorted | The prover cannot invent the invariant |
| 2 | Facts about every element: all entries positive, every row has `:name`, no duplicates | They quantify over data of unknown size |
| 3 | Nonlinear arithmetic: whether a product fits a range | Undecidable in general over the integers |
| 4 | Whether one arbitrary predicate implies another | The inclusion problem of 5.4 |
| 5 | Facts about a function received as an input | Only its stated type is known |
| 6 | Relations between values that must survive separate computation: `:lo` at most `:hi` | Merging at branch joins tends to lose relations; across keys they are opaque `where` predicates |
| 7 | Floating point: ranges under rounding, and whether two groupings agree to the last bit | The arithmetic is not the arithmetic of the reals |

Three things in the design reduce the pain. Values never change, so a fact once established is never re-proven. A stated result type does the work of an induction hypothesis: checking a recursive function's body against `: Nat` may assume its own calls return `Nat`. And whatever remains unknown is a test the programmer writes once, at a place of their choosing.

## 7. Elaboration to the Internal language

Elaboration rewrites a Surface program into an Internal one in which every runtime action is spelled out. It is driven by the verdicts and the compile-time evaluation of section 6.

### 7.1 Internal-language forms

The Internal language is Core plus seven forms that never appear in source code. They are written in conventional prefix notation, `form[parameter](argument)`, to keep them visibly apart from source syntax:

```text
check[D](t)                 test membership of t in D;  yields  D | Mismatch
wrap[D](t)                  wrap function t so each result is checked against D
same(t₁, t₂)                identity comparison;  yields  bool
memo[f](t, …)               call f through the store: reuse a matching trace, or run and record
intern(t)                   replace t by the single shared copy of that value
own(t)                      yield t itself if it is unique, otherwise a copy of its top node
box[R](t)  |  unbox[R](t)   store or load a runtime-typed value through provider R
```

### 7.2 Translation

| Surface form | Condition | Internal form | Note |
| --- | --- | --- | --- |
| A use at type `T`: `t: T` anywhere outside a case, or an input sent to a function | ✓ | `t` | Nothing emitted |
|  | ? | none: compile error | In `#[hybrid]`: `check[T](t)!` |
| A case `x: T => …` with a later case | ✓ | Bind `x` | Later cases are unreachable: `redundant_check` lint |
|  | ? | `check[T]`, then branch on the result | The only source of `check` |
|  | ✗ | The case is dropped | `always_fails` lint |
| A case naming a function at a function type, `g: ({x: X} => B)` | ? | `wrap[B]` | `g` then yields `B \| Mismatch` |
| A case `ys: B -> List => …` | ? | `check` on each element | Cost O(n), visible in source |
| Any pipeline | all inputs known | Its value | Evaluated by the compiler (6.6) |
|  | some inputs known | A function specialized to them | Also by the compiler |
| `a -> f`, `f` a memo point | not known | `memo[f](a)` | Key built from `f`'s footprint |
| `a -> f`, `f` not a memo point | not known | A plain call |  |
| `{:k t ..x}` | `x` unique ✓ and not used again | Write into `x`'s memory | No copy, no test |
|  | `x` unique ?, not used again | `own(x)`, then write | One test at run time |
|  | otherwise | Allocate; copy the other fields |  |
| `a == b` | not known | `same(a, b)` | For any values, types included |
| A value whose type arrives at run time | n/a | `box[R]` on store, `unbox[R]` on use |  |
| `t?`, `t!` | n/a | A case on the failure tag | Not specific to checks |

### 7.3 Three consequences

- **A Core program contains no `check` or `wrap`.** Every type pattern in it was proven.
- **Elaboration is deterministic.** Each row depends only on an edition-prover verdict or on bounded evaluation, so the same source always yields the same Internal program.
- **`memo`, `intern` and `own` never change a result.** They decide how much work is done and where a value lives. Removing all of them gives a slower program with the same output.

## 8. Dynamic semantics

Each Internal form has a small evaluation rule. The first three concern obligations; the next three concern identity and reuse.

### 8.1 Checks

```text
check[K](v)                → v          if tag(v) = K
check[=w](v)               → v          if same(v, w)
check[A | B](v)            → v          if check[A](v) or check[B](v) succeeds
check[Refine(D, p)](v)     → v          if check[D](v) succeeds and p(v) → true
check[any](v)              → v
check[D](v)                → Mismatch(site)      in every other case
```

A check tests one value. After it succeeds the value simply has the target type.

### 8.2 Function wrappers

A function cannot be tested in advance, because its results do not exist yet. The check is deferred to each call:

```text
wrap[D](f)   →   x -> (check[D](x -> f))
```

The wrapper's result type includes `Mismatch`, so the deferred failure stays visible in types.

### 8.3 Identity

```text
id(c)               = hash(c)
id(map)             = hash of the identities of its entries, kept in every node of its tree
id(tagged value)    = hash(K, id(what is tagged))
id(function)        = hash(code, id(inputs supplied so far))

same(a, b)          → id(a) = id(b)
intern(v)           → the one shared copy of the value whose identity is id(v)
```

Identity is computed bottom-up and cached in the value, so it costs one pass when a value is first interned and nothing afterwards. Type descriptors are tagged values, so the rule for them is the rule for everything. Functions are compared by code and captured values, never by behaviour.

### 8.4 Memo points

```text
memo[f](a)  →  r      if the store holds a trace of f whose footprint identities all match a
            →  r′     otherwise, where f(a) evaluates to r′;
                      the trace (f, footprint identities, id(r′)) is recorded and r′ is interned
```

Section 10 defines footprints and shows why this rule gives minimal recomputation.

### 8.5 Ownership test

```text
own(v)  →  v                        if v is unique
        →  a copy of v's top node   otherwise
```

`own` never fails and never changes a result. It only decides whether a write that follows can reuse memory.

### 8.6 Failures are values

`Mismatch` is an ordinary tagged value. Nothing unwinds. Two general operators consume any union that contains a failure tag:

- `t?` returns the failure from the enclosing function, whose result type must admit it.
- `t!` stops the program and reports the failure's site.

A failure records the source location of the obligation that produced it. For a wrapped function that is where the wrapper was created.

### 8.7 Which fallback applies when the prover says unknown

| Situation | Needed | Internal form | Cost |
| --- | --- | --- | --- |
| A value into a refined slot | Membership | `check` | One predicate call |
| A list of `A` used as a list of `B` | Inclusion | `check` per element | O(n) on first use; a memo hit afterwards |
| A function yielding `A` used as one yielding `B` | Inclusion, with no value yet | `wrap` | One check per call |
| `if T == U` in generic code | Equality of types | `same` | One comparison; may say "different" for equal sets |

Membership always has a runtime fallback. Inclusion has one only when it can be turned into memberships. Equality of types falls back to identity.

## 9. Values, uniqueness and memory reuse

Nothing in the language modifies a value. The compiler may still reuse a value's memory when that cannot be observed, and the only question it asks can never produce an error.

### 9.1 What purity removes

| Earlier design | Now | Reason |
| --- | --- | --- |
| References, `&mut`, borrows | Gone from the language | A function takes values and returns values |
| Shared handles, trackers, `Conflict` | Gone | Sharing an immutable value needs no bookkeeping and cannot conflict |
| Disjointness of borrowed regions | Gone | Nothing is written through two paths |
| Facts withdrawn after writes | Facts never expire | Values do not change |
| A runtime borrow check that can fail | A uniqueness test that cannot fail | If the value is shared, build the new one elsewhere |
| Rules for threads and suspension | None | No computation can observe another |

### 9.2 The uniqueness obligation

Building a value from an old one, as in `{:x 5.0 ..a}`, raises one question: is `a` unique, and never used again? If so, the new value can be written into `a`'s memory.

| `unique(a)`, and `a` not used again | Result | Cost |
| --- | --- | --- |
| ✓ | Only the listed fields are written, in place | None |
| ? | `own(a)`: one test at run time, then as above or as below | One test |
| ✗, or `a` is used again | A new value is allocated; the other fields are copied | One allocation |

A value is unique from the moment it is built until it is bound to a second name that stays in use, captured by a function, or interned.

```text
v: List(Float64) -> (
    sum(v) -> total
    map(v, x -> (x / total))                 // v is unique and not used again:
): List(Float64) -> normalize                // the result is written into v's memory

{:x 1.0 :y 2.0}  -> a
{:x 5.0 ..a}     -> b                        // a is not used below: b takes over a's memory
```

The meaning of these programs does not mention memory. Reuse is a decision of the compiler that the programmer can rely on but cannot observe.

### 9.3 Shared values change by path copying

An interned value is shared by definition. Building a changed version copies only the nodes on the path from the root to the change; every untouched subtree is reused and keeps its identity.

This is what makes section 10 cheap. After a small change to a large value, almost all of its parts have the same identities as before, so almost every computation over those parts finds its earlier result. The maps and vectors of section 5.7 are wide trees for this reason: replacing one entry among n copies the few nodes on one path and shares all the others.

### 9.4 Parallel evaluation

Two terms with no data dependency may be evaluated in either order or at the same time. No annotation or proof is needed, and the result is the same.

### 9.5 When memory is needed at all

Memory follows from what is proven, like integer width and map layout. Dynamic memory is needed only when the shape or size of a value is not known.

| What is known | Example | Where it lives |
| --- | --- | --- |
| The value | `[1 2]` | Nowhere: a constant |
| Shape and sizes | `[1 x]`, with `x: Int32` | Registers, or the node's slot |
| Shape, with a few possible sizes | `[1 x]`, with `x: Int32 \| Float64` | A slot sized for the largest, plus a tag |
| A proven upper bound | A vector of at most 64 floats; an `Int` in a range | A fixed slot of the maximum size |
| No bound | `[..Float64]`, a map with computed keys, an unbounded `Int`, `any` | Dynamic memory, from a provider |

`[1 x]` never needs an allocator. Its length is known, so after flattening it is two edges, whatever `x` turns out to be.

### 9.6 The graph does lifetimes

The language has no references, so it has no lifetimes to write. A value lives from the node that produces it until the last node that reads it has run. The compiler knows every reader, because readers are edges.

| Place | Holds | Freed | Decided by |
| --- | --- | --- | --- |
| **Slot** | A node's last result, kept so that the next propagation can compare and reuse it | When the node next runs: overwritten in place if the old value is unique, released otherwise | The compiler; laid out statically where sizes are bounded |
| **Propagation arena** | Values produced and fully consumed inside one propagation | All at once, when the propagation settles | The compiler: any edge whose readers all run in the same propagation |
| **Shared tree nodes** | The nodes of persistent maps and vectors, shared between versions | When no slot, store entry or other tree node points to them | A count per node |
| **Store** | Results of dynamic regions, kept across propagations and possibly across runs | By the store's own policy (section 11) | The store provider |

- **Counting is complete.** Values never change and are built before anything can point to them, so they cannot form cycles. A count per tree node frees everything, and no tracing collector is needed.
- **Most counts are never touched.** Where the graph shows a single reader, the uniqueness question of 9.2 is already answered and no count is kept.
- **In the static skeleton, release points are known.** The compiler emits them. Only dynamic regions, where the number of readers depends on data, rely on counts at run time.

### 9.7 Bounds are capacity

A program can run with no dynamic memory at all. It is not a different set of types: it is the ordinary types with bounds proven.

```text
([..Order] where v -> (len(v) <= 64))  -> Orders      // at most 64 orders: 64 inline places
```

Bounds are stated where data enters and carried by the prover from there: `map` keeps a length, `filter` cannot increase it, concatenation adds two. Adding to a bounded vector asks whether there is room, which is proven or tested once in a case like any other obligation.

For a fully static plan, everything that could grow needs a bound:

| What grows | The bound |
| --- | --- |
| A vector or text | A maximum length |
| A map with computed keys | A maximum number of entries |
| An exact number | A range |
| `any` | A closed union in its place |
| Recursion, and instances of a template | A maximum depth or count |

When all of these are bounded, the memory the graph needs is a number the compiler computes, and it emits a fixed layout.

### 9.8 Choosing where unbounded values live

What has no bound needs a memory provider (section 11.5). The choice is attached to the graph, never to a type, because where a value lives cannot change a result.

| Setting | Effect |
| --- | --- |
| No provider | Every value must be bounded. An unbounded one is a compile error naming the value and the unknown that causes it |
| A provider given to `main` | Used for everything unbounded |
| `#[memory(p)]` on a name | That step and what it alone feeds use provider `p` |

Signatures never mention memory. A function written once runs with a heap on a server and with a fixed pool on a microcontroller.

### 9.9 Running out

Running out of memory is the one way a provider could change what a program does, so it is not left implicit.

| Situation | Outcome |
| --- | --- |
| Everything bounded, layout fixed | Cannot happen; proven by the compiler |
| A provider that declares it may run out, such as a fixed pool | The operation that grows a value yields `Exhausted`, a failure to be handled like `Mismatch` |
| A provider that declares it will stop the program instead, such as a general heap | No failure appears in types |

The compiler also produces a memory report: every node that needs dynamic memory, which unknown caused it, and what bound would remove it. It is the receipt for what the program pays.

## 10. The compiled program: a reactive computation graph

Compiling a program produces a graph, not a sequence of instructions. Nodes are computations, edges are the data they read, and running the program means keeping every output consistent with the current inputs while doing as little work as possible, on as many cores as are available.

### 10.1 What compilation produces

The source is already a description of data flow: each pipeline says what goes in, what is computed, and what the result is called. The compiler keeps that structure instead of flattening it.

&#91;embedded content: the graph of section 2.5 · a style change highlighted\]

This is the whole of `report` after compilation. `totals` is not a variable that is assigned and read; it is the edge from `summarize` to its two readers.

| Part of the artifact | Contents |
| --- | --- |
| Input ports | One per part of `main`'s input that some node reads |
| Nodes | A piece of straight-line code, the edges it reads, and a slot holding its last result and that result's identity |
| Edges | From a port or a node to each node that reads it, labelled with the path read |
| Levels | The nodes sorted so that every node comes after everything it reads |
| Templates | Subgraphs that are instantiated while running: one per branch, per recursive call, per element of a collection |
| Preloaded slots | Everything the compiler already evaluated (6.6). Nodes with no unknown input do not exist at run time; only their values do |
| Output ports | The parts of `main`'s result |

### 10.2 From source to graph

| In the source | In the graph |
| --- | --- |
| A key of `main`'s input | An input port |
| A primitive operation, or a call the compiler cannot see into | A node |
| A value passing from one operation to another | An edge |
| A map whose keys are known | Nothing. Each key is its own edge |
| Building such a map, or reading a key from it | Nothing. The edges are simply connected |
| A named function, applied anywhere | Nothing. Its operations are copied into each place it is used |
| A pipeline whose inputs are all known | A constant |
| `if`, a list of cases | A switch: the subgraph of the branch not taken is not computed |
| A call whose function or depth is only known while running, such as `n -> fib` | A call node that instantiates a template on demand |
| `map`, `filter`, `fold` over a collection | One instance of the template per element or subtree |

#### Flattening: one flow per independent result

Functions and maps are how a program is written, not how it runs. After compilation neither exists. What is left is flows: chains of operations from the inputs that matter to one result.

```text
[a: Float64 b: Float64] -> ({:double a * 2, :triple b * 3})  -> scale_both
```

This is written as one function that takes two values and returns two. It compiles to two flows that have nothing to do with each other: `a` to `:double`, and `b` to `:triple`.

| Consequence | Because |
| --- | --- |
| A change to `a` reruns one multiplication | No edge leads from `a` to `:triple` |
| The two multiplications can run on different cores | No path joins them |
| A caller that reads only `:double` never causes `:triple` to be computed | Nothing demands it |
| No map is built and no call is made | The map's keys are known, so it was only ever a pair of edges |

A map with known keys is a bundle of wires, not a box. Passing it to a function, returning it, and reading from it move no data; they say which wire connects to which. Dependencies are therefore tracked per key, never per map and never per function.

The same rule is what makes section 2.7 work. A quantity is a map with `:value` and `:unit`. Every function over quantities keeps the two apart, so after flattening there are two families of flows. The `:unit` flows have only constants as inputs and are folded away entirely, in exact arithmetic. The `:value` flows are the floating-point operations the programmer wrote, plus one multiplication by a factor that was computed exactly and rounded once. Nothing in the library asks for this split.

Flattening stops where the shape of the data is not known until run time: at a map with computed keys, a collection of unknown length, or a recursion of unknown depth. Those become templates (10.8).

### 10.3 Identity and footprints

Two ideas from earlier sections make the graph precise.

- **Identity is change detection.** Every value has a content identity (8.3). A value changed exactly when its identity differs. Slots store identities, so "did this input change?" is one comparison.
- **Footprints are the edges.** The footprint of a node is the set of paths it reads, including through the functions it applies. Since a node can see nothing but its inputs, its result is determined by the values at those paths.

```text
[orders: List(Order) rates: Rates] -> (...): Totals  -> summarize
//   reads   :amount and :currency of every order,  and rates
//   never   :comment or :customer of any order
```

| Footprint | When | In the graph |
| --- | --- | --- |
| **Static** | The paths are fixed by the code | Edges drawn by the compiler |
| **Recorded** | A path depends on a value, as in `(item -> :sku) -> prices` | Edges added while the node runs, and replaced the next time it runs |

A footprint may always be coarser than the truth. That costs extra recomputation and never a wrong answer.

A static footprint is a map type: the keys a node requires of what it is sent (5.7). A function's declared inputs state it, and the compiler infers the rest by following those inputs into the functions they are passed to.

### 10.4 Optimizing the graph

Because nothing has effects, the graph can be rewritten freely. Every rewrite below preserves the outputs.

| Rewrite | What it does | Replaces what other languages call |
| --- | --- | --- |
| Flatten | Dissolve functions and maps with known keys into their operations and edges (10.2) | Inlining, scalar replacement, argument passing, multiple return values |
| Fold | Evaluate nodes whose inputs are known, exactly where the numbers are exact; keep the value | Constant folding, `const`, compile-time execution |
| Specialize | Narrow a subgraph by the facts and inputs known where it is used | Generics, partial application |
| Deduplicate | Merge nodes that apply the same operation to the same edges | Common-subexpression elimination |
| Prune | Remove nodes no output depends on | Dead-code elimination |
| Chain | Fuse a node into its only reader when tracking it separately costs more than rerunning it | The choice of memo points |
| Reuse memory | Let a node write its result over an input no one else reads (section 9) | Mutation |
| Level | Sort nodes by dependency depth | Scheduling |

Flatten runs first and is not optional: it is what makes the graph follow the data instead of the source text. Chain then decides granularity along each flow. Too fine and bookkeeping dominates; too coarse and a small change reruns too much. Chain only ever fuses along a single path. It never joins two flows that could have run or changed independently, since that would invent a dependency. `#[memo]` on a name keeps that step a node of its own.

### 10.5 Reacting to a change

The host does not call the program. It tells the graph that some inputs have new values and receives the outputs that changed.

1. **Submit.** The host supplies new values for any number of input ports as one batch.
2. **Diff.** Each new value is compared with the old by identity, descending only into parts that differ. Ports whose identity is unchanged are dropped from the batch.
3. **Mark.** Starting from the changed ports, every node reachable along edges is marked stale. Marking does no computation.
4. **Settle.** Stale nodes are visited level by level. A node whose input identities all turn out equal to those in its slot is unmarked without running. Otherwise it runs, and its new result identity is compared with the old one. If they are equal, its readers lose that reason to run.
5. **Deliver.** Output ports whose identity changed are handed to the host, as one consistent batch.

The first run is the same procedure with every port changed. An output nobody is observing is not settled until someone asks for it.

### 10.6 Why the work is minimal

Take the graph of section 2.5, drawn above.

| Change | Nodes that run | Why |
| --- | --- | --- |
| Nothing | None | The batch is empty after the diff |
| `style` | `render_table`, then the page | No edge leads from `style` to `summarize` or `find_alerts` |
| A comment on one order | None | No edge is labelled with `orders[*].comment` |
| An amount; totals change | `summarize` for that order's part, then `render_table`, `find_alerts`, the page | The other orders' instances are not marked |
| An amount; totals unchanged | `summarize` for that order's part | Its result has the old identity, so its readers are unmarked |

Three effects are at work:

- **Reach.** Only nodes downstream of a changed port are even looked at.
- **Early cutoff.** A node that reruns and produces an equal value stops the change there.
- **Sharing.** Deduplicated nodes are computed once for all their readers.

**Minimality.** In one propagation a node runs at most once, and only if the identity of something it reads has changed. Work is proportional to the affected part of the graph, not to the size of the program.

### 10.7 Parallel execution

Two nodes with no path between them never need each other's result, so they can run at the same time. The levels of 10.1 make this mechanical: all stale nodes in a level are independent and are handed to a pool of workers together.

- **No locks.** Nodes share no mutable state. Each writes only its own slot.
- **Data parallelism.** The instances of a template over a collection are independent of one another, so `map` over a million elements is a million ready nodes.
- **Determinism.** The outputs do not depend on how many workers there are or which finishes first, because no node can observe another.

In section 2.5, `render_table` and `find_alerts` sit on the same level and run in parallel without the programmer saying so.

### 10.8 Static skeleton, dynamic regions

|  | Static skeleton | Dynamic region |
| --- | --- | --- |
| What | Nodes and edges fixed by the code | Instances of templates: branches, recursion, collection elements, recorded footprints |
| Where results live | One slot per node, addressed directly | The store, keyed by template and input identities (8.4) |
| Cost of reuse | One identity comparison | One lookup |
| Sharing | Fixed by Deduplicate at compile time | Automatic: two instances with the same key are one |

The store is what lets `30 -> fib` run 31 bodies instead of 2.7 million: every recursive call is an instance keyed by its argument. It is also what a persistent or shared store carries between runs and machines (section 11).

### 10.9 Collections

The maps and vectors of section 5.7 are wide trees, and `map`, `filter` and `fold` instantiate their template per subtree. Replacing one entry among n changes the identities along one path from the root (9.3), so only the instances on that path are marked and the rest are untouched. `fold` gets this only for an associative operation.

### 10.10 What may be forgotten

A slot or a store entry may be dropped at any time. The node is then treated as stale the next time it is needed. Forgetting costs a recomputation and nothing else, which makes eviction, bounded memory and starting cold all safe by construction.

### 10.11 Concurrency

The language has no threads, locks, channels or asynchronous functions. A program is a pure graph. Concurrency is what happens underneath it, between its runs, and at the edge where it meets the world, and each of those has a rule.

&#91;embedded content: the loop around the program · two paths back\]

Each turn of the loop is one propagation. Everything that waits, repeats or happens at the same time is in the boxes on either side of the graph, never inside it.

#### Inside a propagation: parallel by construction

| Concern | Answer |
| --- | --- |
| Unit of work | A node, once chaining (10.4) has made it worth scheduling |
| Scheduling | A worker takes any stale node whose inputs have settled; idle workers take work from busy ones |
| Large collections | Split along the nodes of the persistent tree, one subtree per task |
| The same result wanted twice | The second request waits for the first, or helps finish it |
| Memory | Each worker has its own arena. A slot is written only by its own node. Counts on shared tree nodes are atomic only where the graph shows readers on different flows |
| Outcome | The same outputs for any number of workers (property 14) |

#### Between propagations: a succession of snapshots

Time enters the program only as a sequence of input snapshots. Each propagation reads one immutable snapshot and produces the outputs for it. This is Clojure's model of time: a thing that changes is a succession of values that do not.

- **Readers never wait.** An output is a value. Anyone holding it can keep reading while the next one is computed.
- **Changes that arrive during a propagation go into the next batch.** What happens when several arrive depends on the kind of port:

| Port | Carries | If several changes arrive before the graph is free |
| --- | --- | --- |
| **Value** (the default) | The current state of something: a setting, a sensor, a document | Only the latest is used. Intermediate snapshots are skipped |
| **Events** | Occurrences that must each be seen: a click, a message | Kept in order. Each propagation takes the next batch; none are lost |
| **Kept** | State the program carries from one propagation to the next | Only the program writes it |

- **Superseded work is abandoned.** A node has no effects, so it can be stopped at any instruction with nothing to undo. Results it had already finished stay valid in the store.
- **Outputs are delivered as they settle,** each labelled with the snapshot it belongs to. Independent flows do not wait for one another, and a host may rank outputs so that the nodes they need run first.

#### State over time

```text
{clicks: Events(Click) step: Int count: Kept(Int, 0)} -> (
    count + len(clicks) * step  -> next
    {:count next :label render(next)}
): {:count Int :label Text} -> main
```

A kept port is an input whose next value is the output of the same name. The program stays a pure function from one snapshot to the next; the host holds the state between them. A change to a kept port does not start a propagation by itself. It is seen at the next one caused from outside, so a program cannot spin on its own state.

Large state is cheap to keep this way. The new state shares everything it did not change with the old one (9.3), and only flows that read a changed part run.

#### Reading the world without waiting for it

An outside source that answers questions, such as the network, a file system or a clock, is an input shaped like a map. Its keys are the questions and its values are the answers so far.

```text
{http: {Url Response} page: Url} -> (
    http(page) -> (
        Pending       => "loading",
        [body]: Ready => summarize(body),
        [why]: Failed => describe(why),
    )
) -> view
```

`http(page)` reads one key of a map. The read is recorded as part of the footprint (10.3), and the footprint is what the host sees: the program currently depends on this address. A driver starts the request. The value is `Pending` until the response arrives, at which point that one key changes and the flows that read it run.

| What usually needs a mechanism | Here |
| --- | --- |
| Promises, callbacks, `async` and `await` | A case on `Pending` and `Ready` |
| Cancellation | Stop reading the key. A request nothing depends on may be dropped by its driver |
| A timeout | A case that also reads the clock |
| A retry | Read a different key: the request with its attempt number |
| Two requests at once | Read two keys. Drivers work concurrently; the program does not say so |
| Faking the network in a test | Pass an ordinary map |
| Knowing what a function can touch | Its inputs. A function not handed `http` cannot reach the network |

The clock is the same kind of input: `clock(:second)` reads a key that changes once a second, and only a program that reads it is woken.

#### Acting on the world

Reading can be repeated or dropped freely. Sending a message or writing a file cannot. Actions are therefore an output: a map from an identity chosen by the program to a description of the action.

```text
{:send {order_id {:to address :body text}}}
```

A driver performs each key that newly appears, once, and reports progress in an input map with the same keys, read like any other source. Whether "once" means at most once or at least once after a failure is a property of the driver, stated in its type.

#### What cannot go wrong, and what still can

| Hazard | Status | Reason |
| --- | --- | --- |
| Data race | Impossible | Nothing shared is ever modified |
| Deadlock | Impossible | No node waits for another; within a propagation the graph has no cycles |
| A glitch: an output computed from a mix of old and new inputs | Impossible | Nodes run in dependency order on one snapshot (property 13) |
| A bug that cannot be reproduced | Impossible in the program | A recorded sequence of input batches replays to the same outputs, every time |
| A program spinning on its own state | Impossible | Kept ports do not start propagations |
| An event queue growing without limit | Possible | Events may arrive faster than they are handled. Each event port needs a bound and a rule for when it is full (9.7, 9.9) |
| One slow node holding up what depends on it | Possible | Independent flows are unaffected; dependent outputs wait |
| A low-priority output never settling under constant change | Possible | Its work keeps being superseded. Needs a fairness rule |
| An action performed twice | Possible | Depends on the driver's guarantee |

#### Graphs talking to graphs

An output port of one graph can feed an input port of another. Inside one process a value is passed by pointer, since it cannot change. Between machines it is passed by identity, and only the parts the receiver's store lacks are sent. Each graph still sees a succession of snapshots, so nothing above changes.

## 11. Providers

The language fixes what each Internal form means. A library type, called a provider, may supply how two of them are implemented. Providers are trusted runtime code and sit outside the pure language.

### 11.1 Which forms take a provider

| What needs implementing | Provider | Decision |
| --- | --- | --- |
| `memo`, `intern` | `Store` | Open to libraries, with a default |
| Storage for values with no proven bound | `Memory` (11.5) | Open to libraries. With none, unbounded values are compile errors |
| `box` / `unbox`: the layout of a value whose type arrives at run time | `Repr`: boxed with a descriptor by default | Open to libraries, with a default |
| `check` | None: the predicate is the implementation | Closed. A second, hand-optimized checker would have to be shown equal to the predicate |
| `wrap`, `same`, `own` | None | Closed; fixed by the semantics |

### 11.2 The store protocol

```text
interface Store {
    :lookup ({f: Id reads: List(Id)} => (Id | Absent))         // the result identity of a trace
    :record ({f: Id reads: List(Id) result: Id} => [])
    :fetch  ({id: Id} => (Value | Absent))                     // content by identity
    :keep   ({id: Id value: Value} => [])
}
```

**Contract.** `lookup` and `fetch` return only what was recorded or kept under exactly that key. A store may forget anything at any time.

This contract is weak on purpose. A store cannot make a program wrong by losing data, only by returning data that was never stored. Everything about capacity, eviction and location is therefore the provider's free choice.

### 11.3 Stores worth having

| Store | Keeps | Suits |
| --- | --- | --- |
| Bounded, in memory | Recent traces, evicted by age or size | The default for a running program |
| Persistent, on disk | Traces across runs; shared with the compiler | Tools that are run repeatedly on slowly changing inputs; incremental builds |
| Remote, content-addressed | Traces shared between machines | Teams and build farms |
| Empty | Nothing | Tests. A program must give the same output with it |

### 11.4 Division of labour

| The compiler | The store |
| --- | --- |
| Chooses memo points and infers footprints | Holds traces and interned values |
| Evaluates known terms and records them as traces | Serves them to the running program |
| Builds keys from identities | Sees identities, never user types |
| Places `intern` at memo boundaries | Decides what to keep and for how long |

### 11.5 The memory protocol

```text
interface Memory {
    :take  ({size: Nat align: Nat} => (Block | Exhausted))
    :give  ({block: Block} => [])
    :on_exhausted  (Fail | Stop)          // declared, so the compiler knows whether failures reach types
}
```

**Contract.** A block handed out is not handed out again until it is given back. Nothing else is asked.

| Provider | Suits | When full |
| --- | --- | --- |
| None | Programs with every bound proven | Cannot be |
| Fixed pool of equal blocks | Embedded targets. The nodes of persistent maps and vectors are one size, so a pool of that size serves them with no fragmentation | `Exhausted`, visible in types |
| Arena per propagation | Temporaries; the default for the propagation arena of 9.6 | As its backing provider |
| General heap | Servers and desktops | Stops the program |

The compiler decides when each block is taken and given back (9.6). The provider decides only where blocks come from, which is why it can be swapped without touching the program.

## 12. Properties the design must satisfy

These are the theorems a formalization would have to prove. None is proven yet; each names the result it is modelled on. They double as acceptance tests for a prototype.

### About obligations

| # | Property | Statement | Modelled on |
| --- | --- | --- | --- |
| 1 | **Safety** | A well-typed Internal program evaluates to a value, runs forever, or stops at `!` on a failure value. It never reaches an undefined state | Progress and preservation in Sage and the typestate calculi |
| 2 | **Failures are confined** | A failure value can only originate at `check` or `wrap` | The typestate result that only dynamically checked expressions get stuck |
| 3 | **Core has no checks** | A Core program elaborates to a program with no `check` or `wrap` | The gradual typestate language simply extending the static one |
| 4 | **Deterministic acceptance** | Whether a program compiles, and what it elaborates to, depends only on the source and the edition | The typestate paper's requirement of deterministic typing |
| 5 | **Edition monotonicity** | If edition N accepts a program, so does edition N+1, and the two Internal programs differ only by erased checks | The static gradual guarantee in GDTL |
| 6 | **Erasure is invisible** | Replacing `check[D](t)` by `t` where membership holds changes no result | Sage's requirement that the prover be sound for evaluation |
| 7 | **Precision in hybrid mode** | Making an annotation in a `#[hybrid]` item more precise changes behaviour only by failing earlier | The dynamic gradual guarantee in GDTL |

### About time and reuse

| # | Property | Statement | Modelled on |
| --- | --- | --- | --- |
| 8 | **Purity** | The output of `main` is a function of its input. No term can observe the order or moment of another's evaluation | The premise of every result below |
| 9 | **Stage is invisible** | A term evaluated by the compiler has the value it would have had at run time | GDTL's agreement between its two evaluators; partial evaluation |
| 10 | **Reuse is invisible** | With any store that honours its contract, including the empty one, a program produces the same output | Correctness of builds in Build Systems à la Carte |
| 11 | **Consistency** | After each propagation the outputs equal what evaluating `main` from scratch on the current inputs would give | From-scratch consistency in incremental computation, as in Adapton |
| 12 | **Minimality** | In one propagation a node runs at most once, and only if the identity of something it reads changed | Minimality and early cutoff in Build Systems à la Carte |
| 13 | **No glitches** | A node runs only after everything it reads has settled, and the host sees outputs only as one consistent batch | Dependency-ordered change propagation |
| 14 | **Parallel determinism** | The outputs do not depend on the number of workers or the order in which independent nodes finish | A consequence of property 8 |
| 15 | **Graph rewrites preserve meaning** | Each rewrite of section 10.4 leaves every output unchanged | A consequence of property 8 |
| 16 | **Memory reuse is invisible** | Replacing every in-place write by copy-then-write changes no result | Uniqueness arguments for flow-sensitive permissions |
| 17 | **Placement is invisible** | Which memory provider holds a value changes no result, except by an `Exhausted` failure where the provider declares one | The same argument as property 10 |
| 18 | **No leaks, no early frees** | Every block taken is given back after its last reader has run, and not before | Values cannot form cycles; readers are the edges of the graph |
| 19 | **Compile-time evaluation is total** | The compiler's evaluation of any term ends, with a value or a residual term | Totality of approximate normalization in GDTL |

Properties 10 to 12 hold relative to the store contract of section 11, and to identities not colliding.

### About concurrency

| # | Property | Statement | Modelled on |
| --- | --- | --- | --- |
| 20 | **Snapshot consistency** | Every delivered output is the value `main` gives for one input snapshot, and is labelled with it | Consistency, extended over time |
| 21 | **Events are not lost or reordered** | Every event on an event port is included in exactly one snapshot, in arrival order | The contract of an event port |
| 22 | **Skipping is invisible for values** | For value ports, the outputs delivered are a subsequence of those a propagation per change would have produced | Follows from outputs being a function of the current snapshot |
| 23 | **Abandoning is safe** | Stopping a node at any point leaves the graph able to settle the next snapshot correctly | Property 8: a node has nothing to undo |
| 24 | **Replay** | Feeding the same sequence of snapshots to the same program yields the same sequence of outputs | Property 8, applied to each snapshot in turn |
| 25 | **No races, no deadlocks** | No execution of the runtime's schedule can produce either | By construction: no shared mutable state, and no node waits on a node |

## 13. Discussion: design decisions

Each row is a point where the design could have gone another way, with the direction taken and the main reason.

### Obligations

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 1 | What happens when the prover says unknown? | The test must be a match arm with another arm to fall to; the library's `check` yields `T \\| Mismatch` | Costs and failure points are visible |
| 2 | Are checks ever inserted silently? | Only inside `#[hybrid]` items, with a lint listing them | Prototyping is supported without hiding costs elsewhere |
| 3 | Who decides acceptance? | A specified edition prover; other analyses only erase | Builds do not depend on solver heuristics or timeouts |
| 4 | How does the prover improve? | Editions that only add proofs; `redundant_check` and `always_fails` lints | Upgrades never break builds and remove checks over time |
| 5 | What gives values a kind? | Tags, one per value | Fixes dispatch, layout, nested `Optional`, and nominal versus alias |
| 6 | How are types compared? | Inclusion by the prover; identity like any other value | Decidable, cheap, the same in both phases |
| 7 | Is there a universe hierarchy? | No; `type : type` | Proofs come from predicates, so only termination is at stake |
| 8 | What do public signatures expose? | Declared types; predicates opaque unless `transparent` | Implementation details do not become promises |

### Time and reuse

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 9 | Are effects allowed? | No. The language is pure; inputs and outputs pass through `main` | Reuse, early evaluation and parallelism are all sound without analysis |
| 10 | Who decides what runs at compile time? | Nobody: every known term is evaluated. `static` only asserts it | One rule for types and values; no `const` dialect of the language |
| 11 | How is change modelled? | The compiled program is a graph. The host submits changed inputs; the graph marks what is affected, settles it in dependency order, and delivers changed outputs | Work is proportional to what changed, not to the program. Nothing reactive appears in the source |
| 12 | How is a change detected? | By content identity | Gives early cutoff and deduplication with no extra mechanism |
| 13 | What does a result depend on? | Its footprint, inferred statically and recorded where it depends on values | Unread parts of an argument cause no recomputation |
| 14 | How fine is the graph? | One flow per independent result, then chained by the compiler on cost; pinned by `#[memo]` | The choice affects cost only, so the compiler may make it |
| 15 | What replaces borrowing? | Nothing in the language. The compiler asks one uniqueness question, and its unknown case allocates | Memory reuse without any way to fail and without mutation-like syntax |
| 16 | Who implements the store? | A provider with a deliberately weak contract | Eviction, persistence and sharing become free choices |
| 17 | What does reflection see? | What the calling module can name | Encapsulation holds |

### Syntax

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 18 | What is a function? | A pipeline with an input still open: `x -> (x + 1)` | No function keyword and no second concept. It is the evaluation rule of 6.6 written down |
| 19 | How is an input declared? | By using a name that is not bound, on the left of an arrow | No parameter list. The cost: a misspelt name becomes an input, and is caught by type at its next use instead of by name |
| 20 | How are naming and typing written? | Separately. `->` names; `: T` states the type of the term before it | Each mark has one meaning. `30: Int32 -> n` reads in order: value, type, name |
| 21 | How is data written? | Clojure's notation: `{:k v}` for maps, `[a b]` for maps by position, `:k` for keywords | Familiar, compact, and keywords are visibly different from names, so a computed key needs no extra mark |
| 22 | How is computation delimited? | Parentheses | Braces went to data. Parentheses for code and braces for maps is also Clojure's division |
| 23 | How is a map read? | By applying it: `m -> :k`, or `k -> m` | Keywords and maps are functions, so no field or index syntax is needed |
| 24 | How is a function partially applied, specialized or instantiated? | By sending a map with only some of its keys, or with an input left open at a narrower type | Currying with named arguments, for free |
| 25 | How does the arrow tell applying from naming? | By position: only the last step of a statement names | No extra symbol. A statement that names nothing is rejected as wasted work |
| 26 | How is a value tested against a type? | Only by a typed name in a list of cases. No cast operator | A test is a branch |
| 27 | How is a value changed? | It is not. `{:k t ..old}` builds a new one | The syntax says what the semantics does |
| 28 | What are the number types? | One exact tag, `Rational`; `Int`, `Int32` and the rest are refinements defined in the library. Floats are separate tags | Overflow, bounds and division checks become ordinary obligations; width follows the proven range |
| 29 | What stays a keyword of the language? | `tag`, `interface`, `impl`, `if then else` | `tag` is the one thing that creates new kinds of value; the others await a design in the same style |

### Data

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 30 | What is the composite data structure? | One: the map. Vectors, records, lists, sets, arguments and results are maps | One literal, one way to read, one set of operations. Arguments and data are the same thing |
| 31 | How is a map's type written? | As a map of types: `{:k T}`, with `:k?` for an optional key and a type in key position for keys known only by their type | Types are values, so no constructor is needed. The types are the spec |
| 32 | Are map types open or closed? | Open; closed by a final `any never`, and by tags | It is what sets give, and it lets a function require only the keys it reads |
| 33 | What happens when a key might be missing? | Key presence is an obligation: proven from the type, or tested once in a case | The same mechanism as overflow and bounds |
| 34 | How are maps stored? | Clojure's persistent trees, chosen by what is proven about the keys; flat fields when every key is a known keyword | Sharing between versions; no cost at all for records and arguments |

### Numbers and flattening

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 35 | What is a numeric literal? | An exact rational. It becomes a float only where one is required, rounded once by the compiler | Constant arithmetic never loses precision, and no default float type is guessed |
| 36 | May the compiler regroup floating-point arithmetic? | No, unless the result is proven identical | The type you state is the arithmetic you get |
| 37 | Can exact arithmetic end up running at run time? | Yes, when asked for. An exact value with no proven bound is reported by a lint | Correct by default, with the slow case made visible instead of forbidden |
| 38 | What is the unit of compilation and of dependency? | The flow: one chain of operations per independent result. Functions and known-key maps dissolve | A function that computes two unrelated things is two computations. Change, parallelism and demand all follow the data |
| 39 | Does a value that is half constant need special support? | No. Its constant keys are separate flows and fold away | Units of measure, tagged dimensions and similar patterns cost nothing without any dedicated feature |

### Shorthands

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 40 | Are operators special? | No. `a + b` is shorthand for `[a b] -> add`, and likewise for the rest | Operators become ordinary named functions, found by tag, so user types get them the ordinary way |
| 41 | Is there a prefix call? | Yes, as shorthand: `f(a)` is `a -> f` | Arrows read well for steps and badly for nesting |
| 42 | How tightly does the arrow bind? | Loosest of all | With calls available for nesting, a whole expression should flow along an arrow without parentheses |

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 43 | Are tuples and arrays different types? | No. Both are maps by position; a tuple is a vector whose length and positions are known | The same split as compile-time and run-time keys: one value, more or less known about it |

### Memory

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 44 | Who decides how long a value lives? | The graph. A value lives until its last reader has run; readers are edges | No lifetimes in the language, and no collector at run time |
| 45 | How are shared values freed? | A count per tree node, kept only where the graph cannot show a single reader | Immutable values cannot form cycles, so counting is complete |
| 46 | How does a program avoid dynamic memory? | By proving bounds. The same types, bounded, are stored inline | No parallel set of fixed-capacity types; "no heap" is checked by building without a provider |
| 47 | Where is the allocator chosen? | On the graph: at `main`, or on a name. Never in a type | Placement cannot change a result, so it should not appear in signatures |
| 48 | What if memory runs out? | Proven impossible when everything is bounded; otherwise a visible `Exhausted` failure or a declared stop | The one observable effect of a provider is made explicit |

### Concurrency

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 49 | What concurrency constructs does the language have? | None | A pure graph can be scheduled by the runtime; anything the programmer wrote would only constrain it |
| 50 | How does time enter? | As a succession of immutable input snapshots, one per propagation | Clojure's model of time. Readers never wait, and every output belongs to one snapshot |
| 51 | What if inputs change faster than the graph settles? | Value ports keep the latest; event ports keep all, in order; stale work is abandoned | The two honest answers, chosen per port instead of globally |
| 52 | Where does state live? | In kept ports: an output fed back as the next snapshot's input | The program stays a pure function; state is visible, shared structurally, and replayable |
| 53 | How is asynchronous input read? | As a key of a map-shaped input, whose value is pending until it arrives. Reading the key is the subscription | No `async`, no callbacks; cancellation is ceasing to read; tests pass a plain map |
| 54 | How does the program act on the world? | By describing actions in an output map keyed by identity; a driver performs each new key | Acting stays outside the pure graph, and "once" has a place to be defined |
| 55 | How is access to the world controlled? | By what a function is handed. Sources are inputs like any other | Capabilities fall out of purity |

### Realization

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 56 | Standalone language or embedded? | Embedded in Rust, as a macro | The impure half of every program already has a good language. The graph needs a host, and Rust's ownership matches the generated code |
| 57 | Translate to equivalent Rust, or compile inside the macro? | Compile inside the macro; emit low-level Rust for the finished graph | Refinements, types as values and flattening cannot be expressed in Rust's own type system |
| 58 | What crosses the boundary? | Rust types only. Basic Rust types map one to one to edge types | The graph is usable from Rust without wrappers, and the boundary is exactly where static meets dynamic |
| 59 | Where are inputs tested? | In the generated setter, when the port's type is refined | One test at the door, visible as a `Result` in the Rust signature |
| 60 | What is salsa used for? | The compiler's own incrementality, and the store for dynamic regions. Not the static skeleton | It already provides memoization with recorded reads, early cutoff and interning |

| # | Question | Direction | Main reason |
| --- | --- | --- | --- |
| 61 | How is the compiler packaged? | As a library, with the macro, a build script, a lint command and editor tooling as front doors | A macro alone cannot warn, cannot see other invocations, and starts cold; the same compiler behind several doors covers each gap |
| 62 | Does the syntax depend on whitespace? | No. Three grammar rules make maps, vectors, typed names and calls unambiguous as bare tokens | A macro receives tokens, not text |

### What this revision gave up

Shared mutable handles, borrow trackers and the `Conflict` failure are gone. They existed to make aliased mutation safe, and a pure language has no aliased mutation. The idea behind trackers, that libraries implement runtime machinery behind a fixed contract, now applies to stores.

## 14. Related work

Five lines of work meet in this design. The first three concern obligations; the last two concern time and reuse.

| Work | What it establishes | What this design adopts | Where it departs |
| --- | --- | --- | --- |
| [Sage](https://www.schemeworkshop.org/2006/06-freund.pdf) (Gronski, Knowles, Tomb, Freund, Flanagan, 2006) | Refinements, first-class types and a top type can share one checker whose subtype query answers proven, refuted or unknown | Three-valued verdicts; terms and types in one grammar; singleton types for literals and variables; `type : type`; bounded compile-time evaluation; cast rules as the model for `check` and `wrap` | Sage inserts casts silently and a failed cast halts. Here each unknown is an explicit union |
| [Foundations of Typestate-Oriented Programming](http://www.cs.cmu.edu/~aldrich/papers/toplas14-typestate.pdf) (Garcia, Tanter, Wolff, Aldrich, 2014) | Permissions can be enforced statically at no runtime cost, and dynamically by tracking them | The three-layer presentation; flow-sensitive tracking, here of uniqueness; deterministic typing; a static language that pays nothing | That work is about objects whose state changes. With no mutation, permissions reduce to a single uniqueness question |
| [GDTL](https://arxiv.org/pdf/1906.06469) (Eremondi, Tanter, Garcia, 2019) | A language that computes types needs a compile-time evaluator that is approximate but total, and a run-time one that is exact | The two evaluators; "not known yet" as a legitimate compile-time result; one equality for both phases; bidirectional typing; the gradual guarantees | GDTL lets `?` stand for any term. Here there is no implicit unknown outside hybrid mode |
| [Build Systems à la Carte](https://www.microsoft.com/en-us/research/uploads/prod/2018/03/build-systems-a-la-carte.pdf) (Mokhov, Mitchell, Peyton Jones, 2018) | Build systems differ in how they schedule tasks and how they decide a task is up to date; minimality and early cutoff are properties to aim for | The vocabulary of traces, minimality and early cutoff; dependencies discovered while running; a store that holds results, so they can be shared between machines | That framework describes tools outside a language, with tasks named by keys. Here every function call is a potential task and keys are derived from identities |
| [Adapton](https://people.mpi-sws.org/~hammer/adapton-pldi2014.pdf) (Hammer, Khoo, Hicks, Foster, 2014) | Incremental computation can be demand-driven: only what an observer asks for is recomputed, and results are reusable outside their original context | Its two phases, marking what a change may affect and then recomputing only what is demanded; memoized results that are reused wherever the same call recurs | Adapton exposes mutable input cells and explicit thunks. Here inputs are plain arguments and there is nothing to force |

Four lessons shaped the design more than the rest:

- **Static code must pay nothing.** The typestate paper shows the fully static language needs no runtime bookkeeping.
- **Runtime checks force determinism.** Once behaviour depends on a check, typing must have one answer. This is why acceptance rests on a specified prover.
- **Unknown is a result of analysis, never an error by itself.** Sage and GDTL both return "don't know" and carry on.
- **If results are keyed by content, cutoff comes for free.** A recomputed value that equals the old one has the old key, so nothing downstream needs to be told.

The data model follows Clojure. Its persistent maps and vectors, wide trees that share structure between versions, are taken as they are, with one change: updating in place when a value is unique replaces the explicit transients. The split between a schema whose keys are all optional and a selection that states what one context requires comes from the [spec-alpha2](https://github.com/clojure/spec-alpha2/blob/0a96d224df8ff5ba0a59a46a8387173585799476/README.md) work. Here a selection is a function's inputs, and it is inferred as the function's footprint. This paragraph rests on general knowledge of Clojure and on its community's discussion of spec 2, not on a paper read for this document.

## 15. Open questions and build order

### Open questions

- [ ] **Actions and their guarantees.** Section 10.11 has actions performed by drivers, once per new key. How a driver states at-most-once or at-least-once in its type, and how a program recovers after a crash between performing an action and recording it, is not designed.
- [ ] **Specifying the edition prover.** Rules on paper or a reference implementation? The fragment and step budget must be exact enough that two compilers agree on every program.
- [ ] **The memo-point cost rule.** "Cheaper to run than to look up" needs a definition that is stable across compiler releases, or performance will shift unexpectedly.
- [ ] **Identity collisions.** Properties 10 to 12 assume distinct values have distinct identities. Choose between a hash strong enough to rely on and a comparison on every match.
- [ ] **Footprint precision.** How far static inference should go through data structures and higher-order functions before falling back to recorded or whole-argument footprints.
- [ ] **Pressure and fairness.** An event port that fills needs a rule: refuse, drop the oldest, or merge. An output that is always superseded needs a guarantee that it eventually settles. Neither is specified.
- [ ] **Store growth.** Default eviction policy, and how the compiler decides which of its traces ship with the program.
- [ ] **Non-associative folds.** Operations that cannot be split by subtree fall back to O(n) work after a change.
- [ ] **A formal model.** Sections 6 to 8 are informal. Properties 1, 2, 9 and 10 need a calculus.
- [ ] **Function wrappers.** `wrap` stacks if applied repeatedly. It needs a collapsing rule and worked blame examples.
- [ ] **Surface syntax.** The arrow, the type colon, computations in parentheses and Clojure's data notation are decided. Still open: whether a definition's name at the far end of a long computation is easy enough to find; whether inputs introduced by an unbound name need a visual cue in editors; and whether `interface` and `impl` can be expressed as maps of function types and ordinary bindings.

* [ ] **Typed names beside keywords.** `{lo: Int}` and `{:lo Int}` are told apart by grammar, not by spacing (4.1), but they still look alike. Clojure's prefix for type hints, `^Int lo`, remains an alternative if this proves error-prone in use.
* [ ] **Parentheses do two jobs.** They delimit a computation and they group. `x -> (x + 1)` and `(n - 1) -> fib` read differently only by which side of the arrow they are on.
* [ ] **Order of entries.** A map with keyword or hashed keys has no inherent order. Folding over one needs either a fixed key order or an operation for which order does not matter.
* [ ] **Where maps stop.** Numbers, keywords and functions are not maps. Whether text is a map from positions to characters is undecided.
* [ ] **Positions and names together.** Keys 0 and 1 stand for a function's inputs in declared order. What a map means that supplies both `0` and `:lo` needs a rule.
* [ ] **Closing a map type.** A final `any never` is exact but obscure. A clearer spelling may be wanted.
* [ ] **Namespaced keywords.** Clojure qualifies keywords, as in `:order/amount`, so that a key means the same thing everywhere. Whether keys here are global, qualified by module, or scoped by tag is undecided, and it decides how far "the types are the spec" can go.

- [ ] **Exact numbers beyond rationals.** Unit systems need π, and some need roots. Whether the exact tag grows a symbolic part, as yadc's `Exact` does with powers of ten and of π, or such constants stay floats, is undecided.
- [ ] **When exactness is ambiguous.** A literal that meets a number of unknown type stays exact until the type is supplied. In a function over runtime-chosen number types that could mean exact arithmetic at run time. Whether to require the type to be stated there, instead of only linting, is open.
- [ ] **Flattening and code size.** Copying a function's operations into every use trades size for precision of dependencies. A threshold beyond which a function stays a call node, and what that costs in reactivity, needs measuring.

* [ ] **Bounding the graph itself.** A fixed memory layout needs bounds on recursion depth and on how many instances of a template are live. These are harder to prove than bounds on length, and have no counterpart in fixed-capacity collection libraries.
* [ ] **Moving between places.** A value that leaves the propagation arena for a slot or the store is copied or handed over. The rule for which, and how its cost appears in the memory report, is not written.
* [ ] **Slots and memory pressure.** Every node keeps its last result so the next propagation can compare. For large values that doubles peak memory. Whether a node may keep only the identity and recompute on demand needs a policy.
* [ ] **`Repr` and `Memory`.** One says how a runtime-typed value is laid out, the other where its bytes come from. They may be one provider.

- [ ] **More than one propagation at a time.** Snapshots are immutable, so two propagations on different snapshots could overlap, each with its own slots. That would help under heavy load and costs memory. Serial propagation is assumed for now.
- [ ] **Declaring ports.** `Events(T)` and `Kept(T, start)` appear in `main`'s inputs as if they were types. Whether they are types, or a separate description handed to the host, is open.
- [ ] **Sources that are not question and answer.** A map of requests fits lookups. Streams such as a socket or a log tail fit event ports. Something bidirectional and stateful, like a database transaction, fits neither cleanly.
- [ ] **Distributed graphs.** Passing values by identity between machines is described in one paragraph. Ordering, failure of a peer and partial delivery are not.

* [ ] **Graph names and Rust names.** A name in a graph may refer to a Rust function or type at the macro's call site. The rule for which names are the graph's own and which are Rust paths, and how a clash is reported, is not written.
* [ ] **Graphs across crates.** How a library of graph definitions is published and reused when one macro invocation cannot see another.
* [ ] **Rust traits and `interface`.** Whether behaviour for opaque Rust types comes from Rust traits, and what that leaves for `interface` to do.
* [ ] **Identity for Rust values.** Content identity needs hashing and equality. Floats, and types that offer neither, need a rule: bitwise, by a supplied function, or "always changed".
* [ ] **Build time.** Running a prover and an interpreter inside every expansion, and how much a persisted cache recovers.

### Build order

1. A pure core: tags, set types, singleton types for literals, three-valued verdicts with a prover that knows only tags and constants.
2. Elaboration to the Internal language with `check`; the `?` and `!` operators.
3. Facts in `Γ`; intervals and linear arithmetic; a second toy edition to exercise the lints.
4. Identities and `same`; an in-memory store; `memo` with whole-argument footprints.
5. Compile-time evaluation of every known term through that store; residual programs; type functions and dependent signatures fall out of this step.
6. Static footprints; then recorded footprints. Then the static graph: slots, levels, marking and settling, followed by the parallel scheduler and the Merge and Split rewrites.
7. Uniqueness: in-place update, `own`.
8. Persistent maps and vectors, representation chosen from the proven keys, with per-subtree `map` and `fold`.
9. The `Store` interface opened to libraries; a persistent store shared by compiler and program.
10. Runtime-known types with `Repr`, `wrap`, and reflection over descriptors.

Steps 1 to 3 give a refinement-typed pure language and test properties 3 to 6. Steps 4 to 6 deliver the scenario of section 2.5 and test properties 9 to 15. Step 7 tests property 16.

### Sources

- Gronski, Knowles, Tomb, Freund, Flanagan. [Sage: Hybrid Checking for Flexible Specifications](https://www.schemeworkshop.org/2006/06-freund.pdf). Scheme and Functional Programming Workshop, 2006.
- Garcia, Tanter, Wolff, Aldrich. [Foundations of Typestate-Oriented Programming](http://www.cs.cmu.edu/~aldrich/papers/toplas14-typestate.pdf). ACM TOPLAS 36(4), 2014.
- Eremondi, Tanter, Garcia. [Approximate Normalization for Gradual Dependent Types](https://arxiv.org/pdf/1906.06469). ICFP 2019.
- Mokhov, Mitchell, Peyton Jones. [Build Systems à la Carte](https://www.microsoft.com/en-us/research/uploads/prod/2018/03/build-systems-a-la-carte.pdf). ICFP 2018.
- Hammer, Khoo, Hicks, Foster. [Adapton: Composable, Demand-Driven Incremental Computation](https://people.mpi-sws.org/~hammer/adapton-pldi2014.pdf). PLDI 2014.

## 16. Realization: embedded in Rust

The language is not a standalone language. It is a pure, reactive sublanguage that lives inside a Rust program, delivered as a procedural macro. Rust is the host of section 10.11: the world, the drivers, and everything impure.

### 16.1 The shape

```rust
graph! {
    {orders: List(Order) rates: Rates style: Style} -> (
        [orders rates]  -> summarize     -> totals
        [totals style]  -> render_table  -> table
        totals          -> find_alerts   -> alerts
        {:table table :alerts alerts} -> Page
    ): Page -> report
}

let mut g = Report::new();
g.set_orders(orders);              // Vec<Order>
g.set_rates(rates);
g.set_style(style);
let page: &Page = g.settle().page();   // one propagation

g.set_style(new_style);
g.settle();                        // runs render_table and nothing else
```

The macro turns one graph into one Rust type. Its input ports are setters, its outputs are getters, and `settle` is a propagation.

### 16.2 Two ways to build it

|  | Translate into equivalent Rust | Our compiler inside the macro, Rust as the back end |
| --- | --- | --- |
| Idea | Map each construct to a Rust one: a function to `fn`, a type to a Rust type, a refinement to a wrapper | Run the whole compiler of sections 6 to 10 during expansion, and emit low-level Rust for the finished graph |
| Who checks obligations | rustc's type system, as far as it can be made to | Our prover |
| Refinements, types as values, partial knowledge | Mostly inexpressible; pushed into const generics and trait tricks | Native |
| Flattening and folding | Hoped for from the optimizer | Done, by rule, before any Rust exists |
| What rustc sees | Code shaped like the source | Slots, straight-line node bodies, a propagation routine |

The second is the direction. The first is the route every unit library, yadc included, is forced down, and its limits are the reason this design exists.

| Done by the macro | Left to rustc |
| --- | --- |
| Parsing, with errors placed on the offending tokens | Machine code and low-level optimization |
| Verdicts: the edition prover (6.4, 6.9) | Layout of the generated structs |
| Evaluating every known term, with its own interpreter (6.6) | Evaluating known calls to Rust `const fn`, emitted as constants |
| Flatten, fold, specialize, deduplicate, chain, level (10.4) | Checking the generated code's ownership: a unique value is an owned one, and `own` is the standard make-unique operation on a counted pointer |
| Choosing representations from what is proven (5.6, 5.7, 9.5) | Linking against the user's types and functions |

### 16.3 Where salsa fits

[Salsa](https://docs.rs/salsa/=0.28.1/) is a Rust framework for incremental computation: inputs, memoized "tracked" functions that record what they read, interning, and backdating when a recomputed result is unchanged. It assumes its functions are pure. It has two possible roles here.

| Role | Fit |
| --- | --- |
| Inside the compiler. Parsing, proving, evaluating and flattening become queries, so an edit to one definition re-proves only what depends on it | Strong. This is what salsa is built for. A macro expansion starts from nothing each time, so its optional persistence would be needed to carry results from one build to the next |
| At run time, as the store for dynamic regions: templates, recursion, collections (10.8) | Strong. Tracked functions are memo points, per-field tracking is a footprint, backdating is early cutoff, interning is `intern` |
| At run time, for the static skeleton | Not needed. Generated slots and levels are cheaper than a general database |

Two differences need reconciling. Salsa is pull-based with one revision counter, where section 10.5 marks forward and then settles. And a salsa setter records a change without comparing old and new, where section 10.5 diffs by identity first; the generated setters would compare and call salsa only for what differs.

### 16.4 The boundary: Rust types in, Rust types out

Every input and output of a graph is a Rust type. Ordinary Rust types correspond one to one with what flows on edges.

| Rust | In the graph |
| --- | --- |
| `i8` to `i64`, `u8` to `u64`, `usize` | `Int` refined to that range: `Int32`, `UInt8`, and so on |
| `f32`, `f64` | `Float32`, `Float64` |
| `bool` | `true \| false` |
| `String`, `&str` | `Str` |
| `(A, B)`, `[T; N]` | A vector of known length: `[A B]`, `[T T …]` |
| `Vec<T>`, `&[T]` | `[..T]` |
| `Option<T>` | `T -> Some \| None` |
| `Result<T, E>` | `T \| E`, with `E` a failure |
| `HashMap<K, V>`, `BTreeMap<K, V>` | `{K V}` |
| A struct or enum declared in the graph with `tag` | A tagged map, or a union of tags. The macro emits the Rust type |
| Any other Rust type that can be compared and hashed | An opaque value. It can be carried, compared and handed to Rust functions, not looked inside |

The Rust side is the dynamic and impure side. A value that enters through an input port is by definition not known at compile time, so the boundary is exactly where static meets dynamic.

- **A plain input port is an infallible setter.** `set_style(Style)`.
- **A refined input port is where the test goes.** An input declared as `Bounded(0, 100)` gets `set_limit(i32) -> Result<(), Mismatch>`. The check the graph would otherwise need is made once, at the door, and its failure is visible in the Rust signature.
- **Event ports are pushed to,** `push_click(Click)`, and kept ports are read, `count()`.
- **Outputs are borrowed from slots.** `settle` reports which outputs changed.

### 16.5 Rust code as nodes and as drivers

| Rust code | Role | Rules |
| --- | --- | --- |
| A deterministic function with no effects, marked for the graph | A node | The compiler cannot see inside. Its footprint is its whole argument, it is never flattened, and only its signature supplies facts. Purity is the author's promise, as in salsa |
| The same, and a `const fn` | A node that can fold | A call with known inputs is emitted as a Rust constant. Verdicts never depend on its value |
| Anything that reads or changes the world | A driver | Never called from inside the graph. It implements a source or performs actions (10.11), from ordinary Rust |

### 16.6 What embedding changes in earlier sections

| Earlier | Now |
| --- | --- |
| `main`, and a host protocol to be designed | A generated Rust type: setters, `settle`, getters |
| Drivers as an abstract idea | Ordinary Rust code that owns the graph |
| Providers as interfaces of the language: `Store`, `Memory`, `Repr` | Rust traits. `Memory` is a Rust allocator; counted tree nodes are counted pointers; the propagation arena is a bump allocator |
| Uniqueness as a special obligation | Largely Rust ownership, applied to generated code |
| `interface` and `impl` | Open. Rust traits already do this job for opaque types |
| A toolchain of its own | Cargo, rustc's error reporting, and the editor support that macros get |

### 16.7 The costs of living in a macro

| Constraint | Consequence |
| --- | --- |
| The input must be Rust tokens | The syntax of section 4 does tokenize: brackets balance, and `->`, `=>`, `:`, `..`, `?`, `!` and `#[…]` are Rust tokens |
| Tokens carry no whitespace | Handled in the grammar. Section 4.1 has three rules that make maps, vectors, typed names and calls unambiguous without spacing |
| A macro sees only its own tokens | It cannot inspect a Rust type defined elsewhere. Types the graph looks inside must be declared in the graph and exported to Rust; Rust-defined types stay opaque |
| One invocation cannot see another | A graph is compiled whole. Sharing definitions between graphs or crates means sharing source for the macro to read, not compiled items |
| Expansion starts from nothing | The compiler's own incrementality needs a cache on disk (16.3) |
| Known terms are evaluated during the build | The step budget of 6.6 is also a build-time budget |
| A macro can raise errors, not warnings | The `redundant_check`, `always_fails`, `deferred` and `unbounded_exact` lints need another channel, such as a cargo subcommand running the same compiler |

The compiler is best written as a plain Rust library with the macro as one front door. The same library can then serve a build script for graphs kept in their own files, a lint command, and editor tooling.

### 16.8 Architecture

The compiler is a library. The macro, a build script, a lint command and editor tooling are four ways into it. Crate names are placeholders.

| Crate | Contains | Used by |
| --- | --- | --- |
| `graph-syntax` | Rust tokens to a syntax tree, with spans kept for error messages | Everything below |
| `graph-compiler` | A salsa database whose queries are the stages listed below. Its result is a description of the finished graph | The macro, the build script, the lint command, editors |
| `graph-codegen` | Graph description to Rust tokens: the struct, its slots, setters, `settle`, getters | The macro, the build script |
| `graph-macros` | `graph!` and the derives. A thin wrapper | User crates |
| `graph-runtime` | What generated code calls: persistent maps and vectors, identity hashing, the scheduler, the store, the memory traits | User crates |
| `cargo-graph` | Lints, the memory report, a picture of the compiled graph | Developers |

The compiler's stages, each a query keyed by definition so that an edit reruns only what depends on it:

1. Tokens to definitions.
2. Names: which are bound, which are inputs, which are Rust paths.
3. Types and obligations for every term (6.3).
4. Verdicts, one query per theory of the edition (6.9).
5. Evaluation of known terms, by an interpreter with a step budget (6.6).
6. Flattening into flows (10.2).
7. Fold, deduplicate, prune, chain, level (10.4).
8. Representations, from what was proven (5.6, 5.7, 9.5).
9. Emission.

What stage 9 produces for the graph of 16.1, in outline:

```rust
pub struct Report {
    orders: Vector<Order>, rates: Rates, style: Style,          // input ports
    totals: Slot<Totals>, table: Slot<Table>, alerts: Slot<Alerts>,   // one slot per node
    stale: u8,                                                  // one bit per node
}

impl Report {
    pub fn set_style(&mut self, v: Style) {
        if identity(&v) != identity(&self.style) {
            self.style = v;
            self.stale |= TABLE;                // only what reads style
        }
    }
    pub fn settle(&mut self) -> Changed { /* level by level; compare identities; clear bits */ }
    pub fn page(&self) -> &Page { /* borrowed from the slots */ }
}
```

No interpreter, graph walker or dynamic dispatch exists at run time for the static skeleton. The graph has been compiled into the shape of the struct and the body of `settle`.

### 16.9 A first slice

The smallest thing that tests the central claims, in the order to build it. It replaces the first steps of section 15's build order; the later steps follow as written there.

1. `graph!` over straight-line pipelines. Ports of `i32`, `f64`, `bool` and tuples. Pure Rust functions as opaque nodes.
2. The generated struct: setters that compare identities, stale bits, `settle` in level order. Acceptance: the `report` graph reruns only `render_table` when `style` changes.
3. Literals as exact rationals, evaluation of known terms, folding.
4. Maps with known keys, and flattening. Acceptance: the quantity example of section 2.7 compiles to one division and one multiplication, with no unit in the generated code.
5. Tags, cases and typed names, with a prover that knows tags and constants. Refined ports with fallible setters.
6. Intervals and the `Int32` family. Acceptance: the overflow table of section 5.6.
