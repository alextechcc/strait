//! A unit converter. The whole application (what the page looks like, what it remembers,
//! and what each event does to it) is the graph below. Rust only carries events in and
//! HTML out: `graph-html` knows how to render the nodes and how to talk to htmx.
//!
//! Run it with `cargo run -p htmx-demo` and open http://127.0.0.1:8080.

use graph::graph;
use graph_html::{Event, Node};

graph! {
    include "../graph-html/html.graph";

    // ---- units: an exact scale to the base unit, a dimension, and names -----------------
    // A type declared as data: every unit is this struct with its four fields said, and
    // the scale of every unit must be above zero.
    Unit: { scale: > 0, dim: Str, short: Str, long: Str };

    meter:      { scale: 1,          dim: "length", short: "m",   long: "meters",      ..Unit };
    kilometer:  { scale: 1000,       dim: "length", short: "km",  long: "kilometers",  ..Unit };
    centimeter: { scale: 1 / 100,    dim: "length", short: "cm",  long: "centimeters", ..Unit };
    mile:       { scale: 1609.344,   dim: "length", short: "mi",  long: "miles",       ..Unit };
    foot:       { scale: 0.3048,     dim: "length", short: "ft",  long: "feet",        ..Unit };
    inch:       { scale: 0.0254,     dim: "length", short: "in",  long: "inches",      ..Unit };
    second:     { scale: 1,          dim: "time",   short: "s",   long: "seconds",     ..Unit };
    minute:     { scale: 60,         dim: "time",   short: "min", long: "minutes",     ..Unit };
    hour:       { scale: 3600,       dim: "time",   short: "h",   long: "hours",       ..Unit };
    kilogram:   { scale: 1,          dim: "mass",   short: "kg",  long: "kilograms",   ..Unit };
    pound:      { scale: 0.45359237, dim: "mass",   short: "lb",  long: "pounds",      ..Unit };

    // The units a value on the page can have, in the order the page lists them, and the
    // set of them: a type here, an enum in Rust.
    all_units: [meter, kilometer, centimeter, mile, foot, inch, second, minute, hour, kilogram, pound];
    AnyUnit: { of: all_units, ..one_of }.is;

    // The unit with this short name, or `otherwise`.
    unit_named: { short: Str, otherwise: AnyUnit, is: {
        of: [all_units, otherwise, { found: _, u: _, is: match short == u.short { true => u, false => found } }],
        ..fold
    }.is };

    // ---- the answer -----------------------------------------------------------------------
    // The dimension check and every conversion factor are worked out by the compiler, for
    // each pair of units; what runs is one multiplication.
    answer: { amount: Str, from: AnyUnit, into: AnyUnit,
        is: match ({ of: { of: amount, ..text.trim }.is, ..text.parse_float }.is) {
            { of: x, ..Some } => match from.dim == into.dim {
                true => { kind: "p", attrs: [{ name: "class", value: "result", ..attr }.is], children: [{
                    of: { of: ["{} {} = {:.4} {}", x, from.short, x * (from.scale / into.scale), into.short], ..format }.is,
                    ..txt
                }.is], ..el }.is,
                false => { kind: "p", attrs: [{ name: "class", value: "result error", ..attr }.is], children: [{
                    of: { of: ["{} measure {}, {} measure {}.", from.long, from.dim, into.long, into.dim], ..format }.is,
                    ..txt
                }.is], ..el }.is,
            },
            _ => { kind: "p", attrs: [{ name: "class", value: "result error", ..attr }.is],
                      children: [{ of: "Enter a number.", ..txt }.is], ..el }.is,
        },
    };

    // ---- a definition, looked at instead of run ------------------------------------------
    // How a value depends on what is not known yet can be read as data, `v.graph`, and a
    // struct with fields not yet known is such a value. The drawing is ordinary code in
    // html.graph. The unit arithmetic is gone from the picture: the compiler already folded
    // it into one constant.
    trip: {
        km: Float64, hours: Float64,
        speed: km / hours,
        mph: speed * (kilometer.scale / mile.scale),
        fast: speed > 100.0,
    };
    trip_graph: trip.graph;

    // ---- the view -------------------------------------------------------------------------
    // A choice of unit: a `select` that sends its value as the event `event`.
    unit_choice: { event: Str, chosen: AnyUnit, is: {
        kind: "select",
        attrs: [{ name: "name", value: "value", ..attr }.is, { name: "aria-label", value: event, ..attr }.is,
                ..{ event: event, trigger: "change", target: "app", ..on }.is],
        children: { of: [all_units, { u: _, is: {
            kind: "option",
            attrs: [{ name: "value", value: u.short, ..attr }.is,
                    { name: "selected", value: match ({ of: [u, chosen], ..same }.is) { true => "true", false => "false" }, ..attr }.is],
            children: [{ of: { of: ["{} ({})", u.long, u.short], ..format }.is, ..txt }.is],
            ..el
        }.is }], ..map }.is,
        ..el
    }.is };

    // ---- state: what the page remembers, and what an event does to it -------------------
    // One event arrives per request. Each of `amount`, `from` and `into` is kept from settle
    // to settle, and `next` says what each will be after this one.
    converter: {
        events: { of: Event, ..Events }.is,
        amount: { of: [Str, "1"], ..Kept }.is,
        from:   { of: [AnyUnit, kilometer], ..Kept }.is,
        into:   { of: [AnyUnit, mile], ..Kept }.is,
        next: match events {
            [] => { amount: amount, from: from, into: into },
            [e, ..] => {
                amount: match e.name { "amount" => e.value, _ => amount },
                from: match e.name {
                    "from" => { short: e.value, otherwise: from, ..unit_named }.is,
                    "swap" => into,
                    _ => from,
                },
                into: match e.name {
                    "into" => { short: e.value, otherwise: into, ..unit_named }.is,
                    "swap" => from,
                    _ => into,
                },
            },
        },
        view: [..Node],
        view: { kind: "main", attrs: [{ name: "id", value: "app", ..attr }.is], children: [
            { kind: "h1", attrs: [], children: [{ of: "Unit converter", ..txt }.is], ..el }.is,
            { kind: "div", attrs: [{ name: "class", value: "row", ..attr }.is], children: [
                // typing replaces only the answer, so the field keeps its focus
                { kind: "input",
                  attrs: [{ name: "name", value: "value", ..attr }.is, { name: "value", value: next.amount, ..attr }.is,
                          { name: "inputmode", value: "decimal", ..attr }.is, { name: "aria-label", value: "amount", ..attr }.is,
                          ..{ event: "amount", trigger: "input changed delay:150ms", target: "answer", ..on }.is],
                  children: [], ..el }.is,
                { event: "from", chosen: next.from, ..unit_choice }.is,
                { kind: "button", attrs: { event: "swap", trigger: "click", target: "app", ..on }.is,
                  children: [{ of: "⇄", ..txt }.is], ..el }.is,
                { event: "into", chosen: next.into, ..unit_choice }.is,
            ], ..el }.is,
            { kind: "div", attrs: [{ name: "id", value: "answer", ..attr }.is],
              children: [{ amount: next.amount, from: next.from, into: next.into, ..answer }.is], ..el }.is,
            { kind: "p", attrs: [{ name: "class", value: "muted", ..attr }.is],
              children: [{ of: "The page and its state are a pure graph; this HTML is its output.", ..txt }.is], ..el }.is,
            { kind: "h2", attrs: [], children: [{ of: "A definition, looked at instead of run", ..txt }.is], ..el }.is,
            { kind: "pre", attrs: [], children: [{
                of: "trip: {\n    km: Float64, hours: Float64,\n    speed: km / hours,\n    mph: speed * (kilometer.scale / mile.scale),\n    fast: speed > 100.0,\n};",
                ..txt
            }.is], ..el }.is,
            { steps: trip_graph, ..graph_view }.is,
            { kind: "p", attrs: [{ name: "class", value: "muted", ..attr }.is], children: [{
                of: { of: ["The picture has {} boxes. kilometer.scale / mile.scale is not one of them: the compiler folded it into the constant 0.6214.",
                           { of: trip_graph, ..len }.is], ..format }.is,
                ..txt
            }.is], ..el }.is,
        ], ..el }.is,
    };
    export converter as Converter;
}

/// The application, as the UI library wants it: an event in, the view out.
fn app() -> impl FnMut(Option<Event>) -> Vec<Node> {
    let mut graph = Converter::new(ConverterInputs {});
    move |event| {
        if let Some(e) = event {
            graph.push_events(e);
        }
        graph.settle().view().to_vec()
    }
}

fn main() -> std::io::Result<()> {
    let addr = std::env::args().nth(1).unwrap_or_else(|| "127.0.0.1:8123".into());
    graph_html::serve(&addr, "Unit converter", app())
}

#[cfg(test)]
mod tests {
    use super::*;
    use graph_html::{respond, Request};

    fn post(app: &mut dyn FnMut(Option<Event>) -> Vec<Node>, body: &str, target: &str) -> String {
        let req = Request { method: "POST".into(), path: "/event".into(), target: Some(target.into()), body: body.into() };
        respond("t", &req, app).body
    }

    #[test]
    fn the_page_is_the_graphs_output() {
        let mut app = app();
        let page = respond("Unit converter", &Request { method: "GET".into(), path: "/".into(), target: None, body: String::new() }, &mut app).body;
        assert!(page.contains("<main id=\"app\">") && page.contains("htmx.org"), "{page}");
        assert!(page.contains("<option value=\"km\" selected>kilometers (km)</option>"), "{page}");
        assert!(page.contains("1 km = 0.6214 mi"), "{page}");
        assert!(page.contains("hx-vals=\"{&quot;event&quot;:&quot;amount&quot;}\""), "{page}");
        // the graph of `trip`, drawn by ordinary code in the UI library
        assert!(page.contains("<svg class=\"graph\"") && page.contains(">km</text>") && page.contains(">÷</text>"), "{page}");
        assert!(page.contains(">0.6214</text>") && !page.contains("1609"), "the unit arithmetic is folded: {page}");
    }

    #[test]
    fn events_change_the_state_kept_in_the_graph() {
        let mut app = app();
        // typing replaces only the answer
        assert_eq!(post(&mut app, "event=amount&value=10", "answer"), "<div id=\"answer\"><p class=\"result\">10 km = 6.2137 mi</p></div>");
        // the amount is remembered when a unit changes
        let html = post(&mut app, "event=into&value=m", "app");
        assert!(html.starts_with("<main id=\"app\">") && html.contains("10 km = 10000.0000 m"), "{html}");
        assert!(html.contains("<option value=\"m\" selected>"), "{html}");
        // swapping exchanges the two units
        let html = post(&mut app, "event=swap&value=", "app");
        assert!(html.contains("10 m = 0.0100 km"), "{html}");
        // a unit of another dimension is an answer too, not a crash
        let html = post(&mut app, "event=into&value=kg", "answer");
        assert!(html.contains("class=\"result error\"") && html.contains("meters measure length, kilograms measure mass."), "{html}");
        // what is not a number says so; an unknown unit changes nothing
        assert!(post(&mut app, "event=amount&value=ten", "answer").contains("Enter a number."));
        let html = post(&mut app, "event=into&value=parsec", "app");
        assert!(html.contains("<option value=\"kg\" selected>"), "{html}");
    }
}
