//! Words the speech model writes for noise, music or talk not meant for Pebble.

const FILLER: &[&str] = &[
    "okay", "ok", "yeah", "yes", "yep", "yup", "no", "nope", "just", "um", "uh", "hmm", "mm",
    "mhm", "oh", "ah", "so", "right", "alright", "well", "huh", "thanks", "thank", "you", "bye",
    "hi", "hello",
];

/// True when every word heard is a filler word, as in "Okay." or "Yeah, yeah."
pub fn is_filler(text: &str) -> bool {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect();
    words.iter().all(|w| FILLER.contains(&w.as_str()))
}
