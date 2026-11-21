//! Target: `Step: Inc | Dbl; run: { step: Step, out: step.result };` (book section 6).

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inc {
    pub x: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dbl {
    pub x: i32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    Inc(Inc),
    Dbl(Dbl),
}

pub struct Run {
    step: Step,
    out: i64,
    dirty: bool,
    out_changed: bool,
}

pub struct RunInputs {
    pub step: Step,
}

pub struct RunSettled<'a> {
    g: &'a Run,
}

#[derive(Clone, Debug)]
pub struct RunOutputs {
    pub out: i64,
}

fn out(step: &Step) -> i64 {
    match step {
        Step::Inc(i) => i.x as i64 + 1,
        Step::Dbl(d) => d.x as i64 * 2,
    }
}

impl Run {
    pub fn new(inputs: RunInputs) -> Run {
        Run { out: out(&inputs.step), step: inputs.step, dirty: false, out_changed: false }
    }
    pub fn set_step(&mut self, v: Step) {
        if self.step != v {
            self.step = v;
            self.dirty = true;
        }
    }
    pub fn is_stale(&self) -> bool {
        self.dirty
    }
    pub fn settle(&mut self) -> RunSettled<'_> {
        self.out_changed = false;
        if self.dirty {
            let v = out(&self.step);
            self.out_changed = v != self.out;
            self.out = v;
            self.dirty = false;
        }
        RunSettled { g: self }
    }
}

impl RunSettled<'_> {
    pub fn out(&self) -> &i64 {
        &self.g.out
    }
    pub fn out_changed(&self) -> bool {
        self.g.out_changed
    }
    pub fn to_outputs(&self) -> RunOutputs {
        RunOutputs { out: self.g.out }
    }
}
