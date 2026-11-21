//! Target: the Rust a good Rust programmer would write for `pace` (book section 11).

pub struct Pace {
    distance_amount: f64,
    taken_amount: f64,
    speed_amount: f64,
    dirty: bool,
    speed_amount_changed: bool,
}

pub struct PaceInputs {
    pub distance_amount: f64,
    pub taken_amount: f64,
}

pub struct PaceSettled<'a> {
    g: &'a Pace,
}

#[derive(Clone, Debug)]
pub struct PaceOutputs {
    pub speed_amount: f64,
}

impl Pace {
    pub fn new(inputs: PaceInputs) -> Pace {
        let PaceInputs { distance_amount, taken_amount } = inputs;
        Pace {
            distance_amount,
            taken_amount,
            speed_amount: distance_amount / taken_amount,
            dirty: false,
            speed_amount_changed: false,
        }
    }
    pub fn set_distance_amount(&mut self, v: f64) {
        if self.distance_amount.to_bits() != v.to_bits() {
            self.distance_amount = v;
            self.dirty = true;
        }
    }
    pub fn set_taken_amount(&mut self, v: f64) {
        if self.taken_amount.to_bits() != v.to_bits() {
            self.taken_amount = v;
            self.dirty = true;
        }
    }
    pub fn is_stale(&self) -> bool {
        self.dirty
    }
    pub fn settle(&mut self) -> PaceSettled<'_> {
        self.speed_amount_changed = false;
        if self.dirty {
            let v = self.distance_amount / self.taken_amount;
            self.speed_amount_changed = v.to_bits() != self.speed_amount.to_bits();
            self.speed_amount = v;
            self.dirty = false;
        }
        PaceSettled { g: self }
    }
    pub fn settled(&self) -> Option<PaceSettled<'_>> {
        Some(PaceSettled { g: self })
    }
}

impl PaceSettled<'_> {
    pub fn speed_amount(&self) -> &f64 {
        &self.g.speed_amount
    }
    pub fn speed_amount_changed(&self) -> bool {
        self.g.speed_amount_changed
    }
    pub fn to_outputs(&self) -> PaceOutputs {
        PaceOutputs { speed_amount: self.g.speed_amount }
    }
}
