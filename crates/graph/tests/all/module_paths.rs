//! Where the expansion's items go and how the program's Rust paths read from there: a path
//! written relative to the invocation (`self::`, `super::`) works from a struct's module and
//! from an included file's, whose items are written with the program's when none of their
//! Rust names is also the program's (`target_rules.rs` has the other case); a user's `Result` does not reach a module that takes the invocation's names; and `graph!`
//! works inside a function body.

pub mod outer {
    pub mod helpers {
        pub fn twice(n: i32) -> i64 {
            i64::from(n) * 2
        }
        #[derive(Clone, Debug, PartialEq, Default)]
        pub struct Token(pub u32);
    }
    pub mod inner {
        pub fn thrice(n: i32) -> i64 {
            i64::from(n) * 3
        }
        graph::graph! {
            include "tests/include_modules/held.graph";
            extern twice: fn (Int32) => Int64 = super::helpers::twice;
            extern thrice: fn (Int32) => Int64 = self::thrice;
            d: { n: Int32, out: (twice: { inputs: [n] }).value, out3: (thrice: { inputs: [n] }).value };
            k: { h: Held, m: h.n + 1 };
            d.build.visible: true;
            k.build.visible: true;
        }
    }
}

#[test]
fn a_relative_extern_path_reads_from_the_invocation() {
    use outer::inner::*;
    let g = D::new(DInputs { n: 5 });
    assert_eq!((g.out(), g.out3()), (10, 15));
    let h = Held {
        t: outer::helpers::Token(1),
        n: 4,
    };
    let k = K::new(KInputs { h });
    assert_eq!(k.m(), 5);
}

mod alias {
    // the user's own `Result`, which a glob import would put above the prelude's
    #[allow(dead_code)]
    pub type Result<T> = core::result::Result<T, String>;
    pub mod local {
        pub fn twice(n: i32) -> i64 {
            i64::from(n) * 2
        }
    }
    graph::graph! {
        extern twice: fn (Int32) => Int64 = local::twice;
        c: { n: Int32, value: Int8: n, out: (twice: { inputs: [n] }).value };
        c.build.visible: true;
    }
}

#[test]
fn a_users_result_does_not_reach_the_module() {
    use alias::*;
    let g = C::new(CInputs { n: 3 }).unwrap();
    assert_eq!(g.out(), 6);
    assert!(C::new(CInputs { n: 300 }).is_err());
}

#[test]
fn graph_inside_a_function_body() {
    graph::graph! {
        Inc:  { kind: "inc", x: Int32, result: x + 1 };
        Dbl:  { kind: "dbl", x: Int32, result: x * 2 };
        Step: Inc | Dbl;
        run:  { step: Step, out: step.result };
        run.build.visible: true;
        Step.build.visible: true;
    }
    let g = Run::new(RunInputs {
        step: Step::Dbl(Dbl { x: 4 }),
    });
    assert_eq!(g.out(), 8);
}
