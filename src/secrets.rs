//! Encryption for third-party secrets (indexer keys, client passwords, ComicVine key).
//! The key lives in `secret.key` beside the database; values are stored as `enc:v1:<base64>`.

use base64::Engine;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use rand::Rng;
use std::path::Path;
use std::sync::{Mutex, OnceLock};

static KEY: OnceLock<[u8; 32]> = OnceLock::new();
static KNOWN: OnceLock<Mutex<Vec<String>>> = OnceLock::new();

const PREFIX: &str = "enc:v1:";

pub fn init(data_dir: &Path) -> std::io::Result<()> {
    let path = data_dir.join("secret.key");
    let key = if let Ok(bytes) = std::fs::read(&path) {
        let mut k = [0u8; 32];
        if bytes.len() == 32 {
            k.copy_from_slice(&bytes);
            k
        } else {
            new_key(&path)?
        }
    } else {
        new_key(&path)?
    };
    let _ = KEY.set(key);
    Ok(())
}

fn new_key(path: &Path) -> std::io::Result<[u8; 32]> {
    let mut k = [0u8; 32];
    rand::rng().fill_bytes(&mut k);
    std::fs::write(path, k)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(k)
}

fn key() -> [u8; 32] {
    // Tests and tools that never called init() still get a stable per-process key.
    *KEY.get_or_init(|| {
        let mut k = [0u8; 32];
        rand::rng().fill_bytes(&mut k);
        k
    })
}

/// Remembers a plain secret so the logger can redact it.
pub fn remember(plain: &str) {
    if plain.len() < 4 {
        return;
    }
    let m = KNOWN.get_or_init(|| Mutex::new(Vec::new()));
    let mut v = m.lock().unwrap();
    if !v.iter().any(|x| x == plain) {
        v.push(plain.to_string());
    }
}

pub fn known_secrets() -> Vec<String> {
    KNOWN
        .get()
        .map(|m| m.lock().unwrap().clone())
        .unwrap_or_default()
}

pub fn encrypt(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    remember(plain);
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key()));
    // A fresh random nonce for every value (never a fixed one).
    let nonce: [u8; 12] = rand::random();
    let ct = cipher
        .encrypt(Nonce::from_slice(&nonce), plain.as_bytes())
        .expect("encrypt");
    let mut out = nonce.to_vec();
    out.extend(ct);
    format!(
        "{PREFIX}{}",
        base64::engine::general_purpose::STANDARD.encode(out)
    )
}

/// Decrypts a stored value. Plain (legacy or empty) values are returned unchanged.
pub fn decrypt(stored: &str) -> String {
    let Some(b64) = stored.strip_prefix(PREFIX) else {
        return stored.to_string();
    };
    let Ok(raw) = base64::engine::general_purpose::STANDARD.decode(b64) else {
        return String::new();
    };
    if raw.len() < 13 {
        return String::new();
    }
    let cipher = ChaCha20Poly1305::new(Key::from_slice(&key()));
    match cipher.decrypt(Nonce::from_slice(&raw[..12]), &raw[12..]) {
        Ok(p) => {
            let s = String::from_utf8_lossy(&p).to_string();
            remember(&s);
            s
        }
        Err(_) => String::new(),
    }
}

/// For display: "abcd…" style masking.
pub fn mask(plain: &str) -> String {
    if plain.is_empty() {
        String::new()
    } else {
        format!("{}••••••", plain.chars().take(3).collect::<String>())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let e = encrypt("hunter22");
        assert!(e.starts_with(PREFIX));
        assert!(!e.contains("hunter22"));
        assert_eq!(decrypt(&e), "hunter22");
        assert_eq!(decrypt("plain"), "plain");
        assert_eq!(encrypt(""), "");
    }
}
