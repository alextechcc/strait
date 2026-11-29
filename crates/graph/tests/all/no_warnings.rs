//! The generated Rust gives no warning in a user's crate (`#![deny(warnings)]` makes each
//! one an error): module names in snake case (`mod price`, not `mod Price_`), plain struct
//! fields in snake case (`Dims::a` for the library's `A`), nothing left unused.

#![deny(warnings)]

pub mod price {
    graph::graph! {
        Tax: { net: Int32, rate: 20, label: f "{rate}%", tax: net * rate / 100 };
        Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
                 shown: t.label, fixed: (Tax: { net: 50 }).tax };
        Price.build.visible: true;
    }
}

pub mod two {
    graph::graph! {
        In: { x: Int32, k: 3, d: x * k };
        Mid: { y: Int32, i: In: { x: y }, kk: i.k + 1, e: i.d + kk };
        Top: { z: Int32, m: Mid: { y: z }, w: m.e, kn: m.kk * 10, lbl: f "{m.kk}-{m.i.k}" };
        P: { v: Int32, out: v + 1 };
        Top.build.visible: true;
        P.build.visible: true;
    }
}

pub mod units {
    graph::graph! {
        include "examples/units_book/pace.graph";
    }
}

#[cfg(feature = "events-app")] // (waits for the generator to lower a list pattern on some members of an input)
pub mod sensor {
    graph::graph! {
        include "examples/sensor/sensor.graph";
    }
}

#[test]
fn generated_code_has_no_warnings() {
    // (compiling this file is the test; the items are read so that nothing is unused)
    let p = price::Price::new(price::PriceInputs { n: 1 });
    assert_eq!(p.fixed(), 10);
    let t = two::Top::new(two::TopInputs { z: 1 });
    assert_eq!(t.kn(), 40);
    let q = two::P::new(two::PInputs { v: 1 });
    assert_eq!(q.out(), 2);
    assert_eq!(units::Pace::SPEED_UNIT.short_name, "km/h");
    // (the sensor is a program on events: its `App`, which waits for the generator)
    #[cfg(feature = "events-app")]
    {
        let (mut app, _) = sensor::App::new();
        assert_eq!(app.handle(sensor::In::Samples { to: sensor::To::Topic("adc".into()), counts: Default::default() }).len(), 1);
    }
}
