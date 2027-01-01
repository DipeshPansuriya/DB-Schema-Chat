//! Sealing and password hashing, in the reference's formats, and the sealed sign-in cookie.

use std::num::NonZeroU32;

use aws_lc_rs::aead::{AES_256_GCM, Aad, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use aws_lc_rs::{constant_time, hkdf, pbkdf2, rand};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

/// Randomness and sealing with a valid key fail only when the system itself is broken.
const SYSTEM: &str = "the system's cryptography works";

fn random<const N: usize>() -> [u8; N] {
    let mut bytes = [0; N];
    rand::fill(&mut bytes).expect(SYSTEM);
    bytes
}

/// AES-256-GCM. Layout: nonce (12), cipher text, tag (16).
pub(crate) struct SecretBox(LessSafeKey);

impl SecretBox {
    fn new(key: &[u8]) -> Self {
        Self(LessSafeKey::new(UnboundKey::new(&AES_256_GCM, key).expect("the key is 32 bytes")))
    }

    pub fn seal(&self, value: &[u8]) -> Vec<u8> {
        let nonce = random::<NONCE_LEN>();
        let mut body = value.to_vec();
        self.0.seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::empty(), &mut body).expect(SYSTEM);
        [nonce.as_slice(), &body].concat()
    }

    /// `None` when the bytes are damaged or another key sealed them.
    pub fn open(&self, sealed: &[u8]) -> Option<Vec<u8>> {
        let (nonce, body) = sealed.split_at_checked(NONCE_LEN)?;
        let mut body = body.to_vec();
        let nonce = Nonce::try_assume_unique_for_key(nonce).ok()?;
        let length = self.0.open_in_place(nonce, Aad::empty(), &mut body).ok()?.len();
        body.truncate(length);
        Some(body)
    }
}

/// The stored-secret box and the cookie box, which has a key of its own derived from the master key.
pub(crate) fn keys(master_key: Option<&str>) -> Result<(SecretBox, Cookies), String> {
    let key = STANDARD
        .decode(master_key.unwrap_or_default().trim())
        .ok()
        .filter(|key| key.len() == 32)
        .ok_or("APP_MASTER_KEY must be 32 random bytes in base64 (see .env.example).")?;
    let mut derived = [0; 32];
    hkdf::Salt::new(hkdf::HKDF_SHA256, &[])
        .extract(&key)
        .expand(&[b"dbsc sign-in cookie v1"], &AES_256_GCM)
        .and_then(|okm| okm.fill(&mut derived))
        .expect(SYSTEM);
    Ok((SecretBox::new(&key), Cookies { sealer: SecretBox::new(&derived), public: false }))
}

/// Who is signed in, and until when (seconds since 1970).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(crate) struct Identity {
    pub user: i64,
    pub email: String,
    pub until: i64,
    /// The account's session number when it signed in; signing out raises it.
    pub session: i64,
    /// When the person signed in, which a renewal keeps. A cookie from before it was kept counts as old.
    #[serde(default)]
    since: i64,
    /// The second half of the sign-in, new each time: the browser sends the cookie to every port of this computer,
    /// but only our own page has the key (N4).
    key: String,
}

impl Identity {
    /// Takes the same time wherever a wrong key differs.
    pub fn has_key(&self, given: &[u8]) -> bool {
        constant_time::verify_slices_are_equal(self.key.as_bytes(), given).is_ok()
    }
}

const COOKIE: &str = "dbsc";
/// In public mode: a browser takes this name only from this very host over https, so that no other app of the same
/// domain can set it (ADR 0005, 3).
const PUBLIC_COOKIE: &str = "__Host-dbsc";
const LIFE_SECONDS: i64 = 14 * 24 * 3600;
/// Public mode: a sign-in ends this long after it was made, used or not, so that a taken cookie does not stay good. One
/// day is one sitting with a demo.
const PUBLIC_LIFE_SECONDS: i64 = 24 * 3600;

pub(crate) struct Cookies {
    sealer: SecretBox,
    /// Public mode (ADR 0005, 3).
    pub public: bool,
}

impl Cookies {
    pub fn name(&self) -> &'static str {
        if self.public { PUBLIC_COOKIE } else { COOKIE }
    }

    /// The `Set-Cookie` value with this value and, for the expired one, this date.
    fn header(&self, value: &str, expires: &str) -> String {
        let secure = if self.public { "; secure" } else { "" };
        format!("{}={value}; {expires}path=/; samesite=strict; httponly{secure}", self.name())
    }

    /// Signs the user in for 14 days from `now`: a `Set-Cookie` value, and the key that must come with that cookie.
    pub fn issue(&self, user: i64, email: &str, session: i64, now: i64) -> (String, String) {
        let key = URL_SAFE_NO_PAD.encode(random::<32>());
        let identity = Identity { user, email: email.into(), until: now + LIFE_SECONDS, session, since: now, key: key.clone() };
        (self.set_cookie(&identity), key)
    }

    fn set_cookie(&self, identity: &Identity) -> String {
        let sealed = self.sealer.seal(&serde_json::to_vec(identity).expect("plain values serialize"));
        self.header(&URL_SAFE_NO_PAD.encode(sealed), "")
    }

    pub fn expired(&self) -> String {
        self.header("", "expires=Thu, 01 Jan 1970 00:00:00 GMT; ")
    }

    pub fn read(&self, value: &str, now: i64) -> Option<Identity> {
        let plain = self.sealer.open(&URL_SAFE_NO_PAD.decode(value).ok()?)?;
        serde_json::from_slice(&plain)
            .ok()
            .filter(|identity: &Identity| identity.until > now && (!self.public || now - identity.since < PUBLIC_LIFE_SECONDS))
    }

    /// Sliding life: past the half, a new cookie with the same key goes out with the answer.
    pub fn renewal(&self, identity: &Identity, now: i64) -> Option<String> {
        (identity.until - now < LIFE_SECONDS / 2)
            .then(|| self.set_cookie(&Identity { until: now + LIFE_SECONDS, ..identity.clone() }))
    }
}

/// A password the app gives a person: 20 characters from the system's random source.
pub(crate) fn new_password() -> String {
    URL_SAFE_NO_PAD.encode(random::<15>())
}

// The reference's `PasswordHasher` (ASP.NET Identity v3), base64 of: 0x01, PRF, iterations, salt length (each four
// bytes, big endian), salt, subkey.
const ITERATIONS: u32 = 100_000;
const PRF_SHA512: u32 = 2;
const SALT_BYTES: usize = 16;
const KEY_BYTES: usize = 32;

pub(crate) fn hash_password(password: &str) -> String {
    let salt = random::<SALT_BYTES>();
    let mut key = [0; KEY_BYTES];
    let iterations = NonZeroU32::new(ITERATIONS).expect("not zero");
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA512, iterations, &salt, password.as_bytes(), &mut key);
    let header = [PRF_SHA512, ITERATIONS, SALT_BYTES as u32].map(u32::to_be_bytes).concat();
    STANDARD.encode([&[1][..], &header, &salt, &key].concat())
}

pub(crate) fn verify_password(hash: &str, password: &str) -> bool {
    fn check(hash: &str, password: &str) -> Option<()> {
        let bytes = STANDARD.decode(hash).ok()?;
        let (&[1], rest) = bytes.split_at_checked(1)? else { return None };
        let (header, rest) = rest.split_at_checked(12)?;
        let number = |at: usize| header[at..at + 4].try_into().ok().map(u32::from_be_bytes);
        let algorithm = match number(0)? {
            0 => pbkdf2::PBKDF2_HMAC_SHA1,
            1 => pbkdf2::PBKDF2_HMAC_SHA256,
            PRF_SHA512 => pbkdf2::PBKDF2_HMAC_SHA512,
            _ => return None,
        };
        let (salt, key) = rest.split_at_checked(number(8)? as usize)?;
        if salt.len() < SALT_BYTES || key.len() < 16 {
            return None;
        }
        pbkdf2::verify(algorithm, NonZeroU32::new(number(4)?)?, salt, password.as_bytes(), key).ok()
    }
    check(hash, password).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key() -> String {
        STANDARD.encode(random::<32>())
    }

    fn boxed(key: &str) -> SecretBox {
        keys(Some(key)).unwrap().0
    }

    #[test]
    fn round_trips_and_hides_the_value() {
        let secrets = boxed(&key());
        let sealed = secrets.seal(b"MARKER-pass-123");
        assert_eq!(sealed.len(), 12 + 15 + 16);
        assert!(!sealed.windows(6).any(|w| w == b"MARKER"));
        assert_eq!(secrets.open(&sealed).unwrap(), b"MARKER-pass-123");
    }

    #[test]
    fn uses_a_new_nonce_every_time() {
        let secrets = boxed(&key());
        assert_ne!(secrets.seal(b"x"), secrets.seal(b"x"));
    }

    #[test]
    fn wrong_key_or_changed_bytes_fail() {
        let secrets = boxed(&key());
        let mut mine = secrets.seal(b"x");
        assert!(boxed(&key()).open(&mine).is_none());
        *mine.last_mut().unwrap() ^= 1;
        assert!(secrets.open(&mine).is_none());
        assert!(secrets.open(b"short").is_none());
    }

    #[test]
    fn refuses_a_missing_or_short_key() {
        for bad in [None, Some(""), Some("c2hvcnQ="), Some("%%%")] {
            assert!(keys(bad).is_err(), "{bad:?}");
        }
    }

    /// Made with Python's `hashlib.pbkdf2_hmac`, in the layout the reference stored.
    #[test]
    fn a_password_hash_of_the_reference_form_is_verified() {
        let stored = "AQAAAAIAAYagAAAAEAABAgMEBQYHCAkKCwwNDg/NCCybWuuOoLMNqpz7WkLsMQHvF1zdLPUFsHuCiXLLdA==";
        assert!(verify_password(stored, "correct-horse-battery"));
        assert!(!verify_password(stored, "correct-horse-batterx"));
        for damaged in ["", "AQ==", "AAAAAAAA", "not base64"] {
            assert!(!verify_password(damaged, "correct-horse-battery"), "{damaged}");
        }
        let new = hash_password("a password");
        assert!(new.starts_with("AQAAAAIAAYagAAAAE"), "PBKDF2-HMAC-SHA512, 100000 rounds, 16 bytes of salt");
        assert!(verify_password(&new, "a password"));
        assert_ne!(new, hash_password("a password"));
    }

    #[test]
    fn a_cookie_lives_14_days_and_is_renewed_after_half() {
        let cookies = keys(Some(&key())).unwrap().1;
        let (header, key) = cookies.issue(7, "a@example.com", 3, 1000);
        let value = header.strip_prefix("dbsc=").unwrap().split(';').next().unwrap();
        let day = 24 * 3600;
        let identity = cookies.read(value, 1000 + 14 * day - 1).unwrap();
        assert_eq!((identity.user, identity.email.as_str(), identity.session), (7, "a@example.com", 3));
        assert!(identity.has_key(key.as_bytes()) && !identity.has_key(b""));
        assert!(cookies.read(value, 1000 + 14 * day).is_none());
        assert!(cookies.renewal(&identity, 1000 + 7 * day).is_none());
        assert!(cookies.renewal(&identity, 1000 + 7 * day + 1).is_some());
    }

    #[test]
    fn in_public_mode_a_sign_in_ends_after_24_hours_however_much_it_is_used() {
        let mut cookies = keys(Some(&key())).unwrap().1;
        let day = 24 * 3600;
        for public in [false, true] {
            cookies.public = public;
            let (header, _) = cookies.issue(7, "a@example.com", 0, 1000);
            let value = header.split_once('=').unwrap().1.split(';').next().unwrap();
            let identity = cookies.read(value, 1000 + day - 1).unwrap();
            assert_eq!(cookies.read(value, 1000 + day).is_some(), !public, "public {public}");
            // A renewed cookie keeps the time of the sign-in.
            let renewed = cookies.renewal(&identity, 1000 + 8 * day).unwrap();
            let value = renewed.split_once('=').unwrap().1.split(';').next().unwrap();
            assert_eq!(cookies.read(value, 1000 + 8 * day).is_some(), !public, "public {public}");
        }
    }

    #[test]
    fn a_renewed_cookie_of_public_mode_is_still_a_secure_host_cookie() {
        let mut cookies = keys(Some(&key())).unwrap().1;
        cookies.public = true;
        let (header, _) = cookies.issue(7, "a@example.com", 0, 1000);
        let value = header.strip_prefix("__Host-dbsc=").unwrap().split(';').next().unwrap();
        let identity = cookies.read(value, 1000).unwrap();
        let renewed = cookies.renewal(&identity, 1000 + 8 * 24 * 3600).unwrap();
        assert!(renewed.starts_with("__Host-dbsc=") && renewed.ends_with("; path=/; samesite=strict; httponly; secure"));
    }
}
