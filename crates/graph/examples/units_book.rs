//! The units case study of `Language.md` section 11, run from Rust.
//!
//! The program is `units_book/units.graph`, in the book's notation. `include` (section 12)
//! is not built yet, so the program is written out inside `graph!` below; the test
//! `units::the_example_holds_the_units_library` checks that it is the same text.
//!
//! Rust gives `pace` two `f64`s, `distance.amount` and `taken.amount`, and reads the amount
//! of `speed`. Its unit (km/h) and its dimensions are known to the compiler, so nothing
//! about them is stored or checked as the program runs: what runs is one division.
//!
//! Run it with `cargo run -p graph --example units_book`.

graph::graph! {

    Dims:    { m: Int, kg: Int, s: Int, A: Int, K: Int, mol: Int, cd: Int };
    no_dims: Dims & { m: 0, kg: 0, s: 0, A: 0, K: 0, mol: 0, cd: 0 };

    Unit:     { dims: Dims, scale: Rational & > 0, offset: Rational, short_name: Str };
    Quantity: { unit: Unit, dims: unit.dims, amount: Rational | Float64 };

    length_dims:      { ..no_dims, m: 1 };
    time_dims:        { ..no_dims, s: 1 };
    temperature_dims: { ..no_dims, K: 1 };

    Length:      Quantity & { dims: length_dims };
    Time:        Quantity & { dims: time_dims };
    Temperature: Quantity & { dims: temperature_dims };

    metre:     { dims: length_dims,      scale: 1,    offset: 0,      short_name: "m" };
    kilometre: { dims: length_dims,      scale: 1000, offset: 0,      short_name: "km" };
    second:    { dims: time_dims,        scale: 1,    offset: 0,      short_name: "s" };
    hour:      { dims: time_dims,        scale: 3600, offset: 0,      short_name: "h" };
    kelvin:    { dims: temperature_dims, scale: 1,    offset: 0,      short_name: "K" };
    celsius:   { dims: temperature_dims, scale: 1,    offset: 273.15, short_name: "°C" };

    Metres:     Length & { unit: metre };
    Kilometres: Length & { unit: kilometre };
    Seconds:    Time & { unit: second };
    Hours:      Time & { unit: hour };
    DegreesC:   Temperature & { unit: celsius };

    Quantity: {
        add: { left: _, right: _, value: match [left, right] {
            [a & Quantity, b & Quantity] => Quantity & {
                ..a,
                dims:   a.dims & b.dims,       // a length and a time leave nothing
                amount: a.amount + (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                    / a.unit.scale,
            },
            _ => NotMine,
        } },

        sub: { left: _, right: _, value: match [left, right] {
            [a & Quantity, b & Quantity] => Quantity & {
                ..a,
                dims:   a.dims & b.dims,
                amount: a.amount - (b.amount * b.unit.scale + b.unit.offset - a.unit.offset)
                                    / a.unit.scale,
            },
            _ => NotMine,
        } },

        mul: { left: _, right: _, value: match [left, right] {
            [a & Quantity, b & Quantity] => Quantity & {
                unit:   {
                    dims:       { [k, x + y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                    scale:      a.unit.scale * b.unit.scale,
                    offset:     0,
                    short_name: (format & { text: "{}·{}",
                                            with: [a.unit.short_name, b.unit.short_name] }).value,
                },
                amount: a.amount * b.amount,
                a.unit.offset == 0 and b.unit.offset == 0: true,
            },
            [a & Quantity, n & Numeric]  => Quantity & { ..a, amount: a.amount * n },
            [n & Numeric,  a & Quantity] => a * n,
            _                            => NotMine,
        } },

        div: { left: _, right: _, value: match [left, right] {
            [a & Quantity, b & Quantity] => Quantity & {
                unit:   {
                    dims:       { [k, x - y] for [k, x] in a.dims.fields, [k, y] in b.dims.fields },
                    scale:      a.unit.scale / b.unit.scale,
                    offset:     0,
                    short_name: (format & { text: "{}/{}",
                                            with: [a.unit.short_name, b.unit.short_name] }).value,
                },
                amount: a.amount / b.amount,
                a.unit.offset == 0 and b.unit.offset == 0: true,
            },
            [a & Quantity, n & Numeric] => Quantity & { ..a, amount: a.amount / n },
            _                           => NotMine,
        } },

        cmp: { left: _, right: _, value: match [left, right] {
            [a & Quantity, b & Quantity] => match (a - b).amount {
                < 0  => Less,
                > 0  => Greater,
                == 0 => Same,
                _    => Unordered,
            },
            _ => NotMine,
        } },
    };

    convert: { from: Quantity, to: Unit, value: Quantity & {
        ..from,
        unit:   to,
        dims:   from.dims,                // and so also to.dims: the two must agree
        amount: (from.amount * from.unit.scale + from.unit.offset - to.offset) / to.scale,
    } };

    close: { a: Quantity, b: Quantity, within: Quantity,
             gap:   a - b,
             value: gap.amount.abs <= (convert & { from: within, to: gap.unit }).value.amount };

    pace: { distance: Kilometres & { amount: Float64 },
            taken:    Hours & { amount: Float64 },
            speed:    distance / taken };
}

fn main() {
    let mut pace = Pace::new(PaceInputs { distance_amount: 12.5, taken_amount: 0.25 });
    println!("12.5 km in 0.25 h: {} km/h", pace.settle().speed_amount());
    pace.set_taken_amount(0.5);
    println!("12.5 km in 0.5 h: {} km/h", pace.settle().speed_amount());
    pace.set_distance_amount(42.195);
    pace.set_taken_amount(2.0);
    println!("a marathon in 2 h: {} km/h", pace.settle().speed_amount());
}
