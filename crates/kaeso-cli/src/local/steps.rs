use std::cell::Cell;

use serde_json::json;

use crate::output::Out;

use super::pull::Amount;

// What a command does with an install, in the order it happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Step {
    Docker,
    Release,
    Images,
    Settings,
    Databases,
    Gateway,
    Answer,
    Stop,
    Delete,
}

impl Step {
    pub(super) const INSTALL: [Step; 6] = [
        Step::Docker,
        Step::Release,
        Step::Images,
        Step::Databases,
        Step::Gateway,
        Step::Answer,
    ];
    // The first start of an install whose download was cancelled.
    pub(super) const GO_ON: [Step; 5] = [
        Step::Docker,
        Step::Images,
        Step::Databases,
        Step::Gateway,
        Step::Answer,
    ];
    pub(super) const START: [Step; 4] =
        [Step::Docker, Step::Databases, Step::Gateway, Step::Answer];
    pub(super) const UPDATE: [Step; 7] = [
        Step::Docker,
        Step::Release,
        Step::Images,
        Step::Settings,
        Step::Databases,
        Step::Gateway,
        Step::Answer,
    ];
    pub(super) const STOP: [Step; 2] = [Step::Docker, Step::Stop];
    pub(super) const DELETE: [Step; 2] = [Step::Docker, Step::Delete];

    fn name(self) -> &'static str {
        match self {
            Step::Docker => "docker",
            Step::Release => "release",
            Step::Images => "images",
            Step::Settings => "settings",
            Step::Databases => "databases",
            Step::Gateway => "gateway",
            Step::Answer => "answer",
            Step::Stop => "stop",
            Step::Delete => "delete",
        }
    }
}

// Where the command is, told to a program that watches it.
#[derive(Default)]
pub struct Steps {
    now: Cell<Option<Step>>,
    furthest: Cell<Option<Step>>,
    cut: Cell<bool>,
}

impl Steps {
    pub(super) fn expect(&self, out: &Out, steps: &[Step]) {
        let names: Vec<&str> = steps.iter().map(|step| step.name()).collect();
        out.greet(&names);
    }

    // What is cut short after a cancel must not look like it was done.
    pub fn cut(&self) {
        self.cut.set(true);
    }

    pub(super) fn enter(&self, out: &Out, step: Step) {
        // Never back, as when Compose downloads an image again that a start needs later.
        if self.cut.get() || self.furthest.get() >= Some(step) {
            return;
        }
        self.end(out);
        self.now.set(Some(step));
        self.furthest.set(Some(step));
        out.tell(&json!({ "event": "step", "step": step.name(), "state": "running" }));
    }

    pub(super) fn end(&self, out: &Out) {
        if self.cut.get() {
            return;
        }
        if let Some(step) = self.now.take() {
            out.tell(&json!({ "event": "step", "step": step.name(), "state": "done" }));
        }
    }

    // A start goes through its last steps in order.
    pub(super) fn reach(&self, out: &Out, step: Step) {
        for next in [Step::Databases, Step::Gateway, Step::Answer] {
            if next <= step {
                self.enter(out, next);
            }
        }
    }

    pub(super) fn amount(&self, out: &Out, amount: &Amount) {
        if let Some(step @ Step::Images) = self.now.get()
            && !self.cut.get()
        {
            out.tell(&json!({
                "event": "step",
                "step": step.name(),
                "state": "running",
                "done": amount.done,
                "total": amount.total,
                "unit": amount.unit.name(),
            }));
        }
    }
}
