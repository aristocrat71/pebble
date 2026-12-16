use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use pebble_core::command::{Command, parse};
use pebble_core::gate::Context;
use pebble_core::runner::{Answer, Control, Hands, Outcome, run_batch};
use pebble_core::trace::Event;

#[derive(Default)]
struct FakeHands {
    done: Vec<Command>,
    released: bool,
    label: Option<String>,
    stop_after: Option<(usize, Arc<AtomicBool>)>,
}

impl Hands for FakeHands {
    fn context(&mut self, _: &Command) -> Context {
        Context {
            app: "Firefox".into(),
            label: self.label.clone(),
            ..Context::default()
        }
    }
    fn execute(&mut self, cmd: &Command) -> Result<(), String> {
        self.done.push(cmd.clone());
        if let Some((n, stop)) = &self.stop_after
            && self.done.len() == *n
        {
            stop.store(true, Ordering::SeqCst);
        }
        Ok(())
    }
    fn release_all(&mut self) {
        self.released = true;
    }
}

struct FakeControl {
    stop: Arc<AtomicBool>,
    input_once: AtomicBool,
    answer: Answer,
    asked: AtomicUsize,
}

impl FakeControl {
    fn new(answer: Answer) -> Self {
        Self {
            stop: Arc::default(),
            input_once: AtomicBool::new(false),
            answer,
            asked: AtomicUsize::new(0),
        }
    }
}

impl Control for FakeControl {
    fn stopped(&self) -> bool {
        self.stop.load(Ordering::SeqCst)
    }
    fn user_input(&self) -> bool {
        self.input_once.swap(false, Ordering::SeqCst)
    }
    fn ask(&self, _: &str) -> Answer {
        self.asked.fetch_add(1, Ordering::SeqCst);
        self.answer
    }
}

fn cmds(text: &str) -> Vec<(String, Command)> {
    let mut all = vec![];
    for line in text.lines() {
        all.extend(parse(line).commands);
    }
    all
}

fn run(script: &str, hands: &mut FakeHands, control: &FakeControl) -> (Outcome, Vec<Event>) {
    let mut events = vec![];
    let outcome = run_batch(&cmds(script), hands, control, &mut |e| events.push(e));
    (outcome, events)
}

#[test]
fn stop_key_ends_a_long_scripted_run_and_releases_keys() {
    let control = FakeControl::new(Answer::Yes);
    let mut hands = FakeHands {
        stop_after: Some((5, control.stop.clone())),
        ..FakeHands::default()
    };
    let (outcome, _) = run(&"press a\n".repeat(200), &mut hands, &control);
    assert_eq!(outcome, Outcome::Stopped);
    assert_eq!(hands.done.len(), 5);
    assert!(hands.released);
}

#[test]
fn stop_key_cuts_a_long_wait_short() {
    let control = FakeControl::new(Answer::Yes);
    let stop = control.stop.clone();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(100));
        stop.store(true, Ordering::SeqCst);
    });
    let start = Instant::now();
    let (outcome, _) = run("wait 10000\npress a", &mut FakeHands::default(), &control);
    assert_eq!(outcome, Outcome::Stopped);
    assert!(start.elapsed() < Duration::from_secs(1));
}

#[test]
fn risky_click_runs_only_after_a_yes() {
    let mut hands = FakeHands {
        label: Some("Send".into()),
        ..FakeHands::default()
    };
    let (outcome, _) = run("click 1 1", &mut hands, &FakeControl::new(Answer::Yes));
    assert_eq!((outcome, hands.done.len()), (Outcome::Continue, 1));

    for answer in [Answer::No, Answer::Timeout] {
        let mut hands = FakeHands {
            label: Some("Send".into()),
            ..FakeHands::default()
        };
        let (outcome, events) = run("click 1 1\npress a", &mut hands, &FakeControl::new(answer));
        assert!(matches!(outcome, Outcome::Refused(_)));
        assert!(hands.done.is_empty() && hands.released);
        assert!(events.iter().any(|e| matches!(e, Event::UserAnswer { .. })));
    }
}

#[test]
fn blocked_command_never_asks_and_never_runs() {
    let control = FakeControl::new(Answer::Yes);
    let mut hands = FakeHands::default();
    let (outcome, _) = run("press shift+cmd+delete", &mut hands, &control);
    assert!(matches!(outcome, Outcome::Refused(_)));
    assert_eq!(control.asked.load(Ordering::SeqCst), 0);
    assert!(hands.done.is_empty());
}

#[test]
fn user_input_pauses_until_an_answer() {
    let control = FakeControl::new(Answer::Yes);
    control.input_once.store(true, Ordering::SeqCst);
    let mut hands = FakeHands::default();
    let (outcome, events) = run("press a\npress b", &mut hands, &control);
    assert_eq!(outcome, Outcome::Continue);
    assert_eq!(hands.done.len(), 2);
    assert!(matches!(events[0], Event::Paused { .. }));

    let control = FakeControl::new(Answer::No);
    control.input_once.store(true, Ordering::SeqCst);
    let mut hands = FakeHands::default();
    assert!(matches!(
        run("press a", &mut hands, &control).0,
        Outcome::Refused(_)
    ));
    assert!(hands.done.is_empty());
}

#[test]
fn done_ends_the_run_only_as_the_first_command() {
    let control = FakeControl::new(Answer::Yes);
    let mut hands = FakeHands::default();
    let (outcome, _) = run("press a\ndone\npress b", &mut hands, &control);
    assert_eq!(outcome, Outcome::Continue);
    assert_eq!(hands.done.len(), 1);
    let (outcome, _) = run("done\npress b", &mut hands, &control);
    assert_eq!(outcome, Outcome::Done);
    assert_eq!(hands.done.len(), 1);
}

#[test]
fn opening_ends_the_batch_so_the_next_turn_sees_the_new_screen() {
    let control = FakeControl::new(Answer::Yes);
    let mut hands = FakeHands::default();
    let (outcome, events) = run(
        "open url https://youtube.com\ntype #1 \"lofi\"\npress enter",
        &mut hands,
        &control,
    );
    assert_eq!(outcome, Outcome::Continue);
    assert_eq!(hands.done.len(), 1);
    assert!(events.contains(&Event::BatchCut { dropped: 2 }));
    let (outcome, events) = run("open app Finder\ndone", &mut FakeHands::default(), &control);
    assert_eq!(outcome, Outcome::Continue);
    assert!(events.iter().all(|e| !matches!(e, Event::BatchCut { .. })));
}
