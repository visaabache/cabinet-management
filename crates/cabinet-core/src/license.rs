//! Offline licence (ADR-0007).
//!
//! A licence is `MIZAN-1.<payload>.<signature>`, both base64url: the payload is JSON
//! describing the licence, the signature is Ed25519 over the payload bytes. The app
//! holds only the vendor's public key; licences are issued with `tools/mizan-license`.
//!
//! Status rules:
//! - 30-day trial from setup, full use;
//! - valid licence: full use until its expiry, then a 14-day grace period with warnings;
//! - otherwise read-only: everything stays readable and exportable, nothing can change;
//! - a clock set more than two days behind the latest time this database has seen
//!   counts as tampering and also means read-only.

use data_encoding::BASE64URL_NOPAD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

pub const TRIAL_DAYS: i64 = 30;
pub const GRACE_DAYS: i64 = 14;
const DAY_MS: i64 = 86_400_000;
const CLOCK_TOLERANCE_MS: i64 = 2 * DAY_MS;
const PREFIX: &str = "MIZAN-1.";

/// The vendor's public key (32 bytes, hex). Set before the first sale from
/// `mizan-license keygen`; while it is `None` no licence can be activated and every
/// installation runs on the trial.
pub const VENDOR_PUBLIC_KEY: Option<&str> = Some("53366da312a92e3d6ef6adbd0039d82830d32e707d3b888d23269d2335b5b320");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct License {
    pub id: String,
    pub licensee: String,
    pub seats: u32,
    /// "solo" or "firm".
    pub edition: String,
    /// YYYY-MM-DD.
    pub issued: String,
    /// YYYY-MM-DD, last day of validity.
    pub expires: String,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Status {
    Trial { days_left: i64 },
    Active { license: License, days_left: i64 },
    /// Expired, inside the grace period.
    Grace { license: License, days_left: i64 },
    /// Read-only: trial over or licence expired beyond grace.
    Expired { license: Option<License> },
    /// Read-only: the computer's clock is far behind times already recorded.
    ClockProblem,
}

impl Status {
    pub fn writable(&self) -> bool {
        matches!(self, Status::Trial { .. } | Status::Active { .. } | Status::Grace { .. })
    }
}

/// Parses and checks a licence against a public key (hex).
pub fn verify(text: &str, public_key_hex: &str) -> Result<License> {
    let bad = |code: &'static str| Error::Validation { field: "license".into(), code };
    let body = text.trim().strip_prefix(PREFIX).ok_or(bad("invalid_license"))?;
    let (payload_b64, sig_b64) = body.split_once('.').ok_or(bad("invalid_license"))?;
    let payload = BASE64URL_NOPAD.decode(payload_b64.as_bytes()).map_err(|_| bad("invalid_license"))?;
    let sig_bytes: [u8; 64] = BASE64URL_NOPAD.decode(sig_b64.as_bytes()).ok()
        .and_then(|b| b.try_into().ok()).ok_or(bad("invalid_license"))?;
    let key_bytes: [u8; 32] = hex::decode(public_key_hex).ok().and_then(|b| b.try_into().ok())
        .ok_or(bad("no_vendor_key"))?;
    let key = VerifyingKey::from_bytes(&key_bytes).map_err(|_| bad("no_vendor_key"))?;
    key.verify(&payload, &Signature::from_bytes(&sig_bytes)).map_err(|_| bad("license_signature"))?;
    let license: License = serde_json::from_slice(&payload).map_err(|_| bad("invalid_license"))?;
    if day_number(&license.expires).is_none() || day_number(&license.issued).is_none() || license.seats == 0 {
        return Err(bad("invalid_license"));
    }
    Ok(license)
}

/// Builds the licence text (used by the vendor tool and tests).
pub fn sign(license: &License, key: &ed25519_dalek::SigningKey) -> String {
    use ed25519_dalek::Signer;
    let payload = serde_json::to_vec(license).expect("licence serialises");
    let sig = key.sign(&payload);
    format!("{PREFIX}{}.{}", BASE64URL_NOPAD.encode(&payload), BASE64URL_NOPAD.encode(&sig.to_bytes()))
}

/// Days since 1970-01-01 for a YYYY-MM-DD date (proleptic Gregorian).
pub fn day_number(date: &str) -> Option<i64> {
    let (y, rest) = date.split_once('-')?;
    let (m, d) = rest.split_once('-')?;
    let (y, m, d): (i64, i64, i64) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    // Howard Hinnant's days_from_civil.
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// Works out the status. `installed_ms` is the setup time; `latest_seen_ms` the latest
/// time recorded in this database (clock rollback detection).
pub fn status(license: Option<License>, installed_ms: i64, now_ms: i64, latest_seen_ms: i64) -> Status {
    if now_ms + CLOCK_TOLERANCE_MS < latest_seen_ms {
        return Status::ClockProblem;
    }
    let today = now_ms.div_euclid(DAY_MS);
    if let Some(l) = license {
        let expires = day_number(&l.expires).unwrap_or(i64::MIN);
        if today <= expires {
            return Status::Active { days_left: expires - today, license: l };
        }
        if today <= expires + GRACE_DAYS {
            return Status::Grace { days_left: expires + GRACE_DAYS - today, license: l };
        }
        return Status::Expired { license: Some(l) };
    }
    let trial_end = installed_ms.div_euclid(DAY_MS) + TRIAL_DAYS;
    if today < trial_end {
        Status::Trial { days_left: trial_end - today }
    } else {
        Status::Expired { license: None }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn day_numbers() {
        assert_eq!(day_number("1970-01-01"), Some(0));
        assert_eq!(day_number("2026-11-29"), Some(20_786));
        assert_eq!(day_number("2028-03-01").unwrap() - day_number("2028-02-28").unwrap(), 2); // leap year
        assert_eq!(day_number("2026-13-01"), None);
        assert_eq!(day_number("soon"), None);
    }

    #[test]
    fn the_vendor_key_is_a_valid_ed25519_key() {
        let hex_key = VENDOR_PUBLIC_KEY.expect("set before the first sale");
        let bytes: [u8; 32] = hex::decode(hex_key).unwrap().try_into().unwrap();
        assert!(VerifyingKey::from_bytes(&bytes).is_ok());
        // A licence signed by any other key is refused with it.
        let other = ed25519_dalek::SigningKey::from_bytes(&[7u8; 32]);
        let lic = License { id: "x".into(), licensee: "y".into(), seats: 1, edition: "solo".into(), issued: "2026-01-01".into(), expires: "2099-01-01".into() };
        assert!(matches!(verify(&sign(&lic, &other), hex_key), Err(Error::Validation { code: "license_signature", .. })));
    }
}
