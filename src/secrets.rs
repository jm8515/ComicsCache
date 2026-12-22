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
    KNOWN.get().map(|m| m.lock().unwrap().clone()).unwrap_or_default()
}

pub fn encrypt(plain: &str) -> String {
    if plain.is_empty() {
        return String::new();
    }
    remember(plain);
    // A fresh random nonce for every value (never a fixed one).
    let nonce: [u8; 12] = rand::random();
    seal(&key(), nonce, plain)
}

/// Decrypts a stored value. Plain (legacy or empty) values are returned unchanged.
pub fn decrypt(stored: &str) -> String {
    let Some(b64) = stored.strip_prefix(PREFIX) else {
        return stored.to_string();
    };
    match open(&key(), b64) {
        Some(s) => {
            remember(&s);
            s
        }
        None => String::new(),
    }
}

/// Encrypts `plain` as `enc:v1:` + base64(nonce ‖ ciphertext ‖ tag).
fn seal(key: &[u8; 32], nonce: [u8; 12], plain: &str) -> String {
    let cipher = ChaCha20Poly1305::new(&Key::from(*key));
    let ct = cipher.encrypt(&Nonce::from(nonce), plain.as_bytes()).expect("encrypt");
    let mut out = nonce.to_vec();
    out.extend(ct);
    format!("{PREFIX}{}", base64::engine::general_purpose::STANDARD.encode(out))
}

/// Reverses `seal` for the base64 part. Bad base64, a value too short to hold a nonce,
/// a wrong key or tampered bytes all give `None` (never a panic).
fn open(key: &[u8; 32], b64: &str) -> Option<String> {
    let raw = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    // The first 12 bytes are the nonce; the rest is ciphertext + tag and can't be empty.
    let (nonce, ct) = (raw.first_chunk::<12>()?, raw.get(12..)?);
    if ct.is_empty() {
        return None;
    }
    let cipher = ChaCha20Poly1305::new(&Key::from(*key));
    let p = cipher.decrypt(&Nonce::from(*nonce), ct).ok()?;
    Some(String::from_utf8_lossy(&p).to_string())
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

    /// Key bytes 0, 1, 2 … 31, used only by these tests.
    fn test_key() -> [u8; 32] {
        core::array::from_fn(|i| i as u8)
    }
    /// "hunter22" sealed with `test_key()`, made outside this code (Python's `cryptography`
    /// ChaCha20Poly1305). Values saved by earlier versions use this same layout:
    /// base64(12-byte nonce ‖ ciphertext ‖ 16-byte tag).
    const SAVED_EARLIER: &str = "enc:v1:oKGio6SlpqeoqaqrZN4WKyiU8J+76mkM7V9BHM0CH8AtdWV8";

    #[test]
    fn same_bytes_as_earlier_versions() {
        let b64 = SAVED_EARLIER.strip_prefix(PREFIX).unwrap();
        assert_eq!(open(&test_key(), b64).as_deref(), Some("hunter22"));
        // Sealing again with the saved value's own nonce must give back the very same bytes.
        let raw = base64::engine::general_purpose::STANDARD.decode(b64).unwrap();
        let saved_nonce = *raw.first_chunk::<12>().unwrap();
        assert_eq!(seal(&test_key(), saved_nonce, "hunter22"), SAVED_EARLIER);
    }

    #[test]
    fn short_or_damaged_values_give_empty_not_panic() {
        let b64 = |bytes: &[u8]| base64::engine::general_purpose::STANDARD.encode(bytes);
        for len in [0usize, 1, 11, 12] {
            assert_eq!(open(&test_key(), &b64(&vec![7u8; len])), None, "length {len}");
            assert_eq!(decrypt(&format!("{PREFIX}{}", b64(&vec![7u8; len]))), "");
        }
        assert_eq!(decrypt("enc:v1:not base64!"), "");
        // One flipped byte fails the tag check.
        let mut raw = base64::engine::general_purpose::STANDARD.decode(&SAVED_EARLIER[PREFIX.len()..]).unwrap();
        *raw.last_mut().unwrap() ^= 1;
        assert_eq!(open(&test_key(), &b64(&raw)), None);
        // The wrong key fails too.
        assert_eq!(open(&[9u8; 32], &SAVED_EARLIER[PREFIX.len()..]), None);
    }
}
