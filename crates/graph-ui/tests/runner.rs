//! A runner as a notebook's first cell would write it, driven by lines of JSON.

use graph_ui::{answer, serve, Interface, Runner, Ui};

#[derive(Interface, Debug, Clone, Copy, PartialEq)]
enum Mode {
    Heat,
    Cool,
    Off,
}

#[derive(Interface, Debug, PartialEq)]
struct Out {
    fahrenheit: f64,
    on: bool,
    label: String,
}

#[derive(Interface, Debug, Default)]
struct App {
    runs: u32,
    warmest: Option<f64>,
}

#[graph_ui::runner(state)]
impl App {
    fn run(&mut self, celsius: f64, mode: Mode, name: &str, samples: &[u8]) -> Out {
        assert!(celsius > -273.15, "colder than absolute zero");
        self.runs += 1;
        self.warmest = Some(self.warmest.map_or(celsius, |w| w.max(celsius)));
        Out {
            fahrenheit: celsius * 1.8 + 32.0,
            on: mode == Mode::Heat && celsius < 20.0,
            label: format!("{name}: {} samples", samples.len()),
        }
    }
}

#[test]
fn the_parameters_of_run_are_the_inputs() {
    let names: Vec<&str> = App::inputs().iter().map(|(n, _)| *n).collect();
    assert_eq!(names, ["celsius", "mode", "name", "samples"]);
    // a parameter by reference is described by what owns it
    assert_eq!(App::inputs()[2].1, Ui::Str { pattern: None });
    assert_eq!(App::inputs()[3].1, Ui::list(u8::interface()));
    assert_eq!(App::output(), Out::interface());
    // an input not given starts at its type's Default, when it has one (`Mode` has none)
    let starts: Vec<Option<String>> = App::starts().into_iter().map(|s| s.map(|j| j.to_string())).collect();
    assert_eq!(starts, [Some("0".into()), None, Some("\"\"".into()), Some("[]".into())]);
    assert_eq!(App::state_ui(), Some(App::interface()));
}

#[test]
fn a_run_a_line() {
    let mut app = App::default();
    let d = answer(&mut app, r#"{"op":"describe"}"#).to_string();
    assert!(d.starts_with(r#"{"ok":true,"inputs":[["celsius",{"kind":"float","type":"f64"}],["mode",{"kind":"enum","name":"Mode","variants":[["Heat",{"kind":"unit"}],"#), "{d}");
    assert!(d.contains(r#""starts":[[0],null,[""],[[]]]"#), "{d}");
    let run = |app: &mut App, inputs: &str| answer(app, &format!(r#"{{"op":"run","inputs":{inputs}}}"#)).to_string();
    assert_eq!(
        run(&mut app, r#"{"celsius":10,"mode":"Heat","name":"hall","samples":[1,2]}"#),
        r#"{"ok":true,"output":{"fahrenheit":50,"on":true,"label":"hall: 2 samples"},"state":{"runs":1,"warmest":{"some":10}}}"#
    );
    // the struct keeps its state from run to run
    assert_eq!(
        run(&mut app, r#"{"celsius":25.5,"mode":"Off","name":"","samples":[]}"#),
        r#"{"ok":true,"output":{"fahrenheit":77.9,"on":false,"label":": 0 samples"},"state":{"runs":2,"warmest":{"some":25.5}}}"#
    );
    // an input that is not of its type is refused at the door: run is not entered
    assert_eq!(
        run(&mut app, r#"{"celsius":1,"mode":"Warm","name":"","samples":[]}"#),
        r#"{"ok":false,"error":{"path":"mode","why":"Mode has no variant Warm (it has Heat, Cool, Off)"}}"#
    );
    assert_eq!(
        run(&mut app, r#"{"celsius":1,"mode":"Off","name":"","samples":[1,256]}"#),
        r#"{"ok":false,"error":{"path":"samples[1]","why":"256 is not a u8 (0 ..= 255)"}}"#
    );
    assert_eq!(
        run(&mut app, r#"{"celsius":1,"mode":"Off","samples":[]}"#),
        r#"{"ok":false,"error":{"path":"name","why":"this input is not given"}}"#
    );
    assert_eq!(app.runs, 2);
    // a panic is an answer; the process and the state go on
    let p = run(&mut app, r#"{"celsius":-300,"mode":"Off","name":"","samples":[]}"#);
    assert_eq!(p, r#"{"ok":false,"panic":"colder than absolute zero","state":{"runs":2,"warmest":{"some":25.5}}}"#);
    assert_eq!(answer(&mut app, r#"{"op":"reset"}"#).to_string(), r#"{"ok":true,"state":{"runs":0,"warmest":null}}"#);
    // a runner built again goes on from the state the one before it answered with
    assert_eq!(
        answer(&mut app, r#"{"op":"restore","state":{"runs":41,"warmest":{"some":30}}}"#).to_string(),
        r#"{"ok":true,"state":{"runs":41,"warmest":{"some":30}}}"#
    );
    assert_eq!(app.runs, 41);
    // a state the struct no longer reads (a field added since) is refused; it stays as it was
    assert_eq!(
        answer(&mut app, r#"{"op":"restore","state":{"runs":1}}"#).to_string(),
        r#"{"ok":false,"error":{"path":"warmest","why":"this field is not given"}}"#
    );
    assert_eq!(app.runs, 41);
}

#[test]
fn serve_answers_each_line() {
    let input = "{\"op\":\"run\",\"inputs\":{\"celsius\":0,\"mode\":\"Cool\",\"name\":\"a\",\"samples\":[]}}\n\nnot json\n";
    let mut out = Vec::new();
    serve::<App>(input.as_bytes(), &mut out).unwrap();
    let out = String::from_utf8(out).unwrap();
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 2);
    assert!(lines[0].starts_with(r#"{"ok":true,"output":{"fahrenheit":32,"#), "{out}");
    assert!(lines[1].starts_with(r#"{"ok":false,"error":{"path":"","why":"the request is not JSON"#), "{out}");
}
