//! Offline Ed25519 `TMB1.` licence verification, free-tier gating, and key persistence for Tambour.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tambour_model::*;

/// Built-in Ed25519 verifying key (base64url raw 32 bytes) matching the ALGD signing key.
pub const BUILTIN_PUBLIC_KEY: &str = "PHfWP4jj7Uee0Uz5v5kb2uYT7FXhp3wmBbTFUFQ8xL0";

/// Key format prefix (`TMB1.<payload>.<signature>`).
pub const KEY_PREFIX: &str = "TMB1";

/// Strip whitespace and accidental wrapper characters added by email clients or terminals.
pub fn clean_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '<' | '>'))
        .collect()
}

/// Convert Unix epoch seconds (UTC) into an ISO `YYYY-MM-DD` date string without extra crates.
///
/// Uses Howard Hinnant's civil-from-days algorithm, exact across all proleptic Gregorian dates.
pub fn format_issued_date(unix_secs: u64) -> String {
    let z = (unix_secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = doy - (153 * mp + 2) / 5 + 1; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 }; // [1, 12]
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}")
}

/// Verify a `TMB1.` key against Tambour's built-in Ed25519 public key.
pub fn verify_builtin(key: &str, revoked_ids: &[String]) -> LicenceStatus {
    verify_licence(key, BUILTIN_PUBLIC_KEY, revoked_ids)
}

/// Verify a `TMB1.` key against a caller-supplied base64url Ed25519 public key.
pub fn verify_licence(key: &str, public_key_b64url: &str, revoked_ids: &[String]) -> LicenceStatus {
    let cleaned = clean_key(key);
    let parts: Vec<&str> = cleaned.split('.').collect();
    if parts.len() != 3 || parts[0] != KEY_PREFIX {
        return LicenceStatus {
            reason: "That is not a Tambour licence key. It starts with TMB1.".into(),
            ..LicenceStatus::default()
        };
    }
    let Ok(payload_bytes) = URL_SAFE_NO_PAD.decode(parts[1]) else {
        return LicenceStatus {
            reason: "The key is damaged. Copy it again in full.".into(),
            ..LicenceStatus::default()
        };
    };
    let Ok(payload) = serde_json::from_slice::<LicencePayload>(&payload_bytes) else {
        return LicenceStatus {
            reason: "The key is damaged. Copy it again in full.".into(),
            ..LicenceStatus::default()
        };
    };
    let Ok(sig_bytes) = URL_SAFE_NO_PAD.decode(parts[2]) else {
        return LicenceStatus {
            reason: "The key is damaged. Copy it again in full.".into(),
            ..LicenceStatus::default()
        };
    };
    let Ok(sig_arr): Result<[u8; 64], _> = sig_bytes.try_into() else {
        return LicenceStatus {
            reason: "The key is damaged. Copy it again in full.".into(),
            ..LicenceStatus::default()
        };
    };
    let Ok(pub_bytes) = URL_SAFE_NO_PAD.decode(public_key_b64url) else {
        return LicenceStatus {
            reason: "Licence verification key is misconfigured.".into(),
            ..LicenceStatus::default()
        };
    };
    let Ok(pub_arr): Result<[u8; 32], _> = pub_bytes.try_into() else {
        return LicenceStatus {
            reason: "Licence verification key is misconfigured.".into(),
            ..LicenceStatus::default()
        };
    };
    let Ok(vk) = VerifyingKey::from_bytes(&pub_arr) else {
        return LicenceStatus {
            reason: "Licence verification key is invalid.".into(),
            ..LicenceStatus::default()
        };
    };
    let sig = Signature::from_bytes(&sig_arr);
    let signed_msg = format!("{}.{}", parts[0], parts[1]);
    if vk.verify(signed_msg.as_bytes(), &sig).is_err() {
        return LicenceStatus {
            reason: "That key does not check out. Copy it again in full.".into(),
            ..LicenceStatus::default()
        };
    }
    if payload.v != 1 || payload.p != "tambour" {
        return LicenceStatus {
            reason: "That key is for a different product.".into(),
            ..LicenceStatus::default()
        };
    }
    let (tier, default_seats) = match payload.k.as_str() {
        "studio" => (LicenceTier::Studio, 1),
        "shop" => (LicenceTier::Shop, 5),
        _ => {
            return LicenceStatus {
                reason: "That key has an unrecognized licence tier.".into(),
                ..LicenceStatus::default()
            };
        }
    };
    if revoked_ids.iter().any(|r| r == &payload.id) {
        return LicenceStatus {
            reason: "That key was refunded and no longer works.".into(),
            ..LicenceStatus::default()
        };
    }
    LicenceStatus {
        licensed: true,
        tier,
        seats: if payload.seats > 0 {
            payload.seats
        } else {
            default_seats
        },
        id: payload.id,
        licensed_to: payload.e,
        issued: format_issued_date(payload.iat),
        reason: String::new(),
    }
}

/// Enforce Tambour's free-tier limits and Studio/Shop licence gates.
pub fn check_gate(action: GatedAction, status: &LicenceStatus) -> TambourResult<()> {
    if status.licensed {
        return Ok(());
    }
    match action {
        GatedAction::MachineExport {
            stitch_count,
            width_mm,
            height_mm,
        } => {
            if stitch_count <= FREE_TIER_MAX_STITCHES
                && f64::from(width_mm) <= FREE_TIER_MAX_HOOP_MM
                && f64::from(height_mm) <= FREE_TIER_MAX_HOOP_MM
            {
                Ok(())
            } else {
                Err(TambourError::LicenceRequired(format!(
                    "This design has {stitch_count} stitches ({width_mm}x{height_mm} mm). Free export covers up to {FREE_TIER_MAX_STITCHES} stitches inside a 100x100 mm hoop. Activate a key or buy Tambour Studio (£149 once) at https://tambourstitch.com/buy/studio."
                )))
            }
        }
        GatedAction::AutoDigitizeExport => Err(TambourError::LicenceRequired(
            "Exporting auto-digitized artwork requires Tambour Studio (£149) or Shop (£399): https://tambourstitch.com/buy/studio".into(),
        )),
        GatedAction::MultiHoopSplit => Err(TambourError::LicenceRequired(
            "Multi-hoop split export requires Tambour Studio (£149) or Shop (£399): https://tambourstitch.com/buy/studio".into(),
        )),
        GatedAction::PdfRunSheet => Err(TambourError::LicenceRequired(
            "Printable PDF operator run sheets require Tambour Studio (£149) or Shop (£399): https://tambourstitch.com/buy/studio".into(),
        )),
        GatedAction::BatchCli => Err(TambourError::LicenceRequired(
            "Batch CLI conversion requires Tambour Studio (£149) or Shop (£399): https://tambourstitch.com/buy/studio".into(),
        )),
    }
}

fn tambour_config_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .or_else(|| std::env::var_os("APPDATA").map(PathBuf::from))
        .map(|d| d.join("tambour"))
}

/// Default config path where the CLI and desktop app persist the installed licence key.
pub fn default_licence_path() -> Option<PathBuf> {
    tambour_config_dir().map(|d| d.join("licence.key"))
}

/// Default config path where cached revoked licence IDs are stored for offline checks.
pub fn revoked_cache_path() -> Option<PathBuf> {
    tambour_config_dir().map(|d| d.join("revoked.json"))
}

/// Load revoked licence IDs from a specific JSON file (accepts `["id"]` or `{"revoked":["id"]}`).
pub fn load_cached_revoked_from(path: &Path) -> Vec<String> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return Vec::new();
    };
    let arr = val
        .as_array()
        .or_else(|| val.get("revoked").and_then(serde_json::Value::as_array));
    let Some(items) = arr else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|v| v.as_str().map(str::trim).filter(|s| !s.is_empty()))
        .map(ToOwned::to_owned)
        .collect()
}

/// Load cached revoked licence IDs from `revoked_cache_path()`.
pub fn load_cached_revoked() -> Vec<String> {
    revoked_cache_path()
        .as_deref()
        .map(load_cached_revoked_from)
        .unwrap_or_default()
}

/// Save deduplicated, sorted revoked licence IDs to a specific JSON file.
pub fn save_cached_revoked_to(path: &Path, ids: &[String]) -> TambourResult<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    let unique: Vec<String> = ids
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let body = serde_json::json!({ "revoked": unique });
    std::fs::write(path, format!("{}\n", serde_json::to_string_pretty(&body)?))?;
    Ok(())
}

/// Save revoked licence IDs to `revoked_cache_path()`.
pub fn save_cached_revoked(ids: &[String]) -> TambourResult<()> {
    let Some(path) = revoked_cache_path() else {
        return Err(TambourError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "Could not determine Tambour config directory",
        )));
    };
    save_cached_revoked_to(&path, ids)
}

/// Load and verify the installed licence (`TAMBOUR_LICENCE_KEY` env var takes precedence over disk).
pub fn load_installed_licence(revoked_ids: &[String]) -> LicenceStatus {
    if let Ok(env_key) = std::env::var("TAMBOUR_LICENCE_KEY")
        && !env_key.trim().is_empty()
    {
        return verify_builtin(&env_key, revoked_ids);
    }
    let Some(path) = default_licence_path() else {
        return LicenceStatus::default();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return LicenceStatus::default();
    };
    verify_builtin(&raw, revoked_ids)
}

/// Verify and persist a licence key to a specific path against a caller-supplied public key.
pub fn install_licence_at(
    path: &Path,
    key: &str,
    public_key_b64url: &str,
    revoked_ids: &[String],
) -> TambourResult<LicenceStatus> {
    let status = verify_licence(key, public_key_b64url, revoked_ids);
    if !status.licensed {
        return Err(TambourError::LicenceRequired(status.reason));
    }
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, format!("{}\n", clean_key(key)))?;
    Ok(status)
}

/// Verify a licence key against the built-in public key and persist it to `default_licence_path()`.
pub fn install_licence(key: &str) -> TambourResult<LicenceStatus> {
    let revoked = load_cached_revoked();
    let status = verify_builtin(key, &revoked);
    if !status.licensed {
        return Err(TambourError::LicenceRequired(status.reason));
    }
    if let Some(path) = default_licence_path() {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, format!("{}\n", clean_key(key)))?;
    }
    Ok(status)
}

/// Remove the persisted licence file at `default_licence_path()`, if present.
pub fn remove_licence() -> TambourResult<()> {
    if let Some(path) = default_licence_path()
        && path.exists()
    {
        std::fs::remove_file(path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn test_keypair(seed_byte: u8) -> (SigningKey, String) {
        let sk = SigningKey::from_bytes(&[seed_byte; 32]);
        let pub_b64 = URL_SAFE_NO_PAD.encode(sk.verifying_key().to_bytes());
        (sk, pub_b64)
    }

    fn sign_test_key(sk: &SigningKey, payload: &LicencePayload) -> String {
        let json = serde_json::to_vec(payload).expect("serialize payload");
        let body = format!("{KEY_PREFIX}.{}", URL_SAFE_NO_PAD.encode(json));
        let sig = sk.sign(body.as_bytes());
        format!("{body}.{}", URL_SAFE_NO_PAD.encode(sig.to_bytes()))
    }

    fn sample_payload(kind: &str, seats: u32) -> LicencePayload {
        LicencePayload {
            v: 1,
            p: "tambour".into(),
            k: kind.into(),
            seats,
            id: "lic_test_0123456".into(),
            e: "a***@e***.com".into(),
            h: "hash_value_22_chars_00".into(),
            iat: 1_798_070_400, // 2026-12-24 UTC
        }
    }

    #[test]
    fn builtin_public_key_is_valid_ed25519_key() {
        let bytes = URL_SAFE_NO_PAD
            .decode(BUILTIN_PUBLIC_KEY)
            .expect("valid base64url");
        let arr: [u8; 32] = bytes.try_into().expect("32 bytes");
        VerifyingKey::from_bytes(&arr).expect("valid Ed25519 verifying key");
    }

    #[test]
    fn valid_studio_and_shop_keys_verify() {
        let (sk, pub_key) = test_keypair(0x11);

        let studio_key = sign_test_key(&sk, &sample_payload("studio", 1));
        let studio = verify_licence(&studio_key, &pub_key, &[]);
        assert!(studio.licensed);
        assert_eq!(studio.tier, LicenceTier::Studio);
        assert_eq!(studio.seats, 1);
        assert_eq!(studio.id, "lic_test_0123456");
        assert_eq!(studio.licensed_to, "a***@e***.com");
        assert_eq!(studio.issued, "2026-12-24");
        assert!(studio.reason.is_empty());

        let shop_key = sign_test_key(&sk, &sample_payload("shop", 5));
        let shop = verify_licence(&shop_key, &pub_key, &[]);
        assert!(shop.licensed);
        assert_eq!(shop.tier, LicenceTier::Shop);
        assert_eq!(shop.seats, 5);
        assert_eq!(shop.issued, "2026-12-24");
    }

    #[test]
    fn whitespace_and_quote_wrappers_are_cleaned() {
        let (sk, pub_key) = test_keypair(0x22);
        let key = sign_test_key(&sk, &sample_payload("studio", 1));
        let split_at = key.len() / 2;
        let messy = format!("  \"<{}\n  \t{}>'  ", &key[..split_at], &key[split_at..]);
        assert_eq!(clean_key(&messy), key);
        let status = verify_licence(&messy, &pub_key, &[]);
        assert!(status.licensed);
        assert_eq!(status.tier, LicenceTier::Studio);
    }

    #[test]
    fn tampered_payload_is_rejected() {
        let (sk, pub_key) = test_keypair(0x33);
        let key = sign_test_key(&sk, &sample_payload("studio", 1));
        let parts: Vec<&str> = key.split('.').collect();
        let mut tampered = sample_payload("shop", 50);
        tampered.id = "lic_forged_99999".into();
        let forged_body = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&tampered).unwrap());
        let forged = format!("{}.{}.{}", parts[0], forged_body, parts[2]);
        let status = verify_licence(&forged, &pub_key, &[]);
        assert!(!status.licensed);
        assert!(status.reason.contains("does not check out"));
    }

    #[test]
    fn wrong_key_wrong_product_and_revoked_id_are_rejected() {
        let (sk_a, pub_a) = test_keypair(0x44);
        let (sk_b, _pub_b) = test_keypair(0x55);

        // Signed by B, verified against A
        let key_b = sign_test_key(&sk_b, &sample_payload("studio", 1));
        let wrong_sig = verify_licence(&key_b, &pub_a, &[]);
        assert!(!wrong_sig.licensed);
        assert!(wrong_sig.reason.contains("does not check out"));

        // Wrong product
        let mut other_prod = sample_payload("studio", 1);
        other_prod.p = "unpane".into();
        let wrong_prod_key = sign_test_key(&sk_a, &other_prod);
        let wrong_prod = verify_licence(&wrong_prod_key, &pub_a, &[]);
        assert!(!wrong_prod.licensed);
        assert!(wrong_prod.reason.contains("different product"));

        // Unknown tier
        let bad_tier_key = sign_test_key(&sk_a, &sample_payload("enterprise", 99));
        let bad_tier = verify_licence(&bad_tier_key, &pub_a, &[]);
        assert!(!bad_tier.licensed);
        assert!(bad_tier.reason.contains("tier"));

        // Revoked ID
        let valid_key = sign_test_key(&sk_a, &sample_payload("studio", 1));
        let revoked = verify_licence(&valid_key, &pub_a, &["lic_test_0123456".into()]);
        assert!(!revoked.licensed);
        assert!(revoked.reason.contains("refunded"));

        // Malformed prefix / junk
        assert!(!verify_licence("UNP1.abc.def", &pub_a, &[]).licensed);
        assert!(!verify_licence("not-a-key", &pub_a, &[]).licensed);
    }

    #[test]
    fn check_gate_enforces_free_tier_boundaries_and_licensed_bypass() {
        let free = LicenceStatus::default();
        assert!(
            check_gate(
                GatedAction::MachineExport {
                    stitch_count: 4_999,
                    width_mm: 100,
                    height_mm: 100,
                },
                &free
            )
            .is_ok()
        );
        assert!(
            check_gate(
                GatedAction::MachineExport {
                    stitch_count: 5_000,
                    width_mm: 100,
                    height_mm: 100,
                },
                &free
            )
            .is_ok()
        );
        assert!(
            check_gate(
                GatedAction::MachineExport {
                    stitch_count: 5_001,
                    width_mm: 100,
                    height_mm: 100,
                },
                &free
            )
            .is_err()
        );
        assert!(
            check_gate(
                GatedAction::MachineExport {
                    stitch_count: 2_000,
                    width_mm: 105,
                    height_mm: 80,
                },
                &free
            )
            .is_err()
        );
        assert!(
            check_gate(
                GatedAction::MachineExport {
                    stitch_count: 2_000,
                    width_mm: 80,
                    height_mm: 105,
                },
                &free
            )
            .is_err()
        );
        assert!(check_gate(GatedAction::AutoDigitizeExport, &free).is_err());
        assert!(check_gate(GatedAction::MultiHoopSplit, &free).is_err());
        assert!(check_gate(GatedAction::PdfRunSheet, &free).is_err());
        assert!(check_gate(GatedAction::BatchCli, &free).is_err());

        let licensed = LicenceStatus {
            licensed: true,
            tier: LicenceTier::Studio,
            seats: 1,
            id: "lic_1".into(),
            licensed_to: "a***@b***.com".into(),
            issued: "2026-12-24".into(),
            reason: String::new(),
        };
        assert!(
            check_gate(
                GatedAction::MachineExport {
                    stitch_count: 150_000,
                    width_mm: 360,
                    height_mm: 260,
                },
                &licensed
            )
            .is_ok()
        );
        assert!(check_gate(GatedAction::AutoDigitizeExport, &licensed).is_ok());
        assert!(check_gate(GatedAction::MultiHoopSplit, &licensed).is_ok());
        assert!(check_gate(GatedAction::PdfRunSheet, &licensed).is_ok());
        assert!(check_gate(GatedAction::BatchCli, &licensed).is_ok());
    }

    #[test]
    fn format_issued_date_handles_epoch_leap_years_and_current_dates() {
        assert_eq!(format_issued_date(0), "1970-01-01");
        assert_eq!(format_issued_date(1_709_164_800), "2024-02-29");
        assert_eq!(format_issued_date(1_709_251_200), "2024-03-01");
        assert_eq!(format_issued_date(1_790_553_600), "2026-09-28");
        assert_eq!(format_issued_date(1_798_070_400), "2026-12-24");
    }

    #[test]
    fn revoked_cache_and_licence_file_round_trip() {
        let dir = std::env::temp_dir().join(format!("tambour-licence-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let revoked_file = dir.join("revoked.json");

        save_cached_revoked_to(
            &revoked_file,
            &["rev_b".into(), "rev_a".into(), "rev_b".into(), "".into()],
        )
        .expect("save revoked");
        assert_eq!(
            load_cached_revoked_from(&revoked_file),
            vec!["rev_a".to_string(), "rev_b".to_string()]
        );

        // Bare JSON array format is also accepted
        std::fs::write(&revoked_file, r#"["rev_c","rev_d"]"#).expect("write bare array");
        assert_eq!(
            load_cached_revoked_from(&revoked_file),
            vec!["rev_c".to_string(), "rev_d".to_string()]
        );

        let (sk, pub_key) = test_keypair(0x66);
        let key = sign_test_key(&sk, &sample_payload("shop", 5));
        let key_file = dir.join("licence.key");
        let installed =
            install_licence_at(&key_file, &key, &pub_key, &[]).expect("install valid key");
        assert!(installed.licensed);
        assert_eq!(installed.tier, LicenceTier::Shop);
        assert_eq!(
            std::fs::read_to_string(&key_file).expect("read key").trim(),
            key
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verifies_webcrypto_worker_signed_shop_key_cross_language() {
        // Test vector generated by `site/src/licence.js` using Ed25519 seed `[0x42; 32]`.
        let (_sk, pub_key) = test_keypair(0x42);
        let worker_key = "TMB1.eyJ2IjoxLCJwIjoidGFtYm91ciIsImsiOiJzaG9wIiwic2VhdHMiOjUsImlkIjoiSDhBQ0p3aEV1S0xlOWRLNSIsImUiOiJtKioqQGEqKioub3JnIiwiaCI6IlpQYnNDWUFoOU1zMktPNWhRYTBzVk0iLCJpYXQiOjE3OTgwNzA0MDB9.hiKyLucfm_XFTd3Gr199WMxjzvJJNSwmLg0wz1PfABE1AjMJfBGSxdod9KK4SlKvOtzNcQIqsgU_wy6BlQJzBw";
        let status = verify_licence(worker_key, &pub_key, &[]);
        assert!(status.licensed, "reason: {}", status.reason);
        assert_eq!(status.tier, LicenceTier::Shop);
        assert_eq!(status.seats, 5);
        assert_eq!(status.id, "H8ACJwhEuKLe9dK5");
        assert_eq!(status.licensed_to, "m***@a***.org");
        assert_eq!(status.issued, "2026-12-24");
    }
}
