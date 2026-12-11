//! Encrypted email in the app: your keys (sealed with a key from the
//! system's secret store), people's keys (Contacts, then Autocrypt),
//! encrypting and signing what you send, and opening what you get.
//!
//! Decrypted email is never written to the database: it is read with the key
//! each time it is opened, and it is never sent to AI.
//!
//! Feature doc: docs/features/43-encrypted-email.md

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use timestack_core::mail::{Attachment, Message, OwnKey, Protection};
use timestack_core::{Id, now_ms};
use timestack_mail::pgp::{self, Protect, PublicKey as SignedPublicKey, SecretKey as SignedSecretKey, Signature};
use zeroize::Zeroizing;

use crate::app::AppState;
use crate::sync::with_store;

/// The secret-store entry that holds the key sealing your private keys.
const SEAL_KEY: &str = "TimeStack/openpgp-seal";

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// The sealing key: made the first time it is needed.
fn seal_key(app: &AppHandle) -> Result<Zeroizing<String>, String> {
    let secrets = &app.state::<AppState>().secrets;
    if let Some(k) = secrets.get(SEAL_KEY).map_err(err)? {
        return Ok(Zeroizing::new(k));
    }
    let mut raw = Zeroizing::new([0u8; 32]);
    getrandom::fill(raw.as_mut()).map_err(err)?;
    let hex: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    secrets.set(SEAL_KEY, &hex).map_err(err)?;
    Ok(Zeroizing::new(hex))
}

fn seal(app: &AppHandle, key: &SignedSecretKey) -> Result<String, String> {
    let bytes = Zeroizing::new(pgp::secret_bytes(key).map_err(err)?);
    let sealed = timestack_store::backup::seal(&bytes, &seal_key(app)?).map_err(err)?;
    Ok(timestack_mail::b64::encode(&sealed))
}

fn unseal(app: &AppHandle, own: &OwnKey) -> Result<SignedSecretKey, String> {
    let sealed = timestack_mail::b64::decode(&own.sealed).ok_or("The stored private key cannot be read.")?;
    let bytes = Zeroizing::new(timestack_store::backup::open(&sealed, &seal_key(app)?).map_err(|_| {
        "This private key was sealed on another PC or before a reset. Import your key again in Settings › Mail › Encryption."
            .to_owned()
    })?);
    let mut key = pgp::secret_from_bytes(&bytes).map_err(err)?;
    // Keys made by earlier versions stated no hashes, so GnuPG signed replies with
    // SHA-1, which is refused: they are signed again once, and the public key
    // given to others (and sent in Autocrypt) carries the preferences.
    if pgp::add_preferences(&mut key).unwrap_or(false) {
        let public = pgp::armor_public(&key.to_public_key()).map_err(err)?;
        let updated = OwnKey { public, sealed: seal(app, &key)?, ..own.clone() };
        with_store(app, |s| s.put_own_key(&updated))?;
    }
    Ok(key)
}

/// One of your keys, as the window shows it: never the private key.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyView {
    /// Its ID.
    pub id: Id,
    /// The address it is for.
    pub address: String,
    /// Its fingerprint.
    pub fingerprint: String,
    /// When it was made or added.
    pub created: i64,
    /// The public key, armored, to give to others.
    pub public: String,
}

impl From<&OwnKey> for KeyView {
    fn from(k: &OwnKey) -> Self {
        Self {
            id: k.id.clone(),
            address: k.address.clone(),
            fingerprint: k.fingerprint.clone(),
            created: k.created,
            public: k.public.clone(),
        }
    }
}

/// Your keys.
pub fn keys(app: &AppHandle) -> Result<Vec<KeyView>, String> {
    Ok(with_store(app, |s| s.own_keys())?.iter().map(KeyView::from).collect())
}

fn my_addresses(app: &AppHandle) -> Result<Vec<String>, String> {
    Ok(with_store(app, |s| s.accounts())?
        .iter()
        .filter(|a| a.mail)
        .flat_map(|a| a.addresses().map(str::to_lowercase).collect::<Vec<_>>())
        .collect())
}

fn store_key(app: &AppHandle, address: &str, key: &SignedSecretKey) -> Result<KeyView, String> {
    let public = key.to_public_key();
    let own = OwnKey {
        id: Id::generate().map_err(err)?,
        address: address.to_owned(),
        fingerprint: pgp::info(&public).fingerprint,
        public: pgp::armor_public(&public).map_err(err)?,
        sealed: seal(app, key)?,
        created: now_ms(),
    };
    with_store(app, |s| {
        // One key per address: a new one replaces the one before.
        for old in s.own_keys()?.into_iter().filter(|k| k.address == own.address) {
            s.delete_own_key(&old.id)?;
        }
        s.put_own_key(&own)
    })?;
    Ok(KeyView::from(&own))
}

/// Makes a key for one of your addresses.
pub fn create(app: &AppHandle, address: &str, name: &str) -> Result<KeyView, String> {
    let address = address.trim().to_lowercase();
    if !my_addresses(app)?.contains(&address) {
        return Err(format!("{address} is not one of your mailbox addresses."));
    }
    let key = pgp::generate(name, &address).map_err(err)?;
    store_key(app, &address, &key)
}

/// Adds a private key made elsewhere (GnuPG, Thunderbird, Proton), for the
/// first of its addresses that is one of yours.
pub fn import(app: &AppHandle, armored: &str, passphrase: &str) -> Result<KeyView, String> {
    let key = pgp::secret_key(armored, passphrase).map_err(err)?;
    let mine = my_addresses(app)?;
    let info = pgp::info(&key.to_public_key());
    let address =
        info.addresses.iter().find(|a| mine.contains(a)).cloned().ok_or_else(|| {
            format!("The key is for {}, which is not one of your mailbox addresses.", info.addresses.join(", "))
        })?;
    store_key(app, &address, &key)
}

/// Writes your private key, locked with `passphrase`, to Downloads; returns the path.
pub fn export(app: &AppHandle, id: &str, passphrase: &str) -> Result<std::path::PathBuf, String> {
    if passphrase.chars().count() < 8 {
        return Err("Choose a passphrase of at least 8 characters to protect the copy.".to_owned());
    }
    let own = with_store(app, |s| s.own_keys())?.into_iter().find(|k| k.id.as_str() == id).ok_or("That key is gone.")?;
    let key = unseal(app, &own)?;
    let armored = Zeroizing::new(pgp::armor_secret(&key, passphrase).map_err(err)?);
    crate::people::to_downloads(&format!("{} private key.asc", own.address), &armored)
}

/// Deletes one of your keys. Email encrypted to it can no longer be read here.
pub fn delete(app: &AppHandle, id: &str) -> Result<(), String> {
    with_store(app, |s| s.delete_own_key(&Id::from_string(id)))
}

/// What a public key says about itself, after checking it.
pub fn key_info(armored: &str) -> Result<pgp::KeyInfo, String> {
    pgp::public_key(armored).map(|k| pgp::info(&k)).map_err(err)
}

// ------------------------------------------------------------ people's keys

fn autocrypt_meta(address: &str) -> String {
    format!("autocrypt:{}", address.trim().to_lowercase())
}

/// A key seen in an Autocrypt header, with the date of its email.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Seen {
    key: String,
    date: i64,
}

/// Keeps the key of an Autocrypt header, when its email is newer than the
/// one that gave the key kept so far.
pub fn remember_autocrypt(app: &AppHandle, address: &str, armored: &str, date: i64) {
    let key = autocrypt_meta(address);
    let old: Option<Seen> = with_store(app, |s| s.meta(&key)).ok().flatten().and_then(|v| serde_json::from_str(&v).ok());
    if old.is_some_and(|o| o.date >= date || o.key == armored) {
        return;
    }
    let value = serde_json::to_string(&Seen { key: armored.to_owned(), date }).unwrap_or_default();
    let _ = with_store(app, |s| s.set_meta(&key, Some(&value)));
}

/// The key of an address from its Autocrypt header, armored.
pub fn autocrypt_key(app: &AppHandle, address: &str) -> Option<String> {
    with_store(app, |s| s.meta(&autocrypt_meta(address)))
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str::<Seen>(&v).ok())
        .map(|s| s.key)
}

/// Where the key of an address comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum KeySource {
    /// Its person in Contacts.
    Contact,
    /// One of your own keys.
    Own,
    /// An Autocrypt header in an email from it (not checked by you).
    Autocrypt,
    /// No key.
    None,
}

/// The key of an address: from Contacts first, then your own keys, then
/// Autocrypt.
fn key_of(app: &AppHandle, address: &str) -> (KeySource, Option<SignedPublicKey>) {
    let people = with_store(app, |s| s.people()).unwrap_or_default();
    if let Some(k) =
        people.iter().filter(|p| p.has_address(address) && !p.key.is_empty()).find_map(|p| pgp::public_key(&p.key).ok())
    {
        return (KeySource::Contact, Some(k));
    }
    let own = with_store(app, |s| s.own_keys()).unwrap_or_default();
    if let Some(k) =
        own.iter().filter(|k| k.address.eq_ignore_ascii_case(address.trim())).find_map(|k| pgp::public_key(&k.public).ok())
    {
        return (KeySource::Own, Some(k));
    }
    match autocrypt_key(app, address).and_then(|k| pgp::public_key(&k).ok()) {
        Some(k) => (KeySource::Autocrypt, Some(k)),
        None => (KeySource::None, None),
    }
}

/// Whether each recipient has a key, for the Encrypt switch in a new email.
pub fn recipients(app: &AppHandle, addresses: &[String]) -> Vec<(String, KeySource)> {
    addresses.iter().map(|a| (a.trim().to_lowercase(), key_of(app, a).0)).collect()
}

/// Whether the sender has a key, for the Sign switch.
pub fn has_own_key(app: &AppHandle, address: &str) -> bool {
    with_store(app, |s| s.own_keys()).unwrap_or_default().iter().any(|k| k.address.eq_ignore_ascii_case(address))
}

fn own_secret(app: &AppHandle, address: &str) -> Result<Option<SignedSecretKey>, String> {
    let own = with_store(app, |s| s.own_keys())?;
    own.iter().find(|k| k.address.eq_ignore_ascii_case(address)).map(|k| unseal(app, k)).transpose()
}

fn setting_on(app: &AppHandle, name: &str, default: bool) -> bool {
    with_store(app, |s| s.settings()).ok().and_then(|v| v.get(name).and_then(serde_json::Value::as_bool)).unwrap_or(default)
}

/// Encrypts or signs an email about to be queued. Encrypting needs a key
/// for every recipient; your own key is added so Sent can be read here.
pub fn protect(
    app: &AppHandle,
    sender: &str,
    recipients: &[String],
    raw: &[u8],
    encrypt: bool,
    sign: bool,
) -> Result<Vec<u8>, String> {
    let mine = own_secret(app, sender)?;
    if sign && mine.is_none() {
        return Err(format!("There is no key for {sender} to sign with. Make one in Settings › Mail › Encryption."));
    }
    let signer = if sign { mine.as_ref() } else { None };
    let mut boundary_bytes = [0u8; 12];
    getrandom::fill(&mut boundary_bytes).map_err(err)?;
    let boundary = format!("ts-{}", boundary_bytes.iter().map(|b| format!("{b:02x}")).collect::<String>());
    if !encrypt {
        let key = signer.ok_or("There is no key to sign with.")?;
        return pgp::protect(raw, &Protect::Sign(key), &boundary).map_err(err);
    }
    let mut to = Vec::new();
    let mut missing = Vec::new();
    for r in recipients {
        match key_of(app, r).1 {
            Some(k) => to.push(k),
            None => missing.push(r.clone()),
        }
    }
    if !missing.is_empty() {
        return Err(format!(
            "There is no key for {}. Add it to the person in Contacts, or send without encryption.",
            missing.join(", ")
        ));
    }
    if let Some(m) = &mine {
        to.push(m.to_public_key());
    }
    let hide_subject = setting_on(app, "pgpHideSubject", true);
    pgp::protect(raw, &Protect::Encrypt { to: &to, sign: signer, hide_subject }, &boundary).map_err(err)
}

/// Adds your public key as an Autocrypt header, when you have a key for the
/// sender address and the setting is on.
pub fn with_autocrypt(app: &AppHandle, sender: &str, raw: Vec<u8>) -> Vec<u8> {
    if !setting_on(app, "pgpAutocrypt", true) {
        return raw;
    }
    let own = with_store(app, |s| s.own_keys()).unwrap_or_default();
    let Some(k) = own.iter().find(|k| k.address.eq_ignore_ascii_case(sender)).and_then(|k| pgp::public_key(&k.public).ok())
    else {
        return raw;
    };
    match pgp::autocrypt_value(sender, &k) {
        Ok(v) => pgp::add_header(&raw, "Autocrypt", &v),
        Err(_) => raw,
    }
}

// ------------------------------------------------------------ opening

/// An encrypted or signed email as opened.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Opened {
    /// It was encrypted.
    pub encrypted: bool,
    /// Its signature.
    pub signature: Signature,
    /// The subject inside, when the outer one is hidden.
    pub subject: Option<String>,
    /// Its attachments, read from the decrypted content.
    pub attachments: Vec<Attachment>,
    /// Why it could not be opened.
    pub error: Option<String>,
}

fn sender_keys(app: &AppHandle, m: &Message) -> Vec<SignedPublicKey> {
    key_of(app, &m.from.address).1.into_iter().collect()
}

/// The decrypted content of an encrypted email (the content's headers and
/// its body), and its signature.
pub fn decrypt_inner(app: &AppHandle, m: &Message, raw: &[u8]) -> Result<(Vec<u8>, Signature), String> {
    let payload = pgp::encrypted_payload(raw).ok_or("This email's encrypted part cannot be read.")?;
    let own = with_store(app, |s| s.own_keys())?;
    if own.is_empty() {
        return Err("This email is encrypted. Add your private key in Settings › Mail › Encryption to read it.".to_owned());
    }
    let keys: Vec<SignedSecretKey> = own.iter().filter_map(|k| unseal(app, k).ok()).collect();
    let (inner, sig) = pgp::decrypt(&payload, &keys, &sender_keys(app, m)).map_err(err)?;
    // An inner signed part (signed, then encrypted as a whole) is checked too.
    if sig == Signature::None
        && let Some((part, s)) = pgp::signed_parts(&inner)
    {
        let checked = pgp::verify_detached(&part, &s, &sender_keys(app, m));
        return Ok((inner, checked));
    }
    Ok((inner, sig))
}

/// Whether decrypted content is a MIME entity (PGP/MIME) rather than plain
/// text (inline PGP).
fn is_entity(inner: &[u8]) -> bool {
    let head = String::from_utf8_lossy(&inner[..inner.len().min(4096)]).to_ascii_lowercase();
    head.starts_with("content-") || head.contains("\ncontent-type:")
}

/// Opens an encrypted email for reading, or checks a signed one: the body
/// (cleaned as any email is) and what to show about it.
pub fn open(app: &AppHandle, m: &Message, raw: Option<&[u8]>) -> (String, String, Opened) {
    let encrypted = m.protection == Protection::Encrypted;
    let Some(raw) = raw else {
        let error = Some("The email is not kept on this PC; it is older than the offline mail setting.".to_owned());
        return (String::new(), String::new(), Opened { encrypted, error, ..Opened::default() });
    };
    match m.protection {
        Protection::Encrypted => match decrypt_inner(app, m, raw) {
            Ok((inner, signature)) => {
                let entity = is_entity(&inner);
                let parsed = if entity { timestack_mail::parse::parse_inner(&inner) } else { None };
                let (html, text, attachments) = match parsed {
                    Some(p) => {
                        let html = if p.html.is_empty() {
                            timestack_mail::clean::text_to_html(&p.text)
                        } else {
                            timestack_mail::clean::clean(&p.html)
                        };
                        (html, p.text, p.attachments)
                    }
                    None => {
                        let text = String::from_utf8_lossy(&inner).into_owned();
                        (timestack_mail::clean::text_to_html(&text), text, Vec::new())
                    }
                };
                let subject = if entity { pgp::inner_subject(&inner) } else { None };
                (html, text, Opened { encrypted: true, signature, subject, attachments, error: None })
            }
            Err(e) => (String::new(), String::new(), Opened { encrypted: true, error: Some(e), ..Opened::default() }),
        },
        Protection::Signed => {
            let signature = match pgp::signed_parts(raw) {
                Some((part, sig)) => pgp::verify_detached(&part, &sig, &sender_keys(app, m)),
                None => Signature::Bad,
            };
            (String::new(), String::new(), Opened { signature, ..Opened::default() })
        }
        Protection::Plain => (String::new(), String::new(), Opened::default()),
    }
}

/// The name and bytes of an attachment of an encrypted email.
pub fn attachment(app: &AppHandle, m: &Message, raw: &[u8], index: usize) -> Result<(String, Vec<u8>), String> {
    let (inner, _) = decrypt_inner(app, m, raw)?;
    let mut with_head = b"From: <>\r\n".to_vec();
    with_head.extend_from_slice(&inner);
    let p = timestack_mail::parse::parse(&with_head).ok_or("The email could not be read.")?;
    let a = p.attachments.iter().find(|a| a.index == index).ok_or("That attachment is gone.")?;
    let bytes = timestack_mail::parse::attachment(&with_head, index).ok_or("The file could not be read.")?;
    Ok((a.name.clone(), bytes))
}
