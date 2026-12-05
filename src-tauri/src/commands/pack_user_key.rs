//! Réglage de la clé XXTEA personnelle des packs ([`pack_user_key`]).
//!
//! Chaque commande rend la clé masquée (début et fin) : la clé entière ne
//! revient jamais vers l'interface une fois chargée.
use tauri::Manager;

use crate::support::pack_user_key;
use crate::support::user_message::{codes, UserMessage};

/// Un fichier de clé tient en quelques dizaines d'octets ; au-delà, ce n'est
/// pas une clé et il n'est pas lu en entier.
const KEY_FILE_LIMIT: u64 = 4096;

fn config_dir(app: &tauri::AppHandle) -> Result<std::path::PathBuf, UserMessage> {
    app.path().app_config_dir().map_err(|error| {
        UserMessage::new(codes::PACK_USER_KEY_SAVE_FAILED).param("error", error.to_string())
    })
}

fn store(app: &tauri::AppHandle, bytes: &[u8]) -> Result<String, UserMessage> {
    let key = pack_user_key::parse(bytes)
        .ok_or_else(|| UserMessage::new(codes::PACK_USER_KEY_INVALID))?;
    pack_user_key::save(&config_dir(app)?, Some(key))?;
    log::info!(target: "files", "Clé personnelle des packs chargée.");
    Ok(pack_user_key::masked(&key))
}

/// La clé active, masquée, ou `None`.
#[tauri::command]
pub fn pack_user_key_status() -> Option<String> {
    pack_user_key::current().map(|key| pack_user_key::masked(&key))
}

/// Enregistre une clé saisie en hexadécimal.
#[tauri::command]
pub fn pack_user_key_set(app: tauri::AppHandle, text: String) -> Result<String, UserMessage> {
    store(&app, text.as_bytes())
}

/// Enregistre la clé contenue dans un fichier : 16 octets bruts ou 32 chiffres
/// hexadécimaux.
#[tauri::command]
pub fn pack_user_key_load_file(app: tauri::AppHandle, path: String) -> Result<String, UserMessage> {
    use std::io::Read;
    let read_failed =
        |error: String| UserMessage::new(codes::PACK_USER_KEY_READ_FAILED).param("error", error);
    let mut bytes = Vec::new();
    std::fs::File::open(&path)
        .map_err(|error| read_failed(error.to_string()))?
        .take(KEY_FILE_LIMIT + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| read_failed(error.to_string()))?;
    if bytes.len() as u64 > KEY_FILE_LIMIT {
        return Err(UserMessage::new(codes::PACK_USER_KEY_INVALID));
    }
    store(&app, &bytes)
}

/// Retire la clé : seules la lecture en clair et la clé commune restent.
#[tauri::command]
pub fn pack_user_key_clear(app: tauri::AppHandle) -> Result<(), UserMessage> {
    pack_user_key::save(&config_dir(&app)?, None)?;
    log::info!(target: "files", "Clé personnelle des packs retirée.");
    Ok(())
}
