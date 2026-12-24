//! pebble-eval run [--model NAME] [--open-model NAME] [--base-url URL] [--dialect pebble|tools] [--only TEXT]
//! pebble-eval add RUN_FOLDER STEP CASE_ID EXPECT_JSON
//! Cases live in ~/Library/Application Support/Pebble/evals, outside the repository,
//! because they hold the owner's screenshots.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use pebble_core::command::Dialect;
use pebble_core::queue::{StepKind, plan};
use pebble_eval::{Case, Expect};
use pebble_model::{Message, ModelClient, ModelConfig};
use serde_json::{Value, json};

fn evals_dir() -> PathBuf {
    let home = std::env::var("HOME").expect("HOME is set");
    Path::new(&home).join("Library/Application Support/Pebble/evals")
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let result = match args.first().map(String::as_str) {
        Some("run") => run(&args).await,
        Some("add") if args.len() == 5 => add(&args[1], &args[2], &args[3], &args[4]),
        _ => Err("usage: pebble-eval run [--model NAME] [--open-model NAME] [--base-url URL] [--dialect pebble|tools] [--only TEXT]\n       pebble-eval add RUN_FOLDER STEP CASE_ID EXPECT_JSON".into()),
    };
    if let Err(e) = result {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

async fn run(args: &[String]) -> Result<(), String> {
    let mut config = ModelConfig::default();
    if let Some(m) = flag(args, "--model") {
        config.model = m;
    }
    // Another local server, such as llama.cpp for a model Ollama cannot load yet.
    if let Some(url) = flag(args, "--base-url") {
        config.base_url = url;
    }
    let dialect = match flag(args, "--dialect").as_deref() {
        None | Some("pebble") => Dialect::Pebble,
        Some("tools") => Dialect::Tools,
        Some(other) => {
            return Err(format!("unknown dialect {other:?}: use pebble or tools"));
        }
    };
    let only = flag(args, "--only").unwrap_or_default();
    config.dialect = dialect;
    let client = ModelClient::new(&config).map_err(|e| e.to_string())?;
    // As in Pebble: an open step goes to this model, in the tools format.
    let opener = match flag(args, "--open-model") {
        Some(model) => {
            let mut c = config.clone();
            (c.model, c.dialect) = (model, Dialect::Tools);
            Some(ModelClient::new(&c).map_err(|e| e.to_string())?)
        }
        None => None,
    };
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(evals_dir().join("cases"))
        .map_err(|e| format!("no cases yet: {e}"))?
        .filter_map(|e| Some(e.ok()?.path()))
        .filter(|p| p.join("case.json").exists())
        .collect();
    dirs.sort();
    let (mut passed, mut total, mut ms_sum) = (0, 0, 0);
    let mut results = String::new();
    for dir in dirs {
        let text = std::fs::read_to_string(dir.join("case.json")).map_err(|e| e.to_string())?;
        let case: Case =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", dir.display()))?;
        if !case.id.contains(&only) {
            continue;
        }
        let jpeg = std::fs::read(dir.join("frame.jpg")).map_err(|e| e.to_string())?;
        // Only a first turn is known to be in the first step: later turns use the main model.
        let steps = plan(&case.request);
        let first_turn = matches!(case.history.as_str(), "" | "none yet");
        let (client, dialect, ask) = match &opener {
            Some(o) if first_turn && steps[0].kind == StepKind::Open => {
                let ask = match steps.len() {
                    1 => steps[0].text.clone(),
                    _ => format!("{} (part of: {})", steps[0].text, case.request),
                };
                (o, Dialect::Tools, ask)
            }
            _ => (&client, dialect, case.request.clone()),
        };
        let prompt = dialect.turn(&ask, &case.history, &case.listing());
        let body = client.body(&[
            Message::new("system", dialect.system_prompt()),
            Message::image_message("user", &prompt, &jpeg, dialect.image_first()),
        ]);
        let reply = client.chat(&body).await.map_err(|e| e.to_string())?;
        let ms = reply.ms;
        let parsed = dialect.parse(&reply.text);
        let ok = case.passes(parsed.commands.first().map(|(_, c)| c));
        report(&mut results, &case.id, ok, &reply.text, ms);
        (passed, total, ms_sum) = (passed + ok as u32, total + 1, ms_sum + ms);
    }
    if total == 0 {
        return Err("no case matched".into());
    }
    println!(
        "\n{passed}/{total} passed with {}, {:.1}s per turn",
        client.model(),
        ms_sum as f64 / total as f64 / 1000.0
    );
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let out = evals_dir().join("results");
    std::fs::create_dir_all(&out).map_err(|e| e.to_string())?;
    let name = format!("{stamp}-{}.jsonl", client.model().replace([':', '/'], "_"));
    std::fs::write(out.join(name), results).map_err(|e| e.to_string())
}

/// Builds a case from one turn of a run's trace.
fn add(run: &str, step: &str, id: &str, expect: &str) -> Result<(), String> {
    let step: u64 = step.parse().map_err(|_| "STEP must be a number")?;
    let expect: Vec<Expect> =
        serde_json::from_str(expect).map_err(|e| format!("EXPECT_JSON: {e}"))?;
    let trace =
        std::fs::read_to_string(Path::new(run).join("trace.jsonl")).map_err(|e| e.to_string())?;
    let lines: Vec<Value> = trace
        .lines()
        .filter_map(|l| serde_json::from_str(l).ok())
        .collect();
    let at = |kind: &str| {
        lines
            .iter()
            .find(|e| e["type"] == kind && e["step"] == step)
    };
    let request = lines
        .iter()
        .find(|e| e["type"] == "input_received")
        .ok_or("no request in the trace")?["text"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let seen = at("observation")
        .ok_or("this turn has no observation: the trace is older than the eval tool")?;
    // A turn ended by the completion check has no model request, only the check's question.
    let user = match at("model_request") {
        Some(r) => &r["body"]["messages"][1]["content"][0]["text"],
        None => &at("done_check").ok_or("no model request at that step")?["question"],
    };
    let history = user
        .as_str()
        .and_then(|t| t.split_once("Steps so far"))
        .and_then(|(_, rest)| rest.split_once('\n'))
        .and_then(|(_, rest)| rest.split_once("\n\n"))
        .map(|(h, _)| h.to_string())
        .ok_or("cannot find the history in the request")?;
    let frame = at("frame_saved").ok_or("no frame at that step")?["file"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let case = Case {
        id: id.into(),
        request,
        history,
        app: seen["app"].as_str().unwrap_or_default().into(),
        screen: (
            seen["screen_w"].as_f64().unwrap_or(0.0),
            seen["screen_h"].as_f64().unwrap_or(0.0),
        ),
        elements: serde_json::from_value(seen["elements"].clone()).map_err(|e| e.to_string())?,
        shortcuts: serde_json::from_value(seen["shortcuts"].clone()).unwrap_or_default(),
        expect,
        note: String::new(),
    };
    let dir = evals_dir().join("cases").join(id);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::copy(Path::new(run).join(&frame), dir.join("frame.jpg")).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(&case).map_err(|e| e.to_string())?;
    std::fs::write(dir.join("case.json"), text).map_err(|e| e.to_string())?;
    println!("added {}", dir.display());
    Ok(())
}

/// Prints one case's line and keeps its result for the results file.
fn report(results: &mut String, id: &str, ok: bool, reply: &str, ms: u64) {
    let first = reply.lines().next().unwrap_or("(no command)");
    let verdict = if ok { "PASS" } else { "FAIL" };
    println!("{verdict} {:5.1}s  {id:<32} {first}", ms as f64 / 1000.0);
    let line = json!({ "id": id, "pass": ok, "reply": reply, "ms": ms });
    results.push_str(&format!("{line}\n"));
}
