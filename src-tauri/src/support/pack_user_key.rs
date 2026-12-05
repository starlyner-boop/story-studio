//! La clé XXTEA personnelle des packs au format appareil.
//!
//! Elle s'ajoute à la clé commune ([`super::fs_pack_reader`]) : un pack est
//! d'abord lu en clair, puis avec la clé commune, et seulement ensuite avec
//! cette clé. Elle ne remplace donc jamais la lecture des packs ordinaires.
//! Elle ne couvre que le chiffrement XXTEA partiel des packs ; le chiffrement
//! AES lié à un appareil reste hors de portée.
//!
//! La clé est conservée en local, en hexadécimal, dans le dossier de
//! configuration de l'application, et relue au démarrage avant toute analyse.

use std::path::{Path, PathBuf};
use std::sync::RwLock;

use crate::support::user_message::{codes, UserMessage};

const FILE_NAME: &str = "pack-user-key.txt";

static USER_KEY: RwLock<Option<[u8; 16]>> = RwLock::new(None);

/// La clé active, s'il y en a une.
pub(crate) fn current() -> Option<[u8; 16]> {
    *USER_KEY
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn replace(key: Option<[u8; 16]>) {
    *USER_KEY
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = key;
}

/// Lit une clé depuis le contenu d'un fichier ou un texte saisi.
///
/// Accepte exactement 16 octets bruts, ou 32 chiffres hexadécimaux. Le texte
/// tolère les espaces, les retours à la ligne, les séparateurs `:` `,` `-`
/// et les préfixes `0x` : `91bd7a0a…`, `91:bd:7a…` et `0x91, 0xbd, …` sont
/// trois écritures de la même clé.
pub(crate) fn parse(bytes: &[u8]) -> Option<[u8; 16]> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        let without_prefixes = text.replace("0x", "").replace("0X", "");
        let digits: String = without_prefixes
            .chars()
            .filter(|c| !c.is_whitespace() && !matches!(c, ':' | ',' | '-'))
            .collect();
        if digits.len() == 32 && digits.chars().all(|c| c.is_ascii_hexdigit()) {
            let mut key = [0u8; 16];
            for (index, byte) in key.iter_mut().enumerate() {
                *byte = u8::from_str_radix(&digits[index * 2..index * 2 + 2], 16).ok()?;
            }
            return Some(key);
        }
    }
    <[u8; 16]>::try_from(bytes).ok()
}

/// La clé en hexadécimal minuscule, telle qu'elle est enregistrée.
pub(crate) fn to_hex(key: &[u8; 16]) -> String {
    key.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Ce que l'interface affiche : début et fin de la clé, jamais la clé entière.
pub(crate) fn masked(key: &[u8; 16]) -> String {
    let hex = to_hex(key);
    format!("{}…{}", &hex[..4], &hex[28..])
}

fn storage(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

/// Relit la clé enregistrée. Un fichier absent ou illisible laisse l'application
/// sans clé personnelle : la lecture des packs ordinaires n'en dépend pas.
pub(crate) fn load(dir: &Path) {
    let key = std::fs::read(storage(dir))
        .ok()
        .and_then(|bytes| parse(&bytes));
    if key.is_none() && storage(dir).exists() {
        log::warn!(target: "files", "La clé personnelle enregistrée est illisible ; elle est ignorée.");
    }
    replace(key);
}

/// Enregistre la clé, ou l'efface avec `None`, puis la rend active.
pub(crate) fn save(dir: &Path, key: Option<[u8; 16]>) -> Result<(), UserMessage> {
    let path = storage(dir);
    let result = match key {
        Some(key) => std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::write(&path, format!("{}\n", to_hex(&key)))),
        None => match std::fs::remove_file(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            other => other,
        },
    };
    result.map_err(|error| {
        UserMessage::new(codes::PACK_USER_KEY_SAVE_FAILED).param("error", error.to_string())
    })?;
    replace(key);
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Les tests qui changent la clé globale passent par ce verrou : la suite
    /// tourne en parallèle et la clé est partagée par tout le processus.
    pub(crate) static GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// Rend `key` active le temps de `body`, puis restaure l'absence de clé.
    pub(crate) fn with_key<T>(key: Option<[u8; 16]>, body: impl FnOnce() -> T) -> T {
        let _lock = GUARD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        replace(key);
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
        replace(None);
        result.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    }

    const KEY: [u8; 16] = [
        0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32,
        0x10,
    ];

    #[test]
    fn toutes_les_ecritures_d_une_cle_sont_acceptees() {
        for text in [
            "0123456789abcdeffedcba9876543210",
            "0123456789ABCDEFFEDCBA9876543210\n",
            "01:23:45:67:89:ab:cd:ef:fe:dc:ba:98:76:54:32:10",
            "0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef,\n0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10",
            "0123-4567-89ab-cdef fedc-ba98-7654-3210",
        ] {
            assert_eq!(parse(text.as_bytes()), Some(KEY), "{text:?}");
        }
        assert_eq!(parse(&KEY), Some(KEY), "16 octets bruts");
    }

    #[test]
    fn une_cle_mal_formee_est_refusee() {
        for text in [
            "",
            "0123",
            "0123456789abcdeffedcba98765432",
            "zz23456789abcdeffedcba9876543210",
        ] {
            assert_eq!(parse(text.as_bytes()), None, "{text:?}");
        }
        assert_eq!(parse(&[0u8; 15]), None);
        assert_eq!(parse(&[0u8; 17]), None);
    }

    #[test]
    fn la_cle_est_enregistree_relue_puis_effacee() {
        let dir =
            std::env::temp_dir().join(format!("story_studio_pack_user_key_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        with_key(None, || {
            save(&dir, Some(KEY)).unwrap();
            assert_eq!(current(), Some(KEY));
            replace(None);
            load(&dir);
            assert_eq!(current(), Some(KEY), "relue au démarrage");
            save(&dir, None).unwrap();
            assert_eq!(current(), None);
            assert!(!storage(&dir).exists());
            save(&dir, None).unwrap();
        });
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn l_affichage_masque_la_cle() {
        assert_eq!(masked(&KEY), "0123…3210");
    }
}
