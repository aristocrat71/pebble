use chrono::Utc;
use pebble_core::State;
use pebble_core::agent::{History, MAX_EMPTY_TURNS, MAX_TURNS, Repeats, Turns};
use pebble_core::command::{Command, Dialect, Parsed, describe};
use pebble_core::intent::{Known, understand};
use pebble_core::runner::{Control, Outcome, run_batch};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_model::{Message, ModelClient, ModelConfig, without_images};
use pebble_platform::macos::{MacElements, MacFrontApp, MacInput, MacMemory};
use pebble_platform::{AppRef, Element, Elements, FrontApp, Input as _, Memory};
use tauri::{AppHandle, Manager};

use crate::control::AppControl;
use crate::live::LiveHands;
use crate::screen;
use crate::shell::Shell;

/// The model takes about 3 GB. Far more means a cache is growing again.
const MODEL_SERVER_WARN_MB: u64 = 6000;

/// A request, typed or spoken. A spoken one also carries the length of its audio.
pub struct Input {
    pub kind: InputKind,
    pub text: String,
    pub audio_ms: Option<u64>,
}

/// Runs the agent loop: look, ask the model, act, then look again until done.
pub async fn run(app: AppHandle, input: Input) {
    let shell = app.state::<Shell>();
    shell.set_state(&app, State::Working);
    let task_app = app.clone();
    match tauri::async_runtime::spawn_blocking(move || traced(&task_app, input)).await {
        Ok(Ok(())) => {}
        Ok(Err(e)) => shell.error(&format!("trace failed: {e}")),
        Err(e) => shell.error(&format!("run task failed: {e}")),
    }
    shell.set_state(&app, State::Done);
    if let Err(e) = prune(&shell.runs, &shell.limits, Utc::now()) {
        shell.error(&format!("prune failed: {e}"));
    }
}

/// On a blocking thread: screenshots, the element walk and live input all block.
fn traced(app: &AppHandle, input: Input) -> std::io::Result<()> {
    let shell = app.state::<Shell>();
    let mut run = Run::start(&shell.runs, &shell.limits, Utc::now())?;
    if crate::trail::wanted() {
        run.watch(crate::trail::watcher(app));
    }
    run.log(Event::InputReceived {
        kind: input.kind,
        text: input.text.clone(),
    })?;
    if let Some(ms) = input.audio_ms {
        run.log(Event::AudioLength { ms })?;
        run.log(Event::Transcript {
            text: input.text.clone(),
        })?;
    }
    let started = std::time::Instant::now();
    let front = MacFrontApp.front();
    let apps = MacInput.installed_apps();
    let menu = front.as_ref().map(|a| MacElements.menu_items(a.pid));
    let known = Known {
        apps: &apps,
        menu: &menu.unwrap_or_default(),
    };
    match understand(&input.text, &known) {
        Ok(commands) => {
            let ms = started.elapsed().as_millis() as u64;
            let commands_said = commands.iter().map(describe).collect();
            run.log(Event::Matched {
                commands: commands_said,
                ms,
            })?;
            return matched(app, &shell, run, front, commands);
        }
        Err(part) if !shell.settings.model_fallback => {
            shell.note(app, &format!("Not understood: {part:?}"));
            run.log(Event::NotUnderstood { part })?;
            run.finish("not_understood")?;
            return Ok(());
        }
        Err(part) => run.log(Event::NotUnderstood { part })?,
    }
    let brain = match Brain::new(&shell.settings.model) {
        Ok(b) => b,
        Err(e) => return finish_with_error(run, &shell, e.to_string()),
    };
    shell.run.begin();
    let mut agent = Agent {
        shell: &shell,
        run: &mut run,
        hands: LiveHands::new(MacFrontApp.front()),
        control: AppControl(app.clone()),
        history: History::default(),
        repeats: Repeats::default(),
        turn: 0,
    };
    let end = agent.turns(&brain, &input.text);
    shell.run.end();
    let end = end?;
    shell.info(&format!("run ended: {end}"));
    run.finish(&end)?;
    Ok(())
}

/// Runs a request that matched known phrases: no screenshot and no model, but the same
/// dry run, stop key and safety gate as a model's commands.
fn matched(
    app: &AppHandle,
    shell: &Shell,
    mut run: Run,
    front: Option<AppRef>,
    commands: Vec<Command>,
) -> std::io::Result<()> {
    let parsed = Parsed {
        commands: commands.into_iter().map(|c| (describe(&c), c)).collect(),
        ..Parsed::default()
    };
    log_parsed(&mut run, &parsed)?;
    let end = if !shell.settings.live {
        dry_run(&mut run, shell, &parsed.commands, &[])?;
        "dry_run".to_string()
    } else if !shell.keys_ok.load(std::sync::atomic::Ordering::SeqCst) {
        shell.error("live mode refused: the stop key is not available");
        run.log(Event::LiveRefused {
            reason: "the stop key (Esc twice) is not available".into(),
        })?;
        dry_run(&mut run, shell, &parsed.commands, &[])?;
        "live_refused".to_string()
    } else {
        let (mut hands, control) = (LiveHands::new(front), AppControl(app.clone()));
        shell.run.begin();
        // One at a time: the runner skips the rest of a batch after an open, because a
        // model's numbers and positions go stale. Matched commands look things up as they run.
        let mut outcome = Outcome::Continue;
        for one in parsed.commands.chunks(1) {
            outcome = run_batch(one, &mut hands, &control, &mut |e| {
                let _ = run.log(e);
            });
            if outcome != Outcome::Continue {
                break;
            }
        }
        shell.run.end();
        match outcome {
            Outcome::Continue => "done".into(),
            Outcome::Failed(e) => {
                shell.note(app, &e);
                format!("failed: {e}")
            }
            end => outcome_name(&end),
        }
    };
    shell.info(&format!("run ended: {end}"));
    run.finish(&end)?;
    Ok(())
}

/// A model and the format it speaks.
struct Brain {
    client: ModelClient,
    dialect: Dialect,
}

impl Brain {
    fn new(config: &ModelConfig) -> Result<Self, pebble_model::ModelError> {
        Ok(Self {
            client: ModelClient::new(config)?,
            dialect: config.dialect,
        })
    }
}

/// How one turn ended: its commands ran (some may have failed), or the run must end.
enum Turn {
    Ran { commands: bool },
    End(String),
}

/// What the turns of one run share.
struct Agent<'a> {
    shell: &'a Shell,
    run: &'a mut Run,
    hands: LiveHands,
    control: AppControl,
    history: History,
    repeats: Repeats,
    turn: u32,
}

impl Agent<'_> {
    /// Turns until the model writes done, or a limit is reached.
    fn turns(&mut self, brain: &Brain, request: &str) -> std::io::Result<String> {
        let mut turns = Turns::default();
        loop {
            if turns.next().is_none() {
                self.run.log(Event::LimitReached {
                    limit: format!("{MAX_TURNS} turns"),
                })?;
                return Ok("turn_limit".into());
            }
            match self.one_turn(brain, request)? {
                Turn::End(end) => return Ok(end),
                Turn::Ran { commands, .. } if !turns.had_commands(commands) => {
                    self.run.log(Event::LimitReached {
                        limit: format!("{MAX_EMPTY_TURNS} turns without a usable command"),
                    })?;
                    return Ok("no_commands".into());
                }
                Turn::Ran { .. } => {}
            }
        }
    }

    fn one_turn(&mut self, brain: &Brain, request: &str) -> std::io::Result<Turn> {
        let (shell, dialect) = (self.shell, brain.dialect);
        self.turn += 1;
        let n = self.turn;
        if self.control.stopped() {
            return Ok(Turn::End("stopped".into()));
        }
        self.run.next_step();
        let history = self.history.text();
        let (user, frame, elements) = match screen::look(self.run, self.hands.target()) {
            Ok(s) => {
                self.run.log(Event::Observation {
                    app: s.app.clone(),
                    screen_w: s.screen.0,
                    screen_h: s.screen.1,
                    elements: s.elements.clone(),
                    shortcuts: s.shortcuts.clone(),
                })?;
                let prompt = dialect.turn(request, &history, &s.listing);
                let user = Message::image_message("user", &prompt, &s.jpeg, dialect.image_first());
                (user, s.frame, s.elements)
            }
            Err(e) => {
                shell.error(&format!("no screenshot: {e}"));
                self.run.log(Event::FrameSkipped { reason: e })?;
                let prompt = dialect.turn(request, &history, "No screenshot this turn.\n");
                (Message::new("user", &prompt), String::new(), Vec::new())
            }
        };
        let client = &brain.client;
        let body = client.body(&[Message::new("system", dialect.system_prompt()), user]);
        self.run.log(Event::ModelRequest {
            model: client.model().into(),
            body: without_images(&body, &frame),
        })?;
        let reply = match tauri::async_runtime::block_on(client.chat(&body)) {
            Ok(r) => r,
            Err(e) => {
                shell.error(&e.to_string());
                self.run.log(Event::ModelError {
                    error: e.to_string(),
                })?;
                return Ok(Turn::End("model_error".into()));
            }
        };
        shell.info(&format!("turn {n}: model answered in {} ms", reply.ms));
        self.run.log(Event::ModelReply {
            text: reply.text.clone(),
            prompt_tokens: reply.prompt_tokens,
            reply_tokens: reply.reply_tokens,
            ms: reply.ms,
        })?;
        let model_server_mb = MacMemory.model_server_mb();
        self.run.log(Event::Memory {
            pebble_mb: MacMemory.pebble_mb(),
            model_server_mb,
        })?;
        if model_server_mb > MODEL_SERVER_WARN_MB {
            shell.error(&format!(
                "the model server uses {model_server_mb} MB. If it keeps growing, run \
                 launchctl setenv LLAMA_ARG_CACHE_RAM 0 and restart Ollama (NOTES.md)"
            ));
        }
        if self.control.stopped() {
            return Ok(Turn::End("stopped".into()));
        }
        let parsed = dialect.parse(&reply.text);
        log_parsed(self.run, &parsed)?;
        for (line, reason) in &parsed.errors {
            let (line, reason) = (line.clone(), reason.clone());
            self.history.record(n, &Event::ParseError { line, reason });
        }
        if !shell.settings.live {
            dry_run(self.run, shell, &parsed.commands, &elements)?;
            return Ok(Turn::End("dry_run".into()));
        }
        if !shell.keys_ok.load(std::sync::atomic::Ordering::SeqCst) {
            shell.error("live mode refused: the stop key is not available");
            self.run.log(Event::LiveRefused {
                reason: "the stop key (Esc twice) is not available".into(),
            })?;
            dry_run(self.run, shell, &parsed.commands, &elements)?;
            return Ok(Turn::End("live_refused".into()));
        }
        let commands: Vec<Command> = parsed.commands.iter().map(|(_, c)| c.clone()).collect();
        if self.repeats.again(&commands) {
            self.run.log(Event::LimitReached {
                limit: "the same commands as the last turn".into(),
            })?;
            return Ok(Turn::End("repeated".into()));
        }
        self.history.set_elements(elements.clone());
        self.hands.set_elements(elements);
        let (history, run) = (&mut self.history, &mut *self.run);
        let outcome = run_batch(&parsed.commands, &mut self.hands, &self.control, &mut |e| {
            history.record(n, &e);
            let _ = run.log(e);
        });
        Ok(match outcome {
            // A failed step goes into the history, and the model tries another way.
            Outcome::Continue | Outcome::Failed(_) => Turn::Ran {
                commands: !parsed.commands.is_empty(),
            },
            end => Turn::End(outcome_name(&end)),
        })
    }
}

fn outcome_name(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Continue => "batch_done".into(),
        Outcome::Done => "done".into(),
        Outcome::Stopped => "stopped".into(),
        Outcome::Refused(r) => format!("refused: {r}"),
        Outcome::Failed(e) => format!("failed: {e}"),
    }
}

fn log_parsed(run: &mut Run, parsed: &Parsed) -> std::io::Result<()> {
    for (line, reason) in &parsed.errors {
        run.log(Event::ParseError {
            line: line.clone(),
            reason: reason.clone(),
        })?;
    }
    if parsed.dropped > 0 {
        run.log(Event::BatchCut {
            dropped: parsed.dropped,
        })?;
    }
    for (line, cmd) in &parsed.commands {
        let command = serde_json::to_value(cmd).expect("commands serialize");
        run.log(Event::ParsedCommand {
            line: line.clone(),
            command,
        })?;
    }
    Ok(())
}

fn dry_run(
    run: &mut Run,
    shell: &Shell,
    cmds: &[(String, Command)],
    elements: &[Element],
) -> std::io::Result<()> {
    for (line, cmd) in cmds {
        let mut would = describe(cmd);
        if let Command::PressElement { n } | Command::TypeElement { n, .. } = cmd {
            match elements.get(*n as usize - 1) {
                Some(e) => would.push_str(&format!(" ({} {:?})", e.role, e.label)),
                None => would.push_str(" (not in the list)"),
            }
        }
        println!("dry run: {would}");
        shell.info(&format!("dry run: {would}"));
        run.log(Event::DryRun {
            command: line.clone(),
            would,
        })?;
    }
    Ok(())
}

fn finish_with_error(mut run: Run, shell: &Shell, error: String) -> std::io::Result<()> {
    shell.error(&error);
    run.log(Event::ModelError { error })?;
    run.finish("model_error")?;
    Ok(())
}
