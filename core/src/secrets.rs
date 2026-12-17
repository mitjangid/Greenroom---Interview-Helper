//! Encrypted secrets file (`secrets.enc`).
//!
//! The API key is stored inside `<app folder>/data/secrets.enc`.
//! Encryption: AES-256-GCM. Key: Argon2id(passphrase, random salt).
//! There is no OS keychain and no recovery backdoor.

use crate::hex;
use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::io;
use std::path::Path;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const MAGIC: &str = "greenroom-secrets-v1";
const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;
const KEY_LEN: usize = 32;
const ARGON_MEM_KIB: u32 = 64 * 1024;
const ARGON_ITERS: u32 = 3;
const ARGON_PARALLELISM: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default, Zeroize, ZeroizeOnDrop)]
pub struct SecretData {
    #[serde(default)]
    pub api_key: String,
    /// 32 random bytes as hex. Used as the SQLCipher key for greenroom.db.
    #[serde(default)]
    pub db_key: String,
}

/// Make a new random database key (32 bytes as 64 hex characters).
pub fn generate_db_key() -> String {
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(&bytes)
}

/// Add a database key to old key files that do not have one yet.
/// Returns true when a new key was added.
pub fn ensure_db_key(data: &mut SecretData) -> bool {
    if data.db_key.len() == 64 && data.db_key.bytes().all(|b| b.is_ascii_hexdigit()) {
        false
    } else {
        data.db_key = generate_db_key();
        true
    }
}

#[derive(Debug)]
pub enum SecretsError {
    NotFound,
    WrongPassphrase,
    Corrupt(String),
    Io(io::Error),
}

impl fmt::Display for SecretsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SecretsError::NotFound => write!(f, "No saved keys were found."),
            SecretsError::WrongPassphrase => {
                write!(f, "The passphrase is wrong, or the file is damaged.")
            }
            SecretsError::Corrupt(reason) => write!(f, "The keys file is damaged: {reason}"),
            SecretsError::Io(err) => write!(f, "Keys file error: {err}"),
        }
    }
}

impl std::error::Error for SecretsError {}

impl From<io::Error> for SecretsError {
    fn from(err: io::Error) -> Self {
        SecretsError::Io(err)
    }
}

#[derive(Debug, Serialize, Deserialize)]
struct SecretsFile {
    magic: String,
    salt: String,
    nonce: String,
    ciphertext: String,
}

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; KEY_LEN]>, SecretsError> {
    let params = Params::new(ARGON_MEM_KIB, ARGON_ITERS, ARGON_PARALLELISM, Some(KEY_LEN))
        .map_err(|e| SecretsError::Corrupt(format!("bad crypto parameters: {e}")))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; KEY_LEN]);
    argon
        .hash_password_into(passphrase.as_bytes(), salt, key.as_mut())
        .map_err(|e| SecretsError::Corrupt(format!("key derivation failed: {e}")))?;
    Ok(key)
}

/// Encrypt secret data with a passphrase. Returns the JSON text for `secrets.enc`.
pub fn encrypt(passphrase: &str, data: &SecretData) -> Result<String, SecretsError> {
    if passphrase.is_empty() {
        return Err(SecretsError::Corrupt("passphrase is empty".into()));
    }
    let mut salt = [0u8; SALT_LEN];
    rand::rngs::OsRng.fill_bytes(&mut salt);
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);

    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| SecretsError::Corrupt(format!("cipher init failed: {e}")))?;
    let mut plaintext = Zeroizing::new(
        serde_json::to_vec(data)
            .map_err(|e| SecretsError::Corrupt(format!("cannot serialize secrets: {e}")))?,
    );
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_slice())
        .map_err(|_| SecretsError::Corrupt("encryption failed".into()))?;
    plaintext.zeroize();

    let file = SecretsFile {
        magic: MAGIC.to_string(),
        salt: hex::encode(&salt),
        nonce: hex::encode(&nonce_bytes),
        ciphertext: hex::encode(&ciphertext),
    };
    serde_json::to_string_pretty(&file)
        .map_err(|e| SecretsError::Corrupt(format!("cannot write secrets text: {e}")))
}

/// Decrypt the JSON text from `secrets.enc`.
pub fn decrypt(passphrase: &str, text: &str) -> Result<SecretData, SecretsError> {
    let file: SecretsFile =
        serde_json::from_str(text).map_err(|e| SecretsError::Corrupt(e.to_string()))?;
    if file.magic != MAGIC {
        return Err(SecretsError::Corrupt("unknown file version".into()));
    }
    let salt = hex::decode(&file.salt).ok_or_else(|| SecretsError::Corrupt("bad salt".into()))?;
    let nonce_bytes =
        hex::decode(&file.nonce).ok_or_else(|| SecretsError::Corrupt("bad nonce".into()))?;
    let ciphertext = hex::decode(&file.ciphertext)
        .ok_or_else(|| SecretsError::Corrupt("bad ciphertext".into()))?;
    if salt.len() != SALT_LEN || nonce_bytes.len() != NONCE_LEN {
        return Err(SecretsError::Corrupt("bad field size".into()));
    }
    let key = derive_key(passphrase, &salt)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())
        .map_err(|e| SecretsError::Corrupt(format!("cipher init failed: {e}")))?;
    let nonce = Nonce::from_slice(&nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, ciphertext.as_slice())
        .map_err(|_| SecretsError::WrongPassphrase)?;
    let plaintext = Zeroizing::new(plaintext);
    serde_json::from_slice(&plaintext).map_err(|e| SecretsError::Corrupt(e.to_string()))
}

pub fn secrets_exist(path: &Path) -> bool {
    path.is_file()
}

/// Wipe a secret string in memory and clear it.
pub fn wipe(text: &mut String) {
    text.zeroize();
}

/// Encrypt and save to disk (atomic replace).
pub fn save_secrets(path: &Path, passphrase: &str, data: &SecretData) -> Result<(), SecretsError> {
    let text = encrypt(passphrase, data)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("enc.tmp");
    fs::write(&tmp, text)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
    }
    fs::rename(&tmp, path)?;
    Ok(())
}

/// Load and decrypt from disk.
pub fn load_secrets(path: &Path, passphrase: &str) -> Result<SecretData, SecretsError> {
    match fs::read_to_string(path) {
        Ok(text) => decrypt(passphrase, &text),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Err(SecretsError::NotFound),
        Err(err) => Err(SecretsError::Io(err)),
    }
}

pub fn delete_secrets(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_path(tag: &str) -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("greenroom-secrets-{tag}-{nanos}"))
            .join("secrets.enc")
    }

    const KEY: &str = "sk-or-v1-super-secret-key-123456";
    const PASS: &str = "correct horse battery";

    #[test]
    fn encrypt_decrypt_round_trip() {
        let data = SecretData {
            api_key: KEY.to_string(),
            db_key: String::new(),
        };
        let text = encrypt(PASS, &data).unwrap();
        assert!(text.contains("greenroom-secrets-v1"));
        assert!(!text.contains(KEY), "plaintext key must not be in the file");
        let loaded = decrypt(PASS, &text).unwrap();
        assert_eq!(loaded, data);
    }

    #[test]
    fn wrong_passphrase_fails() {
        let data = SecretData {
            api_key: KEY.to_string(),
            db_key: String::new(),
        };
        let text = encrypt(PASS, &data).unwrap();
        let err = decrypt("wrong passphrase", &text).unwrap_err();
        assert!(matches!(err, SecretsError::WrongPassphrase));
    }

    #[test]
    fn tampered_file_fails() {
        let data = SecretData {
            api_key: KEY.to_string(),
            db_key: String::new(),
        };
        let text = encrypt(PASS, &data).unwrap();
        let mut file: serde_json::Value = serde_json::from_str(&text).unwrap();
        let ct = file["ciphertext"].as_str().unwrap().to_string();
        let mut bytes = hex::decode(&ct).unwrap();
        bytes[0] ^= 0xff;
        file["ciphertext"] = serde_json::Value::String(hex::encode(&bytes));
        let err = decrypt(PASS, &file.to_string()).unwrap_err();
        assert!(matches!(err, SecretsError::WrongPassphrase));
    }

    #[test]
    fn two_encryptions_differ() {
        let data = SecretData {
            api_key: KEY.to_string(),
            db_key: String::new(),
        };
        let a = encrypt(PASS, &data).unwrap();
        let b = encrypt(PASS, &data).unwrap();
        assert_ne!(a, b);
        assert_eq!(decrypt(PASS, &a).unwrap(), decrypt(PASS, &b).unwrap());
    }

    #[test]
    fn save_and_load_file() {
        let path = temp_path("save");
        let data = SecretData {
            api_key: KEY.to_string(),
            db_key: String::new(),
        };
        save_secrets(&path, PASS, &data).unwrap();
        assert!(secrets_exist(&path));
        assert_eq!(load_secrets(&path, PASS).unwrap(), data);
        assert!(!path.with_extension("enc.tmp").exists());
        delete_secrets(&path).unwrap();
        assert!(!secrets_exist(&path));
        assert!(matches!(
            load_secrets(&path, PASS).unwrap_err(),
            SecretsError::NotFound
        ));
    }

    #[test]
    fn db_key_is_generated_and_encrypted() {
        let mut data = SecretData {
            api_key: KEY.to_string(),
            db_key: String::new(),
        };
        assert!(ensure_db_key(&mut data));
        assert_eq!(data.db_key.len(), 64);
        assert!(data.db_key.bytes().all(|b| b.is_ascii_hexdigit()));
        let saved = data.db_key.clone();
        assert!(!ensure_db_key(&mut data));
        assert_eq!(data.db_key, saved);
        let other = generate_db_key();
        assert_ne!(other, saved);
        let text = encrypt(PASS, &data).unwrap();
        assert!(!text.contains(&saved), "db key must not be plaintext");
        let loaded = decrypt(PASS, &text).unwrap();
        assert_eq!(loaded.db_key, saved);
    }

    #[test]
    fn corrupt_file_is_reported() {
        let err = decrypt(PASS, "not json").unwrap_err();
        assert!(matches!(err, SecretsError::Corrupt(_)));
        let bad_version = r#"{"magic":"x","salt":"00","nonce":"00","ciphertext":"00"}"#;
        assert!(matches!(
            decrypt(PASS, bad_version).unwrap_err(),
            SecretsError::Corrupt(_)
        ));
    }
}
