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
