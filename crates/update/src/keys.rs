// SPDX-License-Identifier: Apache-2.0
//! Whose lists count.

use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{ED25519, UnparsedPublicKey};

/// The public halves of our keys (ed25519, base64). The second one is a reserve: its secret half
/// is on no server, and it is used when the first one is lost or stolen.
pub const KEYS: &[&str] = &["RPojcjTyvrdYC93SskfOeXUJVj0YnrFs+pICVU1DTu0=", "9Lg18k5yn7lBLbq9PA8XJV+7O4CJvfOKFtFF4am9v2A="];

/// Builds for tests know another key and nothing else.
pub fn known() -> Vec<&'static str> {
    option_env!("FAIRWHIRL_TEST_KEY").map_or(KEYS.to_vec(), |k| vec![k])
}

/// Whether one of the keys signed this text.
pub fn signed(keys: &[&str], text: &[u8], signature: &str) -> bool {
    let Ok(s) = STANDARD.decode(signature.trim_end()) else { return false };
    keys.iter().filter_map(|k| STANDARD.decode(k).ok()).any(|k| UnparsedPublicKey::new(&ED25519, k).verify(text, &s).is_ok())
}
