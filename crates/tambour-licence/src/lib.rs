//! Offline Ed25519 `TMB1.` licence verification (deepened by Stream E).

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use std::path::PathBuf;
use tambour_model::*;

pub const BUILTIN_PUBLIC_KEY: &str = "PHfWP4jj7Uee0Uz5v5kb2uYT7FXhp3wmBbTFUFQ8xL0";
pub const KEY_PREFIX: &str = "TMB1";

pub fn clean_key(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '<' | '>'))
        .collect()
}

pub fn verify_builtin(key: &str, revoked_ids: &[String]) -> LicenceStatus {
    verify_licence(key, BUILTIN_PUBLIC_KEY, revoked_ids)
}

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
    if revoked_ids.iter().any(|r| r == &payload.id) {
        return LicenceStatus {
            reason: "That key was refunded and no longer works.".into(),
            ..LicenceStatus::default()
        };
    }
    let tier = match payload.k.as_str() {
        "shop" => LicenceTier::Shop,
        _ => LicenceTier::Studio,
    };
    LicenceStatus {
        licensed: true,
        tier,
        seats: payload.seats.max(1),
        id: payload.id,
        licensed_to: payload.e,
        issued: format!("{}", payload.iat),
        reason: String::new(),
    }
}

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
                    "This design has {stitch_count} stitches ({width_mm}x{height_mm} mm). Free export covers up to {FREE_TIER_MAX_STITCHES} stitches inside a 100x100 mm hoop. Enter a Tambour Studio key or buy a £149 perpetual licence."
                )))
            }
        }
        GatedAction::AutoDigitizeExport => Err(TambourError::LicenceRequired(
            "Exporting auto-digitized artwork requires a Tambour Studio (£149) or Shop (£399) licence.".into(),
        )),
        GatedAction::MultiHoopSplit => Err(TambourError::LicenceRequired(
            "Multi-hoop split export requires a Tambour Studio (£149) or Shop (£399) licence.".into(),
        )),
        GatedAction::PdfRunSheet => Err(TambourError::LicenceRequired(
            "Printable PDF operator run sheets require a Tambour Studio (£149) or Shop (£399) licence.".into(),
        )),
        GatedAction::BatchCli => Err(TambourError::LicenceRequired(
            "Batch CLI conversion requires a Tambour Studio (£149) or Shop (£399) licence.".into(),
        )),
    }
}

pub fn default_licence_path() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|d| d.join("tambour").join("licence.key"))
}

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

pub fn install_licence(key: &str) -> TambourResult<LicenceStatus> {
    let status = verify_builtin(key, &[]);
    if !status.licensed {
        return Err(TambourError::LicenceRequired(status.reason));
    }
    if let Some(path) = default_licence_path() {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&path, format!("{}\n", clean_key(key)))?;
    }
    Ok(status)
}

pub fn remove_licence() -> TambourResult<()> {
    if let Some(path) = default_licence_path()
        && path.exists()
    {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
