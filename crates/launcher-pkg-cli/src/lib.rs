use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use launcher_domain::LauncherError;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Detached Ed25519 signature metadata for `.ltheme` and `.lpkg` community bundles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleSignature {
    pub format: String,
    pub payload_sha256: String,
    pub public_key_hex: String,
    pub signature_hex: String,
}

fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn from_hex(hex: &str) -> Result<Vec<u8>, LauncherError> {
    let s = hex.trim();
    if s.len() % 2 != 0 {
        return Err(LauncherError::Validation("odd-length hex string".into()));
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    for i in (0..s.len()).step_by(2) {
        let byte = u8::from_str_radix(&s[i..i + 2], 16)
            .map_err(|e| LauncherError::Validation(format!("invalid hex: {e}")))?;
        out.push(byte);
    }
    Ok(out)
}

/// Signs arbitrary `.ltheme` or `.lpkg` bytes using a 32-byte Ed25519 secret key seed.
pub fn sign_bundle_bytes(
    format: &str,
    payload: &[u8],
    secret_seed: &[u8; 32],
) -> BundleSignature {
    let signing_key = SigningKey::from_bytes(secret_seed);
    let verifying_key = signing_key.verifying_key();
    let digest = Sha256::digest(payload);
    let sig: Signature = signing_key.sign(payload);

    BundleSignature {
        format: format.to_string(),
        payload_sha256: to_hex(&digest),
        public_key_hex: to_hex(verifying_key.as_bytes()),
        signature_hex: to_hex(&sig.to_bytes()),
    }
}

/// Verifies both the SHA-256 digest and Ed25519 cryptographic signature of a bundle.
pub fn verify_bundle_bytes(payload: &[u8], meta: &BundleSignature) -> Result<(), LauncherError> {
    let actual_sha = to_hex(&Sha256::digest(payload));
    if !actual_sha.eq_ignore_ascii_case(&meta.payload_sha256) {
        return Err(LauncherError::Validation(
            "bundle SHA-256 digest mismatch".into(),
        ));
    }

    let pk_vec = from_hex(&meta.public_key_hex)?;
    let pk_arr: [u8; 32] = pk_vec
        .try_into()
        .map_err(|_| LauncherError::Validation("public key must be 32 bytes".into()))?;
    let verifying_key = VerifyingKey::from_bytes(&pk_arr)
        .map_err(|e| LauncherError::Validation(format!("invalid Ed25519 public key: {e}")))?;

    let sig_vec = from_hex(&meta.signature_hex)?;
    let sig_arr: [u8; 64] = sig_vec
        .try_into()
        .map_err(|_| LauncherError::Validation("signature must be 64 bytes".into()))?;
    let signature = Signature::from_bytes(&sig_arr);

    verifying_key
        .verify(payload, &signature)
        .map_err(|_| LauncherError::Validation("Ed25519 signature verification failed".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use launcher_domain::ThemeManifest;

    #[test]
    fn signs_and_verifies_ltheme_and_rejects_tampering() {
        let manifest = ThemeManifest {
            id: "glass-dusk-signed".into(),
            name: "Glass Dusk Signed".into(),
            version: "1.0.0".into(),
            author: "Atlas".into(),
            description: "Signed test theme".into(),
            built_in: false,
            is_default: false,
        };
        let mut bytes = launcher_themes::pack_ltheme_bytes(
            &manifest,
            r#"[data-slot="game-hero"] { border-radius: 18px; }"#,
        )
        .expect("pack");

        let seed = [7u8; 32];
        let sig = sign_bundle_bytes("ltheme", &bytes, &seed);
        assert!(verify_bundle_bytes(&bytes, &sig).is_ok());

        // Flip 1 byte in bundle payload — verification MUST fail.
        bytes[0] ^= 0xff;
        assert!(verify_bundle_bytes(&bytes, &sig).is_err());
    }
}
