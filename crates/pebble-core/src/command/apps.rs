/// The installed app whose name is closest to `name`, so a misheard name such as
/// "Oden" still opens Odyn. Else the app whose name has every word, so "settings"
/// finds System Settings. None if no name is close enough.
pub fn closest_app<'a>(name: &str, installed: &'a [String]) -> Option<&'a str> {
    let wanted = squash(name);
    let limit = (wanted.chars().count() / 4).clamp(1, 2);
    installed
        .iter()
        .map(|app| (distance(&wanted, &squash(app)), app))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, app)| app.as_str())
        .or_else(|| app_with_words(name, installed))
}

fn app_with_words<'a>(name: &str, installed: &'a [String]) -> Option<&'a str> {
    let said: Vec<String> = name.split_whitespace().map(squash).collect();
    if said.iter().all(String::is_empty) {
        return None;
    }
    // Short words get no typo room: "tv" must not find every two-letter word.
    let close = |w: &str, a: &str| distance(w, a) <= (w.chars().count() / 4).min(2);
    installed
        .iter()
        .filter_map(|app| {
            let has: Vec<String> = app.split_whitespace().map(squash).collect();
            let all = said.iter().all(|w| has.iter().any(|a| close(w, a)));
            let extra = has.len() - said.len().min(has.len());
            // An app's last word is its noun: "settings" is System Settings, not Settings Sync.
            let ends_same = matches!((said.last(), has.last()), (Some(w), Some(a)) if close(w, a));
            all.then_some((extra, !ends_same, app.len(), app))
        })
        .min_by_key(|(extra, other_end, len, _)| (*extra, *other_end, *len))
        .map(|(_, _, _, app)| app.as_str())
}

/// Lowercase letters and digits only: "Visual Studio Code" and "visual-studio code" match.
fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Levenshtein distance over chars.
pub(crate) fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != *cb)).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}
