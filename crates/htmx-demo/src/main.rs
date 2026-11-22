//! A unit converter, rendered as HTML and driven by htmx.
//!
//! The units and the conversion are the program below, in the book's notation
//! (`Language.md`): each unit is a known struct, `AnyUnit` is the choice of them (an `enum` in
//! Rust), and `answer` works out whether two units measure the same thing and the converted
//! amount. The dimension check and every conversion factor are worked out by the compiler,
//! for each pair of units; what runs is one multiplication. It is a smaller units model than
//! the book's case study (section 11, `crates/graph/examples/units/units.graph`): a dimension
//! is a name and a unit a scale, which is all a converter needs.
//!
//! The Rust side keeps the state, reads a number from the text typed, and builds the page
//! with `graph-html`. A page built by the program itself is the `reactive_page` example
//! (`cargo run -p graph --example reactive_page`); the page library in the book's notation
//! is `crates/graph-html/html.graph`.
//!
//! Run it with `cargo run -p htmx-demo` and open the address it prints.

use graph_html::{Attr, Close, Event, Node, Open, Text};

graph::graph! {
    // ---- units: an exact scale to the base unit, a dimension, and names -----------------
    meter:      { short: "m",   long: "meters",      dim: "length", scale: 1 };
    kilometer:  { short: "km",  long: "kilometers",  dim: "length", scale: 1000 };
    centimeter: { short: "cm",  long: "centimeters", dim: "length", scale: 1 / 100 };
    mile:       { short: "mi",  long: "miles",       dim: "length", scale: 1609.344 };
    foot:       { short: "ft",  long: "feet",        dim: "length", scale: 0.3048 };
    inch:       { short: "in",  long: "inches",      dim: "length", scale: 0.0254 };
    second:     { short: "s",   long: "seconds",     dim: "time",   scale: 1 };
    minute:     { short: "min", long: "minutes",     dim: "time",   scale: 60 };
    hour:       { short: "h",   long: "hours",       dim: "time",   scale: 3600 };
    kilogram:   { short: "kg",  long: "kilograms",   dim: "mass",   scale: 1 };
    pound:      { short: "lb",  long: "pounds",      dim: "mass",   scale: 0.45359237 };

    // The units a value on the page can have: a choice of structs, an `enum` in Rust.
    AnyUnit: meter | kilometer | centimeter | mile | foot | inch | second | minute | hour | kilogram | pound;

    // The names of a unit, for the page.
    names: { u: AnyUnit, short: u.short, long: u.long, dim: u.dim };

    // ---- the answer -----------------------------------------------------------------------
    answer: { amount: Float64, from: AnyUnit, into: AnyUnit,
        same_dim:  from.dim == into.dim,
        converted: amount * (from.scale / into.scale),
    };

    // what Rust sees
    export answer;
    export AnyUnit;
    export centimeter;
    export foot;
    export hour;
    export inch;
    export kilogram;
    export kilometer;
    export meter;
    export mile;
    export minute;
    export names;
    export pound;
    export second;
}

/// Every unit, in the order the page lists them.
const ALL: [AnyUnit; 11] = [
    AnyUnit::Meter(Meter {}),
    AnyUnit::Kilometer(Kilometer {}),
    AnyUnit::Centimeter(Centimeter {}),
    AnyUnit::Mile(Mile {}),
    AnyUnit::Foot(Foot {}),
    AnyUnit::Inch(Inch {}),
    AnyUnit::Second(Second {}),
    AnyUnit::Minute(Minute {}),
    AnyUnit::Hour(Hour {}),
    AnyUnit::Kilogram(Kilogram {}),
    AnyUnit::Pound(Pound {}),
];

/// The names of a unit, read from the program.
fn names_of(u: AnyUnit) -> (String, String, String) {
    let mut g = Names::new(NamesInputs { u });
    let s = g.settle();
    (s.short().to_string(), s.long().to_string(), s.dim().to_string())
}

// ------------------------------------------------------------------------------ the page

fn attr(name: &str, value: &str) -> Attr {
    Attr {
        name: name.into(),
        value: value.into(),
    }
}

fn el(kind: &str, attrs: Vec<Attr>, children: Vec<Vec<Node>>) -> Vec<Node> {
    let mut out = vec![Node::Open(Open {
        kind: kind.into(),
        attrs: attrs.into_iter().collect(),
    })];
    out.extend(children.into_iter().flatten());
    out.push(Node::Close(Close));
    out
}

fn txt(s: &str) -> Vec<Node> {
    vec![Node::Text(Text(s.into()))]
}

/// htmx: on `trigger`, post this element's value as the event `event`, and replace the
/// element whose id is `target` with its new self.
fn on(event: &str, trigger: &str, target: &str) -> Vec<Attr> {
    vec![
        attr("hx-post", "/event"),
        attr("hx-vals", &format!("{{\"event\":\"{event}\"}}")),
        attr("hx-trigger", trigger),
        attr("hx-target", &format!("#{target}")),
        attr("hx-swap", "outerHTML"),
    ]
}

/// What the page remembers from one event to the next.
struct State {
    amount: String,
    from: AnyUnit,
    into: AnyUnit,
    answer: Answer,
}

impl State {
    fn new() -> State {
        let (from, into) = (AnyUnit::Kilometer(Kilometer {}), AnyUnit::Mile(Mile {}));
        State {
            amount: "1".into(),
            from,
            into,
            answer: Answer::new(AnswerInputs {
                amount: 1.0,
                from,
                into,
            }),
        }
    }

    fn unit_named(short: &str) -> Option<AnyUnit> {
        ALL.into_iter().find(|u| names_of(*u).0 == short)
    }

    fn apply(&mut self, e: &Event) {
        match e.name.as_str() {
            "amount" => self.amount = e.value.clone(),
            "from" => self.from = Self::unit_named(&e.value).unwrap_or(self.from),
            "into" => self.into = Self::unit_named(&e.value).unwrap_or(self.into),
            "swap" => std::mem::swap(&mut self.from, &mut self.into),
            _ => {}
        }
    }

    fn answer_view(&mut self) -> Vec<Node> {
        let (fs, fl, fd) = names_of(self.from);
        let (is, il, id) = names_of(self.into);
        let p = |class: &str, text: String| el("p", vec![attr("class", class)], vec![txt(&text)]);
        let shown = match self.amount.trim().parse::<f64>() {
            Ok(x) => {
                self.answer.set_amount(x);
                self.answer.set_from(self.from);
                self.answer.set_into(self.into);
                let s = self.answer.settle();
                if s.same_dim() {
                    p("result", format!("{x} {fs} = {:.4} {is}", s.converted()))
                } else {
                    p(
                        "result error",
                        format!("{fl} measure {fd}, {il} measure {id}."),
                    )
                }
            }
            Err(_) => p("result error", "Enter a number.".into()),
        };
        el("div", vec![attr("id", "answer")], vec![shown])
    }

    fn unit_choice(&self, event: &str, chosen: AnyUnit) -> Vec<Node> {
        let mut attrs = vec![attr("name", "value"), attr("aria-label", event)];
        attrs.extend(on(event, "change", "app"));
        let options = ALL
            .into_iter()
            .map(|u| {
                let (short, long, _) = names_of(u);
                let selected = if u == chosen { "true" } else { "false" };
                el(
                    "option",
                    vec![attr("value", &short), attr("selected", selected)],
                    vec![txt(&format!("{long} ({short})"))],
                )
            })
            .collect();
        el("select", attrs, options)
    }

    fn view(&mut self) -> Vec<Node> {
        let mut input = vec![
            attr("name", "value"),
            attr("value", &self.amount),
            attr("inputmode", "decimal"),
            attr("aria-label", "amount"),
        ];
        // typing replaces only the answer, so the field keeps its focus
        input.extend(on("amount", "input changed delay:150ms", "answer"));
        let row = el(
            "div",
            vec![attr("class", "row")],
            vec![
                el("input", input, vec![]),
                self.unit_choice("from", self.from),
                el("button", on("swap", "click", "app"), vec![txt("⇄")]),
                self.unit_choice("into", self.into),
            ],
        );
        let answer = self.answer_view();
        el(
            "main",
            vec![attr("id", "app")],
            vec![
                el("h1", vec![], vec![txt("Unit converter")]),
                row,
                answer,
                el(
                    "p",
                    vec![attr("class", "muted")],
                    vec![txt("The units and the conversion are a program in the book's notation; the factor for each pair of units is worked out by the compiler.")],
                ),
            ],
        )
    }
}

/// The application, as the UI library wants it: an event in, the view out.
fn app() -> impl FnMut(Option<Event>) -> Vec<Node> {
    let mut state = State::new();
    move |event| {
        if let Some(e) = event {
            state.apply(&e);
        }
        state.view()
    }
}

fn main() -> std::io::Result<()> {
    let addr = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:8123".into());
    graph_html::serve(&addr, "Unit converter", app())
}

#[cfg(test)]
mod tests {
    use super::*;
    use graph_html::{respond, Request};

    fn post(app: &mut dyn FnMut(Option<Event>) -> Vec<Node>, body: &str, target: &str) -> String {
        let req = Request {
            method: "POST".into(),
            path: "/event".into(),
            target: Some(target.into()),
            body: body.into(),
        };
        respond("t", &req, app).body
    }

    #[test]
    fn the_page() {
        let mut app = app();
        let page = respond(
            "Unit converter",
            &Request {
                method: "GET".into(),
                path: "/".into(),
                target: None,
                body: String::new(),
            },
            &mut app,
        )
        .body;
        assert!(
            page.contains("<main id=\"app\">") && page.contains("htmx.org"),
            "{page}"
        );
        assert!(
            page.contains("<option value=\"km\" selected>kilometers (km)</option>"),
            "{page}"
        );
        assert!(page.contains("1 km = 0.6214 mi"), "{page}");
        assert!(
            page.contains("hx-vals=\"{&quot;event&quot;:&quot;amount&quot;}\""),
            "{page}"
        );
    }

    #[test]
    fn events_change_the_state() {
        let mut app = app();
        // typing replaces only the answer
        assert_eq!(
            post(&mut app, "event=amount&value=10", "answer"),
            "<div id=\"answer\"><p class=\"result\">10 km = 6.2137 mi</p></div>"
        );
        // the amount is remembered when a unit changes
        let html = post(&mut app, "event=into&value=m", "app");
        assert!(
            html.starts_with("<main id=\"app\">") && html.contains("10 km = 10000.0000 m"),
            "{html}"
        );
        assert!(html.contains("<option value=\"m\" selected>"), "{html}");
        // swapping exchanges the two units
        let html = post(&mut app, "event=swap&value=", "app");
        assert!(html.contains("10 m = 0.0100 km"), "{html}");
        // a unit of another dimension is an answer too, not a crash
        let html = post(&mut app, "event=into&value=kg", "answer");
        assert!(
            html.contains("class=\"result error\"")
                && html.contains("meters measure length, kilograms measure mass."),
            "{html}"
        );
        // what is not a number says so; an unknown unit changes nothing
        assert!(post(&mut app, "event=amount&value=ten", "answer").contains("Enter a number."));
        let html = post(&mut app, "event=into&value=parsec", "app");
        assert!(html.contains("<option value=\"kg\" selected>"), "{html}");
    }
}
