//! The generated Rust gives no warning in a user's crate (`#![deny(warnings)]` makes each
//! one an error): module names in snake case (`mod price`, not `mod Price_`), plain struct
//! fields in snake case (`Dims::a` for the library's `A`), nothing left unused.

#![deny(warnings)]

pub mod price {
    graph::graph! {
        Tax: { net: Int32, rate: 20, label: f "{rate}%", tax: net * rate / 100 };
        Price: { n: Int32, t: Tax: { net: n }, gross: n + t.tax, double_rate: t.rate * 2,
                 shown: t.label, fixed: (Tax: { net: 50 }).tax };
        export Price;
    }
}

pub mod two {
    graph::graph! {
        In: { x: Int32, k: 3, d: x * k };
        Mid: { y: Int32, i: In: { x: y }, kk: i.k + 1, e: i.d + kk };
        Top: { z: Int32, m: Mid: { y: z }, w: m.e, kn: m.kk * 10, lbl: f "{m.kk}-{m.i.k}" };
        P: { v: Int32, out: v + 1 };
        export Top;
        export P;
    }
}

pub mod units {
    graph::graph! {
        include "examples/units_book/pace.graph";
    }
}

pub mod sensor {
    graph::graph! {
        include "examples/sensor/sensor.graph";
    }
}

#[test]
fn generated_code_has_no_warnings() {
    // (compiling this file is the test; the items are read so that nothing is unused)
    let mut p = price::Price::new(price::PriceInputs { n: 1 });
    assert_eq!(p.settle().fixed(), 10);
    let mut t = two::Top::new(two::TopInputs { z: 1 });
    assert_eq!(t.settle().kn(), 40);
    let mut q = two::P::new(two::PInputs { v: 1 });
    assert_eq!(q.settle().out(), 2);
    assert_eq!(units::Pace::SPEED_UNIT.short_name, "km/h");
    assert_eq!(sensor::Monitor::SENSOR_CAL.offset, 12);
}
