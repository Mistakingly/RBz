//! Tab sharing between two browsers (Anna and her partner).
//!
//! Each browser sends the tabs it has open to a small online relay (a
//! Firebase Realtime Database, or anything with the same REST interface)
//! every few seconds and reads the other browser's. Both browsers share a
//! pairing code: it picks the room on the relay and is the key everything
//! is encrypted with (ChaCha20-Poly1305), so the relay only ever stores
//! unreadable data. Sharing is off until set up, can be paused at any time,
//! and tabs marked private are never sent.

use std::time::{SystemTime, UNIX_EPOCH};

/// One open tab, as shared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedTab {
    pub title: String,
    pub url: String,
    /// The tab being looked at right now.
    pub active: bool,
    pub audio: bool,
}

/// What another browser shares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Partner {
    pub name: String,
    /// When it last wrote its tabs, in seconds since 1970.
    pub updated: u64,
    /// Whether it has paused sharing (its tabs are then not listed).
    pub paused: bool,
    /// Whether its window is in the foreground.
    pub focused: bool,
    pub tabs: Vec<SharedTab>,
}

impl Partner {
    /// "now", "2 min ago", ... for when it last wrote.
    pub fn seen(&self, now: u64) -> String {
        let ago = now.saturating_sub(self.updated);
        match ago {
            0..=20 => "now".to_string(),
            21..=3599 => format!("{} min ago", ago.div_ceil(60)),
            3600..=86_399 => format!("{} h ago", ago / 3600),
            _ => format!("{} d ago", ago / 86_400),
        }
    }

    /// Whether the other browser is open (it writes every few seconds).
    pub fn online(&self, now: u64) -> bool {
        now.saturating_sub(self.updated) <= 20
    }
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn clean(text: &str) -> String {
    text.replace(['\t', '\n', '\r'], " ")
}

pub fn serialize(me: &Partner) -> String {
    let mut out = format!(
        "rbz-tabs\t1\nname\t{}\nupdated\t{}\npaused\t{}\nfocused\t{}\n",
        clean(&me.name),
        me.updated,
        me.paused,
        me.focused
    );
    if !me.paused {
        for tab in &me.tabs {
            out.push_str(&format!(
                "tab\t{}\t{}\t{}\t{}\n",
                u8::from(tab.active),
                u8::from(tab.audio),
                clean(&tab.url),
                clean(&tab.title)
            ));
        }
    }
    out
}

pub fn parse(text: &str) -> Option<Partner> {
    let mut lines = text.lines();
    if !lines.next()?.starts_with("rbz-tabs\t") {
        return None;
    }
    let mut partner = Partner {
        name: String::new(),
        updated: 0,
        paused: false,
        focused: false,
        tabs: Vec::new(),
    };
    for line in lines {
        let mut fields = line.split('\t');
        match fields.next() {
            Some("name") => partner.name = fields.next().unwrap_or("").to_string(),
            Some("updated") => partner.updated = fields.next()?.parse().ok()?,
            Some("paused") => partner.paused = fields.next() == Some("true"),
            Some("focused") => partner.focused = fields.next() == Some("true"),
            Some("tab") => {
                let active = fields.next() == Some("1");
                let audio = fields.next() == Some("1");
                let url = fields.next().unwrap_or("").to_string();
                let title = fields.next().unwrap_or("").to_string();
                // Only web pages; a file could hold anything.
                if url.starts_with("http://") || url.starts_with("https://") {
                    partner.tabs.push(SharedTab {
                        title,
                        url,
                        active,
                        audio,
                    });
                }
            }
            _ => {}
        }
    }
    (!partner.name.is_empty()).then_some(partner)
}

/// Where on the relay a pair of browsers meets, and their shared key.
#[derive(Clone)]
pub struct Pairing {
    room: String,
    key: [u8; 32],
}

impl std::fmt::Debug for Pairing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pairing({})", self.room)
    }
}

const CODE_PREFIX: &str = "rbz-";

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0u8; N];
    getrandom::getrandom(&mut bytes).expect("no system random source");
    bytes
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A new pairing code to give to the other browser.
pub fn new_code() -> String {
    use base64::Engine;
    format!(
        "{CODE_PREFIX}{}",
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(random::<24>())
    )
}

/// A new id for this browser on the relay.
pub fn new_device_id() -> String {
    hex(&random::<12>())
}

/// The room and key for a pairing code, if it is one.
pub fn pairing(code: &str) -> Option<Pairing> {
    use base64::Engine;
    use sha2::{Digest, Sha256};
    let secret = base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(code.trim().strip_prefix(CODE_PREFIX)?)
        .ok()?;
    if secret.len() != 24 {
        return None;
    }
    let derive = |label: &[u8]| -> [u8; 32] {
        let mut hash = Sha256::new();
        hash.update(b"rbz-share-v1/");
        hash.update(label);
        hash.update(&secret);
        hash.finalize().into()
    };
    Some(Pairing {
        room: hex(&derive(b"room")[..16]),
        key: derive(b"key"),
    })
}

fn seal(key: &[u8; 32], text: &str) -> String {
    use base64::Engine;
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};
    let nonce = random::<12>();
    let cipher = ChaCha20Poly1305::new(key.into());
    let mut out = nonce.to_vec();
    out.extend(
        cipher
            .encrypt(Nonce::from_slice(&nonce), text.as_bytes())
            .expect("encryption cannot fail"),
    );
    base64::engine::general_purpose::STANDARD.encode(out)
}

fn open(key: &[u8; 32], sealed: &str) -> Option<String> {
    use base64::Engine;
    use chacha20poly1305::aead::{Aead, KeyInit};
    use chacha20poly1305::{ChaCha20Poly1305, Nonce};
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(sealed)
        .ok()?;
    if bytes.len() < 12 {
        return None;
    }
    let (nonce, data) = bytes.split_at(12);
    let plain = ChaCha20Poly1305::new(key.into())
        .decrypt(Nonce::from_slice(nonce), data)
        .ok()?;
    String::from_utf8(plain).ok()
}

/// The relay's address without a trailing slash, if it looks like one.
pub fn relay_base(url: &str) -> Option<String> {
    let url = url.trim().trim_end_matches('/');
    // Plain http only to this computer, for testing.
    let host = url.strip_prefix("https://").or_else(|| {
        url.strip_prefix("http://")
            .filter(|h| h.starts_with("127.0.0.1:") || h.starts_with("localhost:"))
    })?;
    let ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'));
    ok.then(|| url.to_string())
}

/// The `"key":"value"` pairs of a flat JSON object of strings, which is all
/// the relay returns (ids are hex and values base64, so nothing is escaped).
fn string_pairs(json: &str) -> Vec<(String, String)> {
    let parts: Vec<&str> = json.split('"').collect();
    let mut pairs = Vec::new();
    let mut i = 1;
    while i + 2 < parts.len() {
        if parts[i + 1].trim() == ":" {
            pairs.push((parts[i].to_string(), parts[i + 2].to_string()));
            i += 4;
        } else {
            i += 2;
        }
    }
    pairs
}

fn curl(args: &[&str], body: Option<&str>) -> Result<String, String> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut command = Command::new("curl");
    command
        .args(["--fail", "--silent", "--show-error", "--max-time", "10"])
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = command.spawn().map_err(|e| format!("curl: {e}"))?;
    if let Some(mut stdin) = child.stdin.take()
        && let Some(body) = body
    {
        let _ = stdin.write_all(body.as_bytes());
    }
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&output.stderr);
        Err(err.trim().trim_start_matches("curl: ").to_string())
    }
}

/// Sends this browser's tabs (when `me` is given) and reads the others'.
/// Blocking: call it off the UI thread.
pub fn exchange(
    relay: &str,
    pairing: &Pairing,
    device: &str,
    me: Option<&Partner>,
) -> Result<Vec<Partner>, String> {
    let room = format!("{relay}/rbz/{}", pairing.room);
    if let Some(me) = me {
        let body = format!("\"{}\"", seal(&pairing.key, &serialize(me)));
        let url = format!("{room}/{device}.json");
        curl(
            &[
                "-X",
                "PUT",
                "-H",
                "Content-Type: application/json",
                "--data-binary",
                "@-",
                &url,
            ],
            Some(&body),
        )?;
    }
    let json = curl(&[&format!("{room}.json")], None)?;
    let mut others: Vec<Partner> = string_pairs(&json)
        .into_iter()
        .filter(|(id, _)| id != device)
        .filter_map(|(_, sealed)| parse(&open(&pairing.key, &sealed)?))
        .collect();
    others.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(others)
}

/// A name for this browser: the user's account name.
pub fn default_name() -> String {
    std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "RBz".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Partner {
        Partner {
            name: "Anna".into(),
            updated: 100,
            paused: false,
            focused: true,
            tabs: vec![
                SharedTab {
                    title: "Music\tmix".into(),
                    url: "https://www.youtube.com/watch?v=x".into(),
                    active: true,
                    audio: true,
                },
                SharedTab {
                    title: "Mail".into(),
                    url: "https://mail.google.com/".into(),
                    active: false,
                    audio: false,
                },
            ],
        }
    }

    #[test]
    fn round_trips() {
        let mut expected = sample();
        expected.tabs[0].title = "Music mix".into();
        assert_eq!(parse(&serialize(&sample())), Some(expected));
    }

    #[test]
    fn paused_shares_no_tabs() {
        let mut me = sample();
        me.paused = true;
        let parsed = parse(&serialize(&me)).unwrap();
        assert!(parsed.paused && parsed.tabs.is_empty());
    }

    #[test]
    fn rejects_junk_and_non_web_urls() {
        assert_eq!(parse("hello"), None);
        let text = "rbz-tabs\t1\nname\tB\nupdated\t5\ntab\t0\t0\tfile:///c:/x\tx\n";
        assert!(parse(text).unwrap().tabs.is_empty());
    }

    #[test]
    fn pairing_codes_work_and_encrypt() {
        let code = new_code();
        let a = pairing(&code).unwrap();
        let b = pairing(&format!(" {code} ")).unwrap();
        assert_eq!(a.room, b.room);
        let sealed = seal(&a.key, "hello");
        assert!(!sealed.contains("hello"));
        assert_eq!(open(&b.key, &sealed).as_deref(), Some("hello"));
        let other = pairing(&new_code()).unwrap();
        assert_ne!(other.room, a.room);
        assert_eq!(open(&other.key, &sealed), None);
        assert!(pairing("rbz-short").is_none() && pairing("nope").is_none());
    }

    #[test]
    fn reads_relay_json() {
        let json = r#"{"ab12":"AAA+/=","cd34" : "BBB"}"#;
        assert_eq!(
            string_pairs(json),
            vec![
                ("ab12".into(), "AAA+/=".into()),
                ("cd34".into(), "BBB".into())
            ]
        );
        assert!(string_pairs("null").is_empty());
    }

    #[test]
    fn checks_relay_urls() {
        assert_eq!(
            relay_base("https://x-default-rtdb.firebaseio.com/ ").as_deref(),
            Some("https://x-default-rtdb.firebaseio.com")
        );
        assert!(relay_base("http://x.com").is_none());
        assert!(relay_base("https://x.com/a?b").is_none());
    }
}
