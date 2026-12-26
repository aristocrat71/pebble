//! Runs one batch of commands: gate, pause, stop, execute.

use std::time::{Duration, Instant};

use crate::command::Command;
use crate::gate::{self, Context, Verdict};
use crate::trace::Event;

const WAIT_SLICE: Duration = Duration::from_millis(50);

/// The OS side of a live run.
pub trait Hands {
    fn context(&mut self, cmd: &Command) -> Context;
    fn execute(&mut self, cmd: &Command) -> Result<(), String>;
    /// Lets go of every key and button Pebble may hold down.
    fn release_all(&mut self);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    Timeout,
    Stop,
}

/// The user's side of a live run.
pub trait Control {
    fn stopped(&self) -> bool;
    /// True if the user moved the mouse or typed since the last call.
    fn user_input(&self) -> bool;
    /// Shows `Asking` and blocks until a yes, a no, the stop key or the timeout.
    fn ask(&self, question: &str) -> Answer;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Every command ran. The loop can take a new screenshot.
    Continue,
    Done,
    Stopped,
    Refused(String),
    Failed(String),
}

pub fn run_batch(
    cmds: &[(String, Command)],
    hands: &mut dyn Hands,
    control: &dyn Control,
    log: &mut dyn FnMut(Event),
) -> Outcome {
    let outcome = run(cmds, hands, control, log);
    if !matches!(outcome, Outcome::Continue | Outcome::Done) {
        hands.release_all();
    }
    outcome
}

fn run(
    cmds: &[(String, Command)],
    hands: &mut dyn Hands,
    control: &dyn Control,
    log: &mut dyn FnMut(Event),
) -> Outcome {
    for (i, (line, cmd)) in cmds.iter().enumerate() {
        if control.stopped() {
            return Outcome::Stopped;
        }
        if control.user_input() {
            log(Event::Paused {
                reason: "user moved the mouse or typed".into(),
            });
            if let Some(end) = asked(control, "You moved the mouse or typed. Continue?", log) {
                return end;
            }
        }
        match cmd {
            // Only a done the model wrote after seeing the result ends the run.
            Command::Done if i == 0 => return Outcome::Done,
            Command::Done => return Outcome::Continue,
            Command::Wait { ms } => {
                if !wait(Duration::from_millis(*ms as u64), control) {
                    return Outcome::Stopped;
                }
                continue;
            }
            _ => {}
        }
        let verdict = gate::check(cmd, &hands.context(cmd));
        let (name, reason) = match &verdict {
            Verdict::Allow => ("allow", String::new()),
            Verdict::Confirm(r) => ("confirm", r.clone()),
            Verdict::Block(r) => ("block", r.clone()),
        };
        log(Event::GateVerdict {
            command: line.clone(),
            verdict: name.into(),
            reason: reason.clone(),
        });
        match verdict {
            Verdict::Block(r) => return Outcome::Refused(r),
            Verdict::Confirm(r) => {
                if let Some(end) = asked(control, &format!("{line}: {r}. Go ahead?"), log) {
                    return end;
                }
            }
            Verdict::Allow => {}
        }
        if control.stopped() {
            return Outcome::Stopped;
        }
        let result = hands.execute(cmd);
        log(Event::ExecutionResult {
            command: line.clone(),
            ok: result.is_ok(),
            error: result.clone().err(),
        });
        if let Err(e) = result {
            return Outcome::Failed(e);
        }
        // A new app or page makes the element numbers and positions of the rest stale.
        if matches!(
            cmd,
            Command::OpenApp { .. } | Command::OpenUrl { .. } | Command::SwitchTab { .. }
        ) {
            let dropped = cmds[i + 1..]
                .iter()
                .filter(|(_, c)| *c != Command::Done)
                .count();
            if dropped > 0 {
                log(Event::BatchCut { dropped });
            }
            return Outcome::Continue;
        }
    }
    Outcome::Continue
}

/// None on a yes. Otherwise the outcome that ends the batch.
fn asked(control: &dyn Control, question: &str, log: &mut dyn FnMut(Event)) -> Option<Outcome> {
    let answer = control.ask(question);
    log(Event::UserAnswer {
        question: question.into(),
        answer: format!("{answer:?}").to_lowercase(),
    });
    match answer {
        Answer::Yes => None,
        Answer::Stop => Some(Outcome::Stopped),
        Answer::No => Some(Outcome::Refused("the user said no".into())),
        Answer::Timeout => Some(Outcome::Refused("no answer in 30 seconds".into())),
    }
}

/// Sleeps in short slices so the stop key ends a long wait at once. False if stopped.
fn wait(total: Duration, control: &dyn Control) -> bool {
    let end = Instant::now() + total;
    while Instant::now() < end {
        if control.stopped() {
            return false;
        }
        std::thread::sleep(WAIT_SLICE.min(end - Instant::now()));
    }
    !control.stopped()
}
