use chrono::Utc;
use pebble_core::State;
use pebble_core::agent::{History, MAX_EMPTY_TURNS, MAX_TURNS, Turns};
use pebble_core::command::{Command, Dialect, Parsed, describe};
use pebble_core::queue::{Step, StepKind, plan};
use pebble_core::runner::{Control, Outcome, run_batch};
use pebble_core::trace::{Event, InputKind, Run, prune};
use pebble_model::{Message, ModelClient, ModelConfig, without_images};
use pebble_platform::macos::{MacFrontApp, MacMemory};
use pebble_platform::{Element, FrontApp, Memory};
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
    let main = match Brain::new(&shell.settings.model) {
        Ok(b) => b,
        Err(e) => return finish_with_error(run, &shell, e.to_string()),
    };
    let opener = match shell.settings.open_model.as_ref().map(Brain::new) {
        Some(Err(e)) => return finish_with_error(run, &shell, e.to_string()),
        other => other.and_then(Result::ok),
    };
    shell.run.begin();
    let end = queue(app, &shell, &mut run, &main, opener.as_ref(), &input.text);
    shell.run.end();
    let end = end?;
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

/// Runs the request's steps in order. With an open model set, steps that open or
/// switch to something go to it. A step that does not end in done stops the queue.
fn queue(
    app: &AppHandle,
    shell: &Shell,
    run: &mut Run,
    main: &Brain,
    opener: Option<&Brain>,
    request: &str,
) -> std::io::Result<String> {
    let steps = match opener {
        Some(_) => plan(request),
        None => vec![Step {
            kind: StepKind::Act,
            text: request.to_string(),
        }],
    };
    let of = steps.len() as u32;
    let mut agent = Agent {
        shell,
        run,
        hands: LiveHands::new(MacFrontApp.front()),
        control: AppControl(app.clone()),
        history: History::default(),
        turn: 0,
    };
    for (i, step) in steps.iter().enumerate() {
        let opening = step.kind == StepKind::Open;
        let brain = match opener {
            Some(o) if opening => o,
            _ => main,
        };
        agent.run.log(Event::QueueStep {
            n: i as u32 + 1,
            of,
            kind: if opening { "open" } else { "act" }.into(),
            text: step.text.clone(),
            model: brain.client.model().into(),
        })?;
        let ask = match of {
            1 => step.text.clone(),
            _ => format!("{} (part of: {request})", step.text),
        };
        let end = match opening && opener.is_some() {
            true => agent.open_step(brain, &ask)?,
            false => agent.act_step(brain, &ask)?,
        };
        if end != "done" {
            return Ok(end);
        }
    }
    Ok("done".into())
}

/// How one turn ended: its commands ran (some may have failed), or the run must end.
enum Turn {
    Ran { commands: bool, ok: bool },
    End(String),
}

/// What the turns of one run share across the steps of its queue.
struct Agent<'a> {
    shell: &'a Shell,
    run: &'a mut Run,
    hands: LiveHands,
    control: AppControl,
    history: History,
    turn: u32,
}

impl Agent<'_> {
    /// One turn: opening needs no loop, and the next step looks at the screen anyway.
    fn open_step(&mut self, brain: &Brain, request: &str) -> std::io::Result<String> {
        Ok(match self.one_turn(brain, request)? {
            Turn::End(end) => end,
            Turn::Ran { ok: true, .. } => "done".into(),
            Turn::Ran { .. } => "failed: nothing in the open step ran".into(),
        })
    }

    /// Turns until the model writes done, or a limit is reached.
    fn act_step(&mut self, brain: &Brain, request: &str) -> std::io::Result<String> {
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
        self.history.set_elements(elements.clone());
        self.hands.set_elements(elements);
        let mut ok = false;
        let (history, run) = (&mut self.history, &mut *self.run);
        let outcome = run_batch(&parsed.commands, &mut self.hands, &self.control, &mut |e| {
            ok |= matches!(e, Event::ExecutionResult { ok: true, .. });
            history.record(n, &e);
            let _ = run.log(e);
        });
        Ok(match outcome {
            // A failed step goes into the history, and the model tries another way.
            Outcome::Continue | Outcome::Failed(_) => Turn::Ran {
                commands: !parsed.commands.is_empty(),
                ok,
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
