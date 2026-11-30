use std::sync::RwLock;

/// Search engine used when the address bar input is not a URL.
static SEARCH_URL: RwLock<&'static str> = RwLock::new("https://www.google.com/search?q=");

/// Sets the search address that queries are appended to.
pub fn set_search_url(url: &'static str) {
    if let Ok(mut current) = SEARCH_URL.write() {
        *current = url;
    }
}

/// Turns what the user typed into the address bar into a URL to load.
///
/// - Text with a scheme (`https://`, `about:`, `file://`) is used as is.
/// - Text that looks like a host (`example.com`, `localhost:8080`) gets `https://`.
/// - Anything else becomes a web search.
pub fn normalize_input(input: &str) -> String {
    let input = input.trim();
    if input.is_empty() {
        return "about:blank".to_string();
    }
    if has_scheme(input) {
        return input.to_string();
    }
    if looks_like_host(input) {
        return format!("https://{input}");
    }
    let search = SEARCH_URL
        .read()
        .map_or("https://www.google.com/search?q=", |s| *s);
    format!("{search}{}", encode_query(input))
}

fn has_scheme(input: &str) -> bool {
    match input.split_once(':') {
        Some((scheme, rest)) => {
            let known = matches!(scheme, "about" | "data" | "file" | "http" | "https");
            known
                || (rest.starts_with("//")
                    && !scheme.is_empty()
                    && scheme
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c)))
        }
        None => false,
    }
}

fn looks_like_host(input: &str) -> bool {
    if input.contains(char::is_whitespace) {
        return false;
    }
    let host = input.split(['/', '?', '#']).next().unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |(name, port)| {
        if port.chars().all(|c| c.is_ascii_digit()) {
            name
        } else {
            host
        }
    });
    name == "localhost" || (name.contains('.') && !name.starts_with('.') && !name.ends_with('.'))
}

fn encode_query(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::normalize_input;

    #[test]
    fn keeps_urls_with_scheme() {
        assert_eq!(
            normalize_input("https://example.com"),
            "https://example.com"
        );
        assert_eq!(normalize_input("about:blank"), "about:blank");
        assert_eq!(normalize_input("file:///tmp/a.html"), "file:///tmp/a.html");
    }

    #[test]
    fn adds_https_to_hosts() {
        assert_eq!(normalize_input("example.com"), "https://example.com");
        assert_eq!(
            normalize_input(" rust-lang.org/learn "),
            "https://rust-lang.org/learn"
        );
        assert_eq!(normalize_input("localhost:8080"), "https://localhost:8080");
    }

    #[test]
    fn searches_everything_else() {
        assert_eq!(
            normalize_input("rust browser"),
            "https://www.google.com/search?q=rust+browser"
        );
        assert_eq!(
            normalize_input("c++"),
            "https://www.google.com/search?q=c%2B%2B"
        );
        assert_eq!(
            normalize_input("hello"),
            "https://www.google.com/search?q=hello"
        );
    }

    #[test]
    fn empty_input_is_blank_page() {
        assert_eq!(normalize_input("   "), "about:blank");
    }
}
