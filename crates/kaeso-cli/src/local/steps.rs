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
}

impl Steps {
    pub(super) fn expect(&self, out: &Out, steps: &[Step]) {
        let names: Vec<&str> = steps.iter().map(|step| step.name()).collect();
        out.greet(&names);
    }

    pub(super) fn enter(&self, out: &Out, step: Step) {
        if self.now.get() == Some(step) {
            return;
        }
        self.end(out);
        self.now.set(Some(step));
        out.tell(&json!({ "event": "step", "step": step.name(), "state": "running" }));
    }

    pub(super) fn end(&self, out: &Out) {
        if let Some(step) = self.now.take() {
            out.tell(&json!({ "event": "step", "step": step.name(), "state": "done" }));
        }
    }

    // A start goes through its last steps in order, and never back: what is up may restart
    // while it waits for the next.
    pub(super) fn reach(&self, out: &Out, step: Step) {
        for next in [Step::Databases, Step::Gateway, Step::Answer] {
            if next <= step && self.now.get().is_none_or(|now| now < next) {
                self.enter(out, next);
            }
        }
    }

    pub(super) fn amount(&self, out: &Out, amount: &Amount) {
        if let Some(step) = self.now.get() {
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
