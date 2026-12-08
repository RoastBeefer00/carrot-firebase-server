//! The session cookie: URL-safe base64 of an AES-256-GCM nonce, ciphertext and
//! tag, holding the user's id. Port of the cookie code in `db/db.go` and
//! `handlers/auth.go`, which keeps existing sessions valid.

use aes_gcm::aead::{Aead, AeadCore, OsRng};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use base64::{Engine, alphabet};

pub const COOKIE_NAME: &str = "userid";
const NONCE_LEN: usize = 12;

/// Go's `base64.URLEncoding`: padded, and lenient about unused trailing bits.
const BASE64: GeneralPurpose = GeneralPurpose::new(
    &alphabet::URL_SAFE,
    GeneralPurposeConfig::new()
        .with_decode_padding_mode(DecodePaddingMode::RequireCanonical)
        .with_decode_allow_trailing_bits(true),
);

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("failed to decode encryption key")]
    BadKey,
    #[error("Encryption key must be 32 bytes long (decoded)")]
    KeyLength,
    #[error("failed to read user ID cookie")]
    Invalid,
    #[error("failed to encrypt user ID")]
    Encrypt,
}

#[derive(Clone)]
pub struct Sessions(Aes256Gcm);

impl Sessions {
    /// From `ENCRYPTION_KEY_BASE64`.
    pub fn new(key_base64: &str) -> Result<Self, Error> {
        let key = BASE64.decode(key_base64).map_err(|_| Error::BadKey)?;
        Aes256Gcm::new_from_slice(&key)
            .map(Self)
            .map_err(|_| Error::KeyLength)
    }

    /// The cookie value for a user id.
    pub fn seal(&self, uid: &str) -> Result<String, Error> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let sealed = self
            .0
            .encrypt(&nonce, uid.as_bytes())
            .map_err(|_| Error::Encrypt)?;
        Ok(BASE64.encode([nonce.as_slice(), &sealed].concat()))
    }

    /// The user id in a cookie value, if it was made with this key.
    pub fn open(&self, value: &str) -> Result<String, Error> {
        let data = BASE64.decode(value).map_err(|_| Error::Invalid)?;
        let (nonce, sealed) = data.split_at_checked(NONCE_LEN).ok_or(Error::Invalid)?;
        let plain = self
            .0
            .decrypt(Nonce::from_slice(nonce), sealed)
            .map_err(|_| Error::Invalid)?;
        String::from_utf8(plain).map_err(|_| Error::Invalid)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DEV_KEY: &str = "bG9jYWwtZGV2LW9ubHktbm90LWEtcmVhbC1zZWNyZXQ=";

    #[test]
    fn opens_a_cookie_made_by_go() {
        // From rust/port/fixtures/cookies.json, sealed by Go with the dev key.
        let cookies = include_str!("../../rust/port/fixtures/cookies.json");
        let value = cookies
            .split("\"user\":\"")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap_or_default();
        let sessions = Sessions::new(DEV_KEY).expect("a valid key");
        assert_eq!(sessions.open(value).ok().as_deref(), Some("test-user"));
    }

    #[test]
    fn round_trips_and_rejects_tampering() {
        let sessions = Sessions::new(DEV_KEY).expect("a valid key");
        let value = sessions.seal("1234567890").expect("sealed");
        assert_eq!(sessions.open(&value).ok().as_deref(), Some("1234567890"));
        for bad in ["", "not-base64!", "YWJj", &value[..value.len() - 4]] {
            assert!(sessions.open(bad).is_err(), "{bad}");
        }
        assert!(matches!(Sessions::new("YWJj"), Err(Error::KeyLength)));
    }
}
