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

/// The words that name a site in its tab titles: "music.youtube.com" is "music youtube".
pub fn site_name(url: &str) -> String {
    let host = ::url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_lowercase))
        .unwrap_or_default();
    let parts: Vec<&str> = host.trim_start_matches("www.").split('.').collect();
    match parts.len() {
        0 | 1 => host,
        n => parts[..n - 1].join(" "),
    }
}
