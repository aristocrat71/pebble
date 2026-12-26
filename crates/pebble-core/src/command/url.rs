/// Accepts http and https URLs. A bare host such as `youtube.com` gets `https://`.
pub fn parse_url(target: &str) -> Result<String, String> {
    let target = target.trim_matches(|c| c == '"' || c == '<' || c == '>');
    if target.is_empty() || target.contains(char::is_whitespace) {
        return Err("open url needs one URL".into());
    }
    let with_scheme = if target.contains("://") {
        target.to_string()
    } else {
        format!("https://{target}")
    };
    let url = ::url::Url::parse(&with_scheme).map_err(|e| format!("bad url: {e}"))?;
    if !matches!(url.scheme(), "http" | "https")
        || url
            .host_str()
            .is_none_or(|h| !h.contains('.') && h != "localhost")
    {
        return Err(format!("only web addresses can be opened, not {target:?}"));
    }
    Ok(url.to_string())
}

/// True if a browser tab with this title likely shows the site of `url`. Titles carry no
/// address, so this checks for the site's name, and for a subdomain such as music too.
pub fn tab_matches(title: &str, url: &str) -> bool {
    let Some(host) = ::url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_lowercase))
    else {
        return false;
    };
    let parts: Vec<&str> = host.trim_start_matches("www.").split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    let title = title.to_lowercase();
    let mut words = vec![parts[parts.len() - 2]];
    words.extend(&parts[..parts.len() - 2]);
    words.iter().all(|w| w.len() >= 3 && title.contains(w))
}

/// The open tabs that show the site of `url`, as indexes into `titles`. Sites end their
/// titles with their name, as in "Some video - YouTube", so tabs that do are kept and
/// tabs that only contain it, as "YouTube Music" does, count only when none do.
pub fn tabs_for(url: &str, titles: &[String]) -> Vec<usize> {
    let site = site_words(url);
    let matching: Vec<usize> = (0..titles.len())
        .filter(|&i| tab_matches(&titles[i], url))
        .collect();
    let ends_with_site = |i: &usize| {
        let lower = titles[*i].to_lowercase();
        let last = lower
            .split(|c: char| !c.is_alphanumeric())
            .rfind(|w| !w.is_empty());
        last.is_some_and(|w| site.iter().any(|s| s == w))
    };
    let strong: Vec<usize> = matching.iter().copied().filter(ends_with_site).collect();
    if strong.is_empty() { matching } else { strong }
}

/// The site's name and any subdomain words: "music.youtube.com" is youtube and music.
fn site_words(url: &str) -> Vec<String> {
    let Some(host) = ::url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_lowercase))
    else {
        return Vec::new();
    };
    let parts: Vec<&str> = host.trim_start_matches("www.").split('.').collect();
    match parts.len() {
        0 | 1 => Vec::new(),
        n => parts[..n - 1].iter().map(|p| p.to_string()).collect(),
    }
}
