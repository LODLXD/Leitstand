//! Pairing with the device and checking its signed events
//! (docs/PROTOCOL.md, docs/SECURITY.md).
//!
//! Key presses come over USB, and anything on the line could send them.
//! After pairing, the device signs every event with a key only it and this
//! Mac know, over a nonce the Mac sends per connection and a rising counter.
//! Same computation as firmware/src/pairing.cpp; both test suites use the
//! same vectors.

use sha2::{Digest, Sha256};

pub const KEY_LEN: usize = 32;
pub const NONCE_LEN: usize = 16;
/// The signature is the first 16 bytes of HMAC-SHA256
const SIG_LEN: usize = 16;

pub type Key = [u8; KEY_LEN];

/// HMAC-SHA256 (RFC 2104) over the parts, one after the other.
pub fn hmac_sha256(key: &[u8], parts: &[&[u8]]) -> [u8; 32] {
    let mut block = [0u8; 64];
    if key.len() > 64 {
        block[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        block[..key.len()].copy_from_slice(key);
    }
    let mut inner = Sha256::new();
    inner.update(block.map(|b| b ^ 0x36));
    for part in parts {
        inner.update(part);
    }
    let mut outer = Sha256::new();
    outer.update(block.map(|b| b ^ 0x5c));
    outer.update(inner.finalize());
    outer.finalize().into()
}

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn from_hex<const N: usize>(hex: &str) -> Option<[u8; N]> {
    if hex.len() != 2 * N || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

/// The six digits device and Mac show while pairing, to compare by eye.
pub fn code(key: &Key) -> String {
    let d = hmac_sha256(key, &[b"leitstand-pairing-code"]);
    let n = u32::from_be_bytes([d[0], d[1], d[2], d[3]]) % 1_000_000;
    format!("{:03} {:03}", n / 1000, n % 1000)
}

/// Checks the events of one connection: right key, right nonce, counter
/// always rising (a recorded line cannot be played again).
#[derive(Debug, Clone)]
pub struct Verifier {
    key: Key,
    nonce: String,
    last: u64,
}

impl Verifier {
    pub fn new(key: Key, nonce: &[u8; NONCE_LEN]) -> Self {
        Self { key, nonce: to_hex(nonce), last: 0 }
    }

    /// Whether `line` (as received, newline allowed) carries a valid
    /// signature with a counter above all accepted before.
    pub fn verify(&mut self, line: &str) -> bool {
        let line = line.trim_end_matches(['\r', '\n']);
        // `...,"ctr":N,"sig":"<32 hex>"}`: the signature covers everything
        // before `,"sig":`, bytes as sent
        let Some(at) = line.rfind(",\"sig\":\"") else { return false };
        let (signed, rest) = line.split_at(at);
        let Some(sig) = rest.strip_prefix(",\"sig\":\"").and_then(|r| r.strip_suffix("\"}")) else { return false };
        let Some(sig) = from_hex::<SIG_LEN>(sig) else { return false };
        let Some(counter) = signed.rfind(",\"ctr\":").and_then(|i| signed[i + 7..].parse::<u64>().ok()) else { return false };
        let expected = hmac_sha256(&self.key, &[self.nonce.as_bytes(), signed.as_bytes()]);
        // Compared without stopping at the first difference
        let same = expected[..SIG_LEN].iter().zip(sig).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0;
        if !same || counter <= self.last {
            return false;
        }
        self.last = counter;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> Key {
        std::array::from_fn(|i| i as u8)
    }

    fn nonce() -> [u8; NONCE_LEN] {
        std::array::from_fn(|i| i as u8)
    }

    #[test]
    fn hmac_matches_rfc_4231_case_2() {
        assert_eq!(
            to_hex(&hmac_sha256(b"Jefe", &[b"what do ya ", b"want for nothing?"])),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn code_and_hex_match_the_firmware() {
        assert_eq!(code(&key()), "811 702");
        assert_eq!(from_hex::<2>("aB01"), Some([0xab, 0x01]));
        assert_eq!(from_hex::<2>("ab0"), None);
        assert_eq!(from_hex::<2>("ab0g"), None);
        assert_eq!(from_hex::<2>("äb"), None);
        assert_eq!(from_hex::<2>("+a01"), None, "no signs");
    }

    #[test]
    fn accepts_what_the_firmware_signs_once() {
        let mut v = Verifier::new(key(), &nonce());
        let line = "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"ctr\":1,\"sig\":\"3d711ee21822bfb17e5c6130646ed2b9\"}\n";
        assert!(v.verify(line));
        assert!(!v.verify(line), "played again");
        let paired = "{\"evt\":\"paired\",\"ctr\":1,\"sig\":\"465b8ca7b7b933b37dea782384359a89\"}";
        assert!(Verifier::new(key(), &nonce()).verify(paired));
    }

    #[test]
    fn refuses_forged_changed_or_foreign_lines() {
        let good = "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"ctr\":1,\"sig\":\"3d711ee21822bfb17e5c6130646ed2b9\"}";
        for line in [
            "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\"}",
            "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"long\",\"ctr\":1,\"sig\":\"3d711ee21822bfb17e5c6130646ed2b9\"}",
            "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"ctr\":1,\"sig\":\"3d711ee21822bfb17e5c6130646ed2b8\"}",
            "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"ctr\":1,\"sig\":\"3d711ee2\"}",
            "{\"evt\":\"key\",\"key\":\"confirm\",\"press\":\"short\",\"sig\":\"3d711ee21822bfb17e5c6130646ed2b9\"}",
            "",
        ] {
            assert!(!Verifier::new(key(), &nonce()).verify(line), "{line}");
        }
        // Another connection (nonce) or another key
        assert!(!Verifier::new(key(), &[9; NONCE_LEN]).verify(good));
        assert!(!Verifier::new([7; KEY_LEN], &nonce()).verify(good));
    }
}
