//! Splits a request into a queue of steps by keywords, so each step can go to the model
//! that does it best. No model call: a keyword split costs nothing.

/// What a step does, which picks the model that runs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepKind {
    /// Opens or switches to an app, a site or a tab. One turn.
    Open,
    /// Anything else. A full loop that ends on `done`.
    Act,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub kind: StepKind,
    pub text: String,
}

const OPEN_WORDS: [&str; 3] = ["open", "launch", "switch"];
const JOINS: [&str; 2] = ["and", "then"];
/// A one-word part after an open step, such as "Firefox" in "open YouTube and
/// Firefox", is another thing to open, not a new step.
const SHORT_PART: usize = 1;

/// The steps of `request`, in order. A request with no open part is one Act step.
pub fn plan(request: &str) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for part in parts(request) {
        let first = part
            .split_whitespace()
            .next()
            .unwrap_or_default()
            .to_lowercase();
        let kind = match OPEN_WORDS.contains(&first.as_str()) {
            true => StepKind::Open,
            false => StepKind::Act,
        };
        match steps.last_mut() {
            Some(last)
                if kind == StepKind::Act
                    && last.kind == StepKind::Open
                    && part.split_whitespace().count() <= SHORT_PART =>
            {
                last.text = format!("{} and {part}", last.text);
            }
            Some(last) if kind == StepKind::Act && last.kind == StepKind::Act => {
                last.text = format!("{} and {part}", last.text);
            }
            _ => steps.push(Step { kind, text: part }),
        }
    }
    if steps.is_empty() {
        steps.push(Step {
            kind: StepKind::Act,
            text: request.trim().to_string(),
        });
    }
    steps
}

/// Cuts at "and", "then", commas and semicolons.
fn parts(request: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut words: Vec<&str> = Vec::new();
    let mut cut = |words: &mut Vec<&str>| {
        if !words.is_empty() {
            parts.push(words.join(" "));
            words.clear();
        }
    };
    for word in request.split_whitespace() {
        if JOINS.contains(&word.to_lowercase().as_str()) {
            cut(&mut words);
            continue;
        }
        let bare = word.trim_end_matches([',', ';']);
        if !bare.is_empty() {
            words.push(bare);
        }
        if bare.len() < word.len() {
            cut(&mut words);
        }
    }
    cut(&mut words);
    parts
}
