/// The installed app whose name is closest to `name`, so a misheard name such as
/// "Oden" still opens Odyn. None if no name is close enough.
pub fn closest_app<'a>(name: &str, installed: &'a [String]) -> Option<&'a str> {
    let wanted = squash(name);
    let limit = (wanted.chars().count() / 4).clamp(1, 2);
    installed
        .iter()
        .map(|app| (distance(&wanted, &squash(app)), app))
        .filter(|(d, _)| *d <= limit)
        .min_by_key(|(d, _)| *d)
        .map(|(_, app)| app.as_str())
}

/// Lowercase letters and digits only: "Visual Studio Code" and "visual-studio code" match.
fn squash(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Levenshtein distance over chars.
fn distance(a: &str, b: &str) -> usize {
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
