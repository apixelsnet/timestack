//! OpenPGP email: keys, PGP/MIME encryption and signatures (RFC 3156), the
//! hidden subject of encrypted email (protected headers), and Autocrypt
//! headers that carry a public key.
//!
//! Only encryption with integrity protection is read (no legacy packets
//! without it), and only an email whose whole body is encrypted is opened,
//! so decrypted text is never joined with parts an attacker could add
//! around it.
//!
//! Feature doc: docs/features/43-encrypted-email.md

use ::pgp::composed::{
    ArmorOptions, Deserializable, DetachedSignature, EncryptionCaps, KeyType, Message, MessageBuilder, SecretKeyParamsBuilder,
    SignedPublicKey, SignedPublicSubKey, SignedSecretKey, SubkeyParamsBuilder,
};
use ::pgp::crypto::ecc_curve::ECCCurve;
use ::pgp::crypto::hash::HashAlgorithm;
use ::pgp::crypto::sym::SymmetricKeyAlgorithm;
use ::pgp::packet::{Features, KeyFlags, UserId};
use ::pgp::ser::Serialize as _;
use ::pgp::types::{CompressionAlgorithm, EcdhPublicParams, KeyDetails, Password, PublicParams, SigningKey, VerifyingKey};
use rand::thread_rng;
use serde::Serialize;
use timestack_core::mail::Protection;

pub use ::pgp::composed::{SignedPublicKey as PublicKey, SignedSecretKey as SecretKey};

// The exception for RUSTSEC-2026-0620 in deny.toml holds only with this backend. The flag
// reaches every crate, so when it is missing here it is missing in curve25519-dalek too.
// rustdoc does not get compiler flags and makes no program.
#[cfg(not(any(curve25519_dalek_backend = "serial", doc, doctest)))]
compile_error!(
    "TimeStack must be built with --cfg curve25519_dalek_backend=\"serial\" (RUSTSEC-2026-0620). \
     .cargo/config.toml sets it, and a RUSTFLAGS variable replaces it: unset RUSTFLAGS, or add the flag to it."
);

/// The largest armored key read, in bytes.
pub const MAX_KEY: usize = 64 * 1024;
/// The largest Autocrypt key read, in bytes once decoded.
pub const MAX_AUTOCRYPT: usize = 16 * 1024;
/// The most decrypted content read, in bytes: a compressed message cannot grow past it.
pub const MAX_PLAIN: u64 = 100 * 1024 * 1024;

/// What can go wrong with OpenPGP.
#[derive(Debug, thiserror::Error)]
pub enum PgpError {
    /// The text is not a key of the kind needed.
    #[error("{0}")]
    Key(String),
    /// Encrypting, decrypting or signing failed.
    #[error("{0}")]
    Crypto(String),
    /// The email is not one this can read.
    #[error("{0}")]
    Format(String),
}

fn crypto(e: impl std::fmt::Display) -> PgpError {
    PgpError::Crypto(e.to_string())
}

/// Result of an OpenPGP call.
pub type Result<T> = std::result::Result<T, PgpError>;

/// What a key says about itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyInfo {
    /// Its fingerprint, upper-case hex.
    pub fingerprint: String,
    /// Its user IDs, such as "Sam Lee <sam@example.com>".
    pub users: Vec<String>,
    /// The email addresses in its user IDs, lower case.
    pub addresses: Vec<String>,
}

/// A signature's result, for the window.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase", tag = "state")]
pub enum Signature {
    /// Not signed.
    #[default]
    None,
    /// Signed with the sender's key, as known here.
    Verified {
        /// The key that signed.
        fingerprint: String,
    },
    /// Signed, but no key of the sender is known here to check it.
    Unknown,
    /// Signed, but the signature does not match the email or the key.
    Bad,
}

fn fingerprint(k: &impl KeyDetails) -> String {
    format!("{:X}", k.fingerprint())
}

/// The address in a user ID: what is between `<` and `>`, or the whole of it.
fn address_of(uid: &str) -> Option<String> {
    let a = match (uid.rfind('<'), uid.rfind('>')) {
        (Some(s), Some(e)) if e > s => &uid[s + 1..e],
        _ => uid,
    };
    let a = a.trim().to_lowercase();
    timestack_core::contact::is_address(&a).then_some(a)
}

/// What a public key says about itself.
#[must_use]
pub fn info(cert: &SignedPublicKey) -> KeyInfo {
    let users: Vec<String> = cert.details.users.iter().map(|u| String::from_utf8_lossy(u.id.id()).into_owned()).collect();
    let addresses = users.iter().filter_map(|u| address_of(u)).collect();
    KeyInfo { fingerprint: fingerprint(&cert.primary_key), users, addresses }
}

/// Reads an armored public key and checks it: its own signatures hold, it
/// is not revoked, and it has a key to encrypt to.
///
/// # Errors
/// [`PgpError::Key`] naming what is wrong.
pub fn public_key(armored: &str) -> Result<SignedPublicKey> {
    if armored.len() > MAX_KEY {
        return Err(PgpError::Key("The key is larger than 64 KB.".into()));
    }
    let (cert, _) =
        SignedPublicKey::from_string(armored.trim()).map_err(|_| PgpError::Key("This is not an OpenPGP public key.".into()))?;
    checked(cert)
}

fn checked(cert: SignedPublicKey) -> Result<SignedPublicKey> {
    cert.verify_bindings().map_err(|_| PgpError::Key("The key's own signatures do not hold.".into()))?;
    if !cert.details.revocation_signatures.is_empty() {
        return Err(PgpError::Key("The key was revoked by its owner.".into()));
    }
    if !can_encrypt(&cert) {
        return Err(PgpError::Key("The key has no part that encrypts.".into()));
    }
    Ok(cert)
}

/// The armored form of a public key.
///
/// # Errors
/// When it cannot be written.
pub fn armor_public(cert: &SignedPublicKey) -> Result<String> {
    cert.to_armored_string(ArmorOptions::default()).map_err(crypto)
}

fn can_encrypt(cert: &SignedPublicKey) -> bool {
    cert.public_subkeys.iter().any(sub_encrypts) || encrypts_to(cert.primary_key.algorithm())
}

/// Whether TimeStack encrypts to keys of this kind: any that encrypts but X448.
fn encrypts_to(alg: ::pgp::crypto::public_key::PublicKeyAlgorithm) -> bool {
    alg.can_encrypt() && alg != ::pgp::crypto::public_key::PublicKeyAlgorithm::X448
}

/// Whether a key part uses Ed25519 or Curve25519, the only kinds whose private
/// half TimeStack uses. RSA, Curve448 and NIST-curve private-key arithmetic has
/// known timing side channels in the libraries rPGP 0.21 is built on (`rsa` 0.9,
/// RUSTSEC-2023-0071; `crypto-bigint` 0.5 through `cx448` and `elliptic-curve`,
/// RUSTSEC-2026-0387), so those keys are refused as your own, and X448 is not
/// encrypted to.
fn modern(k: &impl KeyDetails) -> bool {
    matches!(
        k.public_params(),
        PublicParams::EdDSALegacy(_)
            | PublicParams::Ed25519(_)
            | PublicParams::X25519(_)
            | PublicParams::ECDH(EcdhPublicParams::Curve25519Legacy { .. })
    )
}

/// Whether a private key is one TimeStack uses: every part [`modern`].
fn modern_secret(key: &SignedSecretKey) -> bool {
    modern(&key.primary_key) && key.secret_subkeys.iter().all(|s| modern(&s.key))
}

const NOT_MODERN: &str = "TimeStack uses Ed25519 and Curve25519 keys, and this key is RSA, Curve448 or a NIST curve. Make a key here, or one with gpg --quick-gen-key <address> future-default.";

fn sub_encrypts(s: &SignedPublicSubKey) -> bool {
    encrypts_to(s.key.algorithm())
        && s.signatures.iter().any(|sig| {
            let f = sig.key_flags();
            f.encrypt_comms() || f.encrypt_storage()
        })
}

/// The ciphers a key made here asks senders to use.
const SYMMETRIC: [SymmetricKeyAlgorithm; 2] = [SymmetricKeyAlgorithm::AES256, SymmetricKeyAlgorithm::AES128];
/// The hashes a key made here asks signers to use. Without the list, other
/// programs fall back to SHA-1 when they sign an email to you, and such a
/// signature with Ed25519 is refused as too weak.
const HASHES: [HashAlgorithm; 2] = [HashAlgorithm::Sha512, HashAlgorithm::Sha256];
/// The compression a key made here takes.
const COMPRESSION: [CompressionAlgorithm; 2] = [CompressionAlgorithm::ZLIB, CompressionAlgorithm::Uncompressed];

/// Makes a new key for an address: Ed25519 to sign and certify, Curve25519
/// to encrypt (the kind GnuPG 2.2 and later, Thunderbird and Proton read).
///
/// # Errors
/// When the address is not one, or making the key fails.
pub fn generate(name: &str, address: &str) -> Result<SignedSecretKey> {
    let address = address.trim().to_lowercase();
    if !timestack_core::contact::is_address(&address) {
        return Err(PgpError::Key(format!("{address} is not an email address.")));
    }
    let name: String = name.chars().filter(|c| !c.is_control() && !"<>\"".contains(*c)).collect();
    let uid = if name.trim().is_empty() { format!("<{address}>") } else { format!("{} <{address}>", name.trim()) };
    let mut enc = SubkeyParamsBuilder::default();
    enc.key_type(KeyType::ECDH(ECCCurve::Curve25519Legacy))
        .can_sign(false)
        .can_encrypt(EncryptionCaps::All)
        .can_authenticate(false);
    let mut params = SecretKeyParamsBuilder::default();
    params
        .key_type(KeyType::Ed25519Legacy)
        .can_certify(true)
        .can_sign(true)
        .can_encrypt(EncryptionCaps::None)
        .primary_user_id(uid)
        .preferred_symmetric_algorithms(SYMMETRIC.into_iter().collect())
        .preferred_hash_algorithms(HASHES.into_iter().collect())
        .preferred_compression_algorithms(COMPRESSION.into_iter().collect())
        .subkeys(vec![enc.build().map_err(crypto)?]);
    params.build().map_err(crypto)?.generate(thread_rng()).map_err(crypto)
}

/// Whether a key says which hashes it takes, on one of its user IDs.
#[must_use]
pub fn states_hashes(key: &SignedSecretKey) -> bool {
    key.details.users.iter().any(|u| u.signatures.iter().any(|s| !s.preferred_hash_algs().is_empty()))
}

/// Signs the user IDs of a key that states no preferences again, now with
/// them: keys made by earlier versions of TimeStack had none, so GnuPG signed
/// emails to them with SHA-1. The fingerprint stays the same. Returns
/// whether the key changed.
///
/// # Errors
/// When signing fails.
pub fn add_preferences(key: &mut SignedSecretKey) -> Result<bool> {
    if states_hashes(key) || key.details.users.is_empty() {
        return Ok(false);
    }
    let old = key.details.users.iter().flat_map(|u| &u.signatures).find(|s| s.key_flags().certify() || s.key_flags().sign());
    let mut flags = KeyFlags::default();
    flags.set_certify(true);
    flags.set_sign(old.is_none_or(|s| s.key_flags().sign()));
    let mut features = Features::default();
    features.set_seipd_v1(true);
    let ids: Vec<UserId> = key.details.users.iter().map(|u| u.id.clone()).collect();
    let (first, rest) = ids.split_first().ok_or_else(|| PgpError::Key("The key has no user ID.".into()))?;
    let signed = ::pgp::composed::KeyDetails::new(
        Some(first.clone()),
        rest.to_vec(),
        Vec::new(),
        flags,
        features,
        SYMMETRIC.into_iter().collect(),
        HASHES.into_iter().collect(),
        COMPRESSION.into_iter().collect(),
        Default::default(),
    )
    .sign(thread_rng(), &key.primary_key, key.primary_key.public_key(), &Password::empty())
    .map_err(crypto)?;
    key.details.users = signed.users;
    key.verify_bindings().map_err(crypto)?;
    Ok(true)
}

/// Reads an armored private key, unlocking it with `passphrase` when it is
/// protected, and checks it as [`public_key`] does.
///
/// # Errors
/// [`PgpError::Key`] when it is not a private key, the passphrase is wrong,
/// or the key is not usable.
pub fn secret_key(armored: &str, passphrase: &str) -> Result<SignedSecretKey> {
    if armored.len() > MAX_KEY {
        return Err(PgpError::Key("The key is larger than 64 KB.".into()));
    }
    let (mut key, _) =
        SignedSecretKey::from_string(armored.trim()).map_err(|_| PgpError::Key("This is not an OpenPGP private key.".into()))?;
    let pw = Password::from(passphrase);
    let wrong = |_| PgpError::Key("The passphrase does not unlock this key.".into());
    key.primary_key.remove_password(&pw).map_err(wrong)?;
    for sub in &mut key.secret_subkeys {
        sub.key.remove_password(&pw).map_err(wrong)?;
    }
    key.verify_bindings().map_err(|_| PgpError::Key("The key's own signatures do not hold.".into()))?;
    if !modern_secret(&key) {
        return Err(PgpError::Key(NOT_MODERN.into()));
    }
    checked(key.to_public_key())?;
    Ok(key)
}

/// The armored private key, locked with `passphrase` when one is given
/// (for a copy kept elsewhere).
///
/// # Errors
/// When locking or writing fails.
pub fn armor_secret(key: &SignedSecretKey, passphrase: &str) -> Result<String> {
    let mut k = key.clone();
    if !passphrase.is_empty() {
        let pw = Password::from(passphrase);
        k.primary_key.set_password(thread_rng(), &pw).map_err(crypto)?;
        for sub in &mut k.secret_subkeys {
            sub.key.set_password(thread_rng(), &pw).map_err(crypto)?;
        }
    }
    k.to_armored_string(ArmorOptions::default()).map_err(crypto)
}

/// The private key's binary form, for sealing.
///
/// # Errors
/// When it cannot be written.
pub fn secret_bytes(key: &SignedSecretKey) -> Result<Vec<u8>> {
    key.to_bytes().map_err(crypto)
}

/// A private key from its binary form.
///
/// # Errors
/// When the bytes are not a private key.
pub fn secret_from_bytes(bytes: &[u8]) -> Result<SignedSecretKey> {
    let key = SignedSecretKey::from_bytes(bytes).map_err(|_| PgpError::Key("The stored private key cannot be read.".into()))?;
    if !modern_secret(&key) {
        return Err(PgpError::Key(NOT_MODERN.into()));
    }
    Ok(key)
}

/// The key that signs: a signing subkey, else the primary key.
fn signer(key: &SignedSecretKey) -> &dyn SigningKey {
    key.secret_subkeys
        .iter()
        .rev()
        .find(|s| s.signatures.iter().any(|sig| sig.key_flags().sign()))
        .map_or(&key.primary_key as &dyn SigningKey, |s| &s.key as &dyn SigningKey)
}

/// Encrypts `data` to every key in `to` (with integrity protection), signed
/// inside with `sign` when given. Returns the armored message.
///
/// # Errors
/// When a key has no part that encrypts, or encrypting fails.
pub fn encrypt(data: &[u8], to: &[SignedPublicKey], sign: Option<&SignedSecretKey>) -> Result<String> {
    let mut rng = thread_rng();
    let mut b = MessageBuilder::from_bytes("", data.to_vec()).seipd_v1(&mut rng, SymmetricKeyAlgorithm::AES256);
    for cert in to {
        match cert.public_subkeys.iter().rev().find(|s| sub_encrypts(s)) {
            Some(s) => {
                b.encrypt_to_key(&mut rng, s).map_err(crypto)?;
            }
            None if encrypts_to(cert.primary_key.algorithm()) => {
                b.encrypt_to_key(&mut rng, &cert.primary_key).map_err(crypto)?;
            }
            None => {
                return Err(PgpError::Key(format!("The key {} has no part that encrypts.", fingerprint(&cert.primary_key))));
            }
        }
    }
    if let Some(k) = sign {
        b.sign(signer(k), Password::empty(), HashAlgorithm::Sha256);
    }
    b.to_armored_string(&mut rng, ArmorOptions::default()).map_err(crypto)
}

/// A detached signature over `data`, armored.
///
/// # Errors
/// When signing fails.
pub fn sign_detached(data: &[u8], key: &SignedSecretKey) -> Result<String> {
    let signing = Box::new(signer(key));
    let sig = DetachedSignature::sign_binary_data(thread_rng(), &signing, &Password::empty(), HashAlgorithm::Sha256, data)
        .map_err(crypto)?;
    sig.to_armored_string(ArmorOptions::default()).map_err(crypto)
}

fn verify_with(senders: &[SignedPublicKey], check: impl Fn(&dyn VerifyingKey) -> bool) -> Signature {
    if senders.is_empty() {
        return Signature::Unknown;
    }
    for cert in senders {
        if check(&cert.primary_key) || cert.public_subkeys.iter().any(|s| check(s)) {
            return Signature::Verified { fingerprint: fingerprint(&cert.primary_key) };
        }
    }
    Signature::Bad
}

/// Checks a detached signature over `data` against the sender's keys.
#[must_use]
pub fn verify_detached(data: &[u8], armored_sig: &str, senders: &[SignedPublicKey]) -> Signature {
    let Ok((sig, _)) = DetachedSignature::from_string(armored_sig.trim()) else { return Signature::Bad };
    if senders.is_empty() {
        return Signature::Unknown;
    }
    for cert in senders {
        if sig.verify(&cert.primary_key, data).is_ok() || cert.public_subkeys.iter().any(|s| sig.verify(s, data).is_ok()) {
            return Signature::Verified { fingerprint: fingerprint(&cert.primary_key) };
        }
    }
    Signature::Bad
}

/// Decrypts an armored message with your keys, and checks a signature
/// inside against the sender's keys.
///
/// # Errors
/// [`PgpError::Crypto`] when none of the keys opens it, or it has no
/// integrity protection.
pub fn decrypt(armored: &str, keys: &[SignedSecretKey], senders: &[SignedPublicKey]) -> Result<(Vec<u8>, Signature)> {
    let (msg, _) =
        Message::from_string(armored.trim()).map_err(|_| PgpError::Format("The encrypted part cannot be read.".into()))?;
    let pw = Password::empty();
    let ring: Vec<&SignedSecretKey> = keys.iter().collect();
    let mut msg = msg
        .decrypt_with_keys(vec![&pw; ring.len()], ring)
        .map_err(|_| PgpError::Crypto("None of your keys opens this email.".into()))?;
    if msg.is_compressed() {
        msg = msg.decompress().map_err(crypto)?;
    }
    // Read with a limit: a small compressed message must not fill the memory when opened.
    let mut data = Vec::new();
    std::io::Read::read_to_end(&mut std::io::Read::take(&mut msg, MAX_PLAIN + 1), &mut data).map_err(crypto)?;
    if u64::try_from(data.len()).unwrap_or(u64::MAX) > MAX_PLAIN {
        return Err(PgpError::Format("The encrypted email is larger than 100 MB once opened.".into()));
    }
    let sig = if msg.is_signed() { verify_with(senders, |k| msg.verify(k).is_ok()) } else { Signature::None };
    Ok((data, sig))
}

// ------------------------------------------------------------ MIME

/// The header block and the body of a raw message.
fn split(raw: &[u8]) -> (&[u8], &[u8]) {
    if let Some(i) = find(raw, b"\r\n\r\n") {
        return (&raw[..i + 2], &raw[i + 4..]);
    }
    if let Some(i) = find(raw, b"\n\n") {
        return (&raw[..i + 1], &raw[i + 2..]);
    }
    (raw, &[])
}

/// Logical header fields: each with its folded lines, as written.
fn fields(head: &[u8]) -> Vec<String> {
    let text = String::from_utf8_lossy(head);
    let mut out: Vec<String> = Vec::new();
    for line in text.split_inclusive('\n') {
        if line.starts_with([' ', '\t']) {
            if let Some(last) = out.last_mut() {
                last.push_str(line);
            }
        } else if !line.trim().is_empty() {
            out.push(line.to_owned());
        }
    }
    out
}

fn name_of(field: &str) -> String {
    field.split(':').next().unwrap_or_default().trim().to_ascii_lowercase()
}

fn value_of(field: &str) -> String {
    field.split_once(':').map(|(_, v)| v.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_default()
}

/// A parameter of a Content-Type value.
fn param(content_type: &str, name: &str) -> Option<String> {
    content_type.split(';').skip(1).find_map(|p| {
        let (k, v) = p.split_once('=')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim().trim_matches('"').to_owned())
    })
}

/// A Content-Type's media type, lower case.
fn media(content_type: &str) -> String {
    content_type.split(';').next().unwrap_or_default().trim().to_ascii_lowercase()
}

fn header(raw: &[u8], name: &str) -> Option<String> {
    fields(split(raw).0).into_iter().find(|f| name_of(f) == name).map(|f| value_of(&f))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || hay.len() < needle.len() {
        return None;
    }
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The parts of a multipart body, exactly as written between the boundaries
/// (the line break before a boundary belongs to the boundary).
fn parts<'a>(body: &'a [u8], boundary: &str) -> Vec<&'a [u8]> {
    let open = format!("--{boundary}");
    let mut starts: Vec<(usize, usize)> = Vec::new();
    let mut i = 0;
    while let Some(off) = find(&body[i..], open.as_bytes()) {
        let at = i + off;
        let end = at + open.len();
        if at == 0 || body[at - 1] == b'\n' {
            starts.push((at, end));
        }
        i = end;
    }
    let mut out = Vec::new();
    for w in starts.windows(2) {
        let (_, after) = w[0];
        let (next, _) = w[1];
        // The rest of the boundary line.
        let Some(nl) = find(&body[after..next], b"\n") else { continue };
        let from = after + nl + 1;
        let mut to = next;
        if to > from && body[to - 1] == b'\n' {
            to -= 1;
            if to > from && body[to - 1] == b'\r' {
                to -= 1;
            }
        }
        if to >= from {
            out.push(&body[from..to]);
        }
    }
    out
}

/// How a raw email is protected: a whole-body PGP/MIME encryption or
/// signature, or an inline encrypted text.
#[must_use]
pub fn protection(raw: &[u8]) -> Protection {
    let ct = header(raw, "content-type").unwrap_or_default();
    let protocol = |p: &str| param(&ct, "protocol").is_some_and(|x| x.eq_ignore_ascii_case(p));
    match media(&ct).as_str() {
        "multipart/encrypted" if protocol("application/pgp-encrypted") => Protection::Encrypted,
        "multipart/signed" if protocol("application/pgp-signature") => Protection::Signed,
        "text/plain" | "" if encrypted_payload(raw).is_some() => Protection::Encrypted,
        _ => Protection::Plain,
    }
}

/// The armored encrypted message of an email whose whole body is encrypted:
/// the second part of `multipart/encrypted`, or a plain text body that is one
/// PGP message and nothing else. `None` for anything else.
#[must_use]
pub fn encrypted_payload(raw: &[u8]) -> Option<String> {
    let ct = header(raw, "content-type").unwrap_or_default();
    let (_, body) = split(raw);
    let m = media(&ct);
    if m == "multipart/encrypted" {
        let b = param(&ct, "boundary")?;
        let ps = parts(body, &b);
        let (h, inner) = split(ps.get(1)?);
        let enc = fields(h).into_iter().find(|f| name_of(f) == "content-transfer-encoding").map(|f| value_of(&f));
        let text = if enc.is_some_and(|e| e.eq_ignore_ascii_case("base64")) {
            let packed: String = String::from_utf8_lossy(inner).split_whitespace().collect();
            String::from_utf8(crate::b64::decode(&packed)?).ok()?
        } else {
            String::from_utf8_lossy(inner).into_owned()
        };
        return text.contains("-----BEGIN PGP MESSAGE-----").then_some(text);
    }
    if m != "text/plain" && !m.is_empty() {
        return None;
    }
    let text = String::from_utf8_lossy(body);
    let t = text.trim();
    // Inline: the whole text is one message, nothing before or after it.
    (t.starts_with("-----BEGIN PGP MESSAGE-----") && t.ends_with("-----END PGP MESSAGE-----")).then(|| t.to_owned())
}

/// The signed part and the armored signature of a `multipart/signed` email.
#[must_use]
pub fn signed_parts(raw: &[u8]) -> Option<(Vec<u8>, String)> {
    let ct = header(raw, "content-type")?;
    if media(&ct) != "multipart/signed" {
        return None;
    }
    let b = param(&ct, "boundary")?;
    let (_, body) = split(raw);
    let ps = parts(body, &b);
    let signed = ps.first()?;
    let (_, sig) = split(ps.get(1)?);
    Some((signed.to_vec(), String::from_utf8_lossy(sig).into_owned()))
}

/// The subject inside an encrypted email (protected headers), when it has one.
#[must_use]
pub fn inner_subject(inner: &[u8]) -> Option<String> {
    header(inner, "subject").filter(|s| !s.is_empty())
}

/// How to protect an email.
pub enum Protect<'a> {
    /// Signed only: anyone can read it, and anyone with your public key can check it is yours.
    Sign(&'a SignedSecretKey),
    /// Encrypted to every key, signed inside when a key is given.
    Encrypt {
        /// The recipients' keys and your own (so Sent can be read).
        to: &'a [SignedPublicKey],
        /// Your key, to sign inside.
        sign: Option<&'a SignedSecretKey>,
        /// Put "..." as the outer subject and the real one inside.
        hide_subject: bool,
    },
}

fn eol(s: &str) -> String {
    if s.ends_with('\n') { s.to_owned() } else { format!("{s}\r\n") }
}

/// Rewrites a raw email as PGP/MIME: its content (and, when encrypting with
/// the subject hidden, its subject) moves into a signed or encrypted part;
/// the other headers stay outside. `boundary` must not occur in the email.
///
/// # Errors
/// When signing or encrypting fails.
pub fn protect(raw: &[u8], how: &Protect<'_>, boundary: &str) -> Result<Vec<u8>> {
    let (head, body) = split(raw);
    let mut outer: Vec<String> = Vec::new();
    let mut content: Vec<String> = Vec::new();
    let mut subject: Option<String> = None;
    for f in fields(head) {
        match name_of(&f).as_str() {
            "content-type" | "content-transfer-encoding" => content.push(f),
            "mime-version" => {}
            "subject" => {
                subject = Some(f.clone());
                outer.push(f);
            }
            _ => outer.push(f),
        }
    }
    let with_body = |head: &str| {
        let mut inner = head.as_bytes().to_vec();
        inner.extend_from_slice(b"\r\n");
        inner.extend_from_slice(body);
        inner
    };
    let mut out = String::new();
    match how {
        Protect::Sign(key) => {
            let inner = with_body(&content.iter().map(|c| eol(c)).collect::<String>());
            let sig = sign_detached(&inner, key)?;
            for f in &outer {
                out.push_str(&eol(f));
            }
            out.push_str(&format!(
                "MIME-Version: 1.0\r\nContent-Type: multipart/signed; micalg=pgp-sha256;\r\n protocol=\"application/pgp-signature\"; boundary=\"{boundary}\"\r\n\r\n"
            ));
            out.push_str("This is an OpenPGP/MIME signed message (RFC 4880 and 3156).\r\n");
            out.push_str(&format!("--{boundary}\r\n"));
            let mut bytes = out.into_bytes();
            bytes.extend_from_slice(&inner);
            bytes.extend_from_slice(
                format!(
                    "\r\n--{boundary}\r\nContent-Type: application/pgp-signature; name=\"signature.asc\"\r\nContent-Description: OpenPGP digital signature\r\nContent-Disposition: attachment; filename=\"signature.asc\"\r\n\r\n{sig}\r\n--{boundary}--\r\n"
                )
                .as_bytes(),
            );
            Ok(bytes)
        }
        Protect::Encrypt { to, sign, hide_subject } => {
            let hide = *hide_subject && subject.is_some();
            let mut inner_head = String::new();
            for c in &content {
                if hide && name_of(c) == "content-type" {
                    inner_head.push_str(&format!("{}; protected-headers=\"v1\"\r\n", c.trim_end()));
                } else {
                    inner_head.push_str(&eol(c));
                }
            }
            if hide && let Some(s) = &subject {
                inner_head.push_str(&eol(s));
            }
            let armored = encrypt(&with_body(&inner_head), to, *sign)?;
            for f in &outer {
                if hide && name_of(f) == "subject" {
                    out.push_str("Subject: ...\r\n");
                } else {
                    out.push_str(&eol(f));
                }
            }
            out.push_str(&format!(
                "MIME-Version: 1.0\r\nContent-Type: multipart/encrypted;\r\n protocol=\"application/pgp-encrypted\"; boundary=\"{boundary}\"\r\n\r\n"
            ));
            out.push_str("This is an OpenPGP/MIME encrypted message (RFC 4880 and 3156).\r\n");
            out.push_str(&format!(
                "--{boundary}\r\nContent-Type: application/pgp-encrypted\r\nContent-Description: PGP/MIME version identification\r\n\r\nVersion: 1\r\n\r\n"
            ));
            out.push_str(&format!(
                "--{boundary}\r\nContent-Type: application/octet-stream; name=\"encrypted.asc\"\r\nContent-Description: OpenPGP encrypted message\r\nContent-Disposition: inline; filename=\"encrypted.asc\"\r\n\r\n{armored}\r\n--{boundary}--\r\n"
            ));
            Ok(out.into_bytes())
        }
    }
}

// ------------------------------------------------------------ Autocrypt

/// The value of an Autocrypt header for your key: the address and the
/// public key, folded to fit mail lines.
///
/// # Errors
/// When the key cannot be written.
pub fn autocrypt_value(address: &str, cert: &SignedPublicKey) -> Result<String> {
    let data = crate::b64::encode(&cert.to_bytes().map_err(crypto)?);
    let lines: Vec<String> = data.as_bytes().chunks(72).map(|c| String::from_utf8_lossy(c).into_owned()).collect();
    Ok(format!("addr={address}; prefer-encrypt=mutual; keydata=\r\n {}", lines.join("\r\n ")))
}

/// Adds a header at the top of a raw email.
#[must_use]
pub fn add_header(raw: &[u8], name: &str, value: &str) -> Vec<u8> {
    let mut out = format!("{name}: {value}\r\n").into_bytes();
    out.extend_from_slice(raw);
    out
}

/// The public key of an Autocrypt header, when the header is for the
/// sender's address and the key holds and names that address; armored.
#[must_use]
pub fn read_autocrypt(raw: &[u8], from: &str) -> Option<String> {
    let value = header(raw, "autocrypt")?;
    let from = from.trim().to_lowercase();
    let mut addr = None;
    let mut keydata = None;
    for attr in value.split(';') {
        let (k, v) = attr.split_once('=')?;
        match k.trim() {
            "addr" => addr = Some(v.trim().to_lowercase()),
            "keydata" => keydata = Some(v.split_whitespace().collect::<String>()),
            "prefer-encrypt" => {}
            // Unknown attributes that do not start with `_` make the header one to ignore.
            k if !k.starts_with('_') => return None,
            _ => {}
        }
    }
    if addr.as_deref() != Some(from.as_str()) {
        return None;
    }
    let bytes = crate::b64::decode(&keydata?)?;
    if bytes.len() > MAX_AUTOCRYPT {
        return None;
    }
    let cert = checked(SignedPublicKey::from_bytes(&bytes[..]).ok()?).ok()?;
    if !info(&cert).addresses.contains(&from) {
        return None;
    }
    armor_public(&cert).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RAW: &[u8] = b"From: Ana <ana@example.com>\r\nTo: bo@example.com\r\nSubject: Plans\r\nMessage-ID: <m1@example.com>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: 7bit\r\n\r\nMeet at ten.\r\n";

    #[test]
    fn keys_encrypt_sign_and_decrypt() {
        let ana = generate("Ana", "ana@example.com").unwrap();
        let bo = generate("Bo <x>", "bo@example.com").unwrap();
        let bo_pub = public_key(&armor_public(&bo.to_public_key()).unwrap()).unwrap();
        assert_eq!(info(&bo_pub).addresses, vec!["bo@example.com".to_owned()], "address from the user ID");
        assert_eq!(info(&bo_pub).users, vec!["Bo x <bo@example.com>".to_owned()], "brackets dropped from the name");

        // Encrypted, signed inside, subject hidden.
        let to = [bo_pub.clone(), ana.to_public_key()];
        let sealed = protect(RAW, &Protect::Encrypt { to: &to, sign: Some(&ana), hide_subject: true }, "b0und").unwrap();
        let text = String::from_utf8_lossy(&sealed);
        assert!(text.contains("Subject: ...\r\n"), "outer subject hidden");
        assert!(!text.contains("Plans") && !text.contains("Meet at ten"), "nothing readable outside");
        assert_eq!(protection(&sealed), Protection::Encrypted, "seen as encrypted");
        let payload = encrypted_payload(&sealed).unwrap();
        let (inner, sig) = decrypt(&payload, std::slice::from_ref(&bo), &[ana.to_public_key()]).unwrap();
        assert!(matches!(sig, Signature::Verified { .. }), "signed by Ana: {sig:?}");
        assert_eq!(inner_subject(&inner).as_deref(), Some("Plans"), "protected subject");
        assert!(String::from_utf8_lossy(&inner).contains("Meet at ten."), "body inside");
        let (_, unknown) = decrypt(&payload, std::slice::from_ref(&bo), &[]).unwrap();
        assert_eq!(unknown, Signature::Unknown, "no key to check");
        assert!(decrypt(&payload, &[generate("", "eve@example.com").unwrap()], &[]).is_err(), "other keys cannot open it");

        // Signed only.
        let signed = protect(RAW, &Protect::Sign(&ana), "s1gn").unwrap();
        assert_eq!(protection(&signed), Protection::Signed, "seen as signed");
        let (part, sig) = signed_parts(&signed).unwrap();
        assert!(matches!(verify_detached(&part, &sig, &[ana.to_public_key()]), Signature::Verified { .. }), "verified");
        assert_eq!(verify_detached(&part, &sig, &[bo_pub]), Signature::Bad, "not Bo's");
        let mut changed = part.clone();
        changed.extend_from_slice(b"!");
        assert_eq!(verify_detached(&changed, &sig, &[ana.to_public_key()]), Signature::Bad, "changed content");
    }

    #[test]
    fn only_ed25519_and_curve25519_private_keys() {
        assert!(modern_secret(&generate("Ana", "ana@example.com").unwrap()), "keys made here");
        let mut sub = SubkeyParamsBuilder::default();
        sub.key_type(KeyType::Rsa(2048)).can_sign(false).can_encrypt(EncryptionCaps::All).can_authenticate(false);
        let mut params = SecretKeyParamsBuilder::default();
        params
            .key_type(KeyType::Rsa(2048))
            .can_certify(true)
            .can_sign(true)
            .can_encrypt(EncryptionCaps::None)
            .primary_user_id("<rsa@example.com>".into())
            .subkeys(vec![sub.build().unwrap()]);
        let rsa = params.build().unwrap().generate(thread_rng()).unwrap();
        assert!(!modern_secret(&rsa), "RSA is refused");
        let refused = secret_key(&armor_secret(&rsa, "").unwrap(), "").map(|_| ()).unwrap_err();
        assert!(refused.to_string().contains("Ed25519"), "says why: {refused}");
        assert!(secret_from_bytes(&secret_bytes(&rsa).unwrap()).is_err(), "not used from storage either");
        // Encrypting to someone's RSA public key needs no private-key arithmetic and still works.
        let to = [rsa.to_public_key()];
        assert!(encrypt(b"hi", &to, None).is_ok(), "encrypt to an RSA key");
    }

    #[test]
    fn secret_keys_lock_and_unlock() {
        let k = generate("Ana", "ana@example.com").unwrap();
        let locked = armor_secret(&k, "correct horse").unwrap();
        assert!(secret_key(&locked, "wrong").is_err(), "wrong passphrase");
        let back = secret_key(&locked, "correct horse").unwrap();
        assert_eq!(fingerprint(&back.primary_key), fingerprint(&k.primary_key), "same key");
        let again = secret_from_bytes(&secret_bytes(&back).unwrap()).unwrap();
        assert_eq!(fingerprint(&again.primary_key), fingerprint(&k.primary_key), "binary round trip");
        assert!(public_key("hello").is_err(), "not a key");
    }

    /// A key as earlier versions of TimeStack made them: no preferences.
    fn key_without_preferences(address: &str) -> SignedSecretKey {
        let mut enc = SubkeyParamsBuilder::default();
        enc.key_type(KeyType::ECDH(ECCCurve::Curve25519Legacy))
            .can_sign(false)
            .can_encrypt(EncryptionCaps::All)
            .can_authenticate(false);
        let mut params = SecretKeyParamsBuilder::default();
        params
            .key_type(KeyType::Ed25519Legacy)
            .can_certify(true)
            .can_sign(true)
            .can_encrypt(EncryptionCaps::None)
            .primary_user_id(format!("Old <{address}>"))
            .subkeys(vec![enc.build().unwrap()]);
        params.build().unwrap().generate(thread_rng()).unwrap()
    }

    #[test]
    fn keys_state_their_preferences() {
        let k = generate("Ana", "ana@example.com").unwrap();
        assert!(states_hashes(&k), "new keys state hashes");
        let sig = &k.details.users[0].signatures[0];
        assert_eq!(sig.preferred_hash_algs(), HASHES, "SHA-512 and SHA-256");
        let mut old = key_without_preferences("old@example.com");
        assert!(!states_hashes(&old), "an old key states none");
        let fp = fingerprint(&old.primary_key);
        assert!(add_preferences(&mut old).unwrap(), "signed again");
        assert!(states_hashes(&old), "now it does");
        assert!(!add_preferences(&mut old).unwrap(), "only once");
        assert_eq!(fingerprint(&old.primary_key), fp, "same key");
        let back = public_key(&armor_public(&old.to_public_key()).unwrap()).unwrap();
        assert_eq!(info(&back).addresses, ["old@example.com"], "the public key still reads");
        assert!(old.details.users[0].signatures[0].key_flags().sign(), "still signs");
        let sealed = encrypt(b"hi", &[back], Some(&old)).unwrap();
        let (plain, sig) = decrypt(&sealed, std::slice::from_ref(&old), &[old.to_public_key()]).unwrap();
        assert_eq!((plain.as_slice(), matches!(sig, Signature::Verified { .. })), (&b"hi"[..], true), "still works");
    }

    #[test]
    fn autocrypt_headers_carry_keys() {
        let k = generate("Ana", "ana@example.com").unwrap();
        let v = autocrypt_value("ana@example.com", &k.to_public_key()).unwrap();
        let raw = add_header(RAW, "Autocrypt", &v);
        assert!(read_autocrypt(&raw, "ana@example.com").is_some(), "read back");
        assert!(read_autocrypt(&raw, "eve@example.com").is_none(), "only for the sender");
        assert!(read_autocrypt(RAW, "ana@example.com").is_none(), "none");
    }

    /// GnuPG, in a home of its own that is removed afterwards.
    struct Gpg(std::path::PathBuf);

    impl Gpg {
        fn new() -> Option<Self> {
            std::process::Command::new("gpg").arg("--version").output().ok()?.status.success().then_some(())?;
            // Short: the agent's socket path has a length limit.
            let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.subsec_nanos();
            let home = std::env::temp_dir().join(format!("tsg{}{nanos}", std::process::id()));
            std::fs::create_dir_all(&home).ok()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                std::fs::set_permissions(&home, std::fs::Permissions::from_mode(0o700)).ok()?;
            }
            Some(Self(home))
        }

        /// Runs gpg with `input` on stdin; its stdout, and stderr with the status lines.
        fn run(&self, args: &[&str], input: &[u8]) -> (Vec<u8>, String) {
            use std::io::Write as _;
            let mut child = std::process::Command::new("gpg")
                .env("GNUPGHOME", &self.0)
                .args([
                    "--batch",
                    "--yes",
                    "--pinentry-mode",
                    "loopback",
                    "--passphrase",
                    "",
                    "--status-fd",
                    "2",
                    "--trust-model",
                    "always",
                ])
                .args(args)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            child.stdin.take().unwrap().write_all(input).unwrap();
            let out = child.wait_with_output().unwrap();
            (out.stdout, String::from_utf8_lossy(&out.stderr).into_owned())
        }
    }

    impl Drop for Gpg {
        fn drop(&mut self) {
            let _ = std::process::Command::new("gpgconf").env("GNUPGHOME", &self.0).args(["--kill", "all"]).output();
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn works_with_gnupg_both_ways() {
        let Some(gpg) = Gpg::new() else {
            eprintln!("gpg is not installed: the GnuPG check did not run");
            return;
        };
        // GnuPG's own key, as its future-default makes it: Ed25519 to sign, Curve25519 to encrypt.
        let (_, log) = gpg.run(&["--quick-gen-key", "Gia <gia@example.com>", "future-default", "default", "never"], b"");
        assert!(log.contains("KEY_CREATED"), "gpg made a key: {log}");
        let (gia_pub, _) = gpg.run(&["--armor", "--export", "gia@example.com"], b"");
        let (gia_sec, _) = gpg.run(&["--armor", "--export-secret-keys", "gia@example.com"], b"");
        let gia_pub = public_key(&String::from_utf8(gia_pub).unwrap()).unwrap();
        assert_eq!(info(&gia_pub).addresses, ["gia@example.com"], "GnuPG's public key read");
        let gia = secret_key(&String::from_utf8(gia_sec).unwrap(), "").unwrap();

        // TimeStack's key, given to GnuPG.
        let ana = generate("Ana", "ana@example.com").unwrap();
        let (_, log) = gpg.run(&["--import"], armor_public(&ana.to_public_key()).unwrap().as_bytes());
        assert!(log.contains("IMPORT_OK"), "GnuPG took TimeStack's key: {log}");

        // TimeStack to GnuPG: encrypted to Gia, signed by Ana.
        let sealed = encrypt(b"Meet at ten.", std::slice::from_ref(&gia_pub), Some(&ana)).unwrap();
        let (plain, log) = gpg.run(&["--decrypt"], sealed.as_bytes());
        assert_eq!(plain, b"Meet at ten.", "GnuPG opened it: {log}");
        assert!(log.contains("GOODSIG"), "GnuPG checked Ana's signature: {log}");
        let sig = sign_detached(b"Signed text", &ana).unwrap();
        let sig_file = gpg.0.join("text.asc");
        std::fs::write(&sig_file, sig).unwrap();
        let (_, log) = gpg.run(&["--verify", sig_file.to_str().unwrap(), "-"], b"Signed text");
        assert!(log.contains("GOODSIG"), "GnuPG checked a detached signature: {log}");

        // GnuPG to TimeStack: encrypted to Ana, signed by Gia.
        let (sealed, log) = gpg.run(
            &["--armor", "--encrypt", "--sign", "--local-user", "gia@example.com", "--recipient", "ana@example.com"],
            b"See you there.",
        );
        let (plain, sig) =
            decrypt(&String::from_utf8(sealed).unwrap(), std::slice::from_ref(&ana), std::slice::from_ref(&gia_pub))
                .unwrap_or_else(|e| panic!("{e}: {log}"));
        assert_eq!(plain, b"See you there.", "TimeStack opened GnuPG's message");
        assert!(matches!(sig, Signature::Verified { .. }), "Gia's signature checked: {sig:?}");
        let (sig, _) = gpg.run(&["--armor", "--detach-sign", "--local-user", "gia@example.com"], b"Signed text");
        let sig = String::from_utf8(sig).unwrap();
        assert!(
            matches!(verify_detached(b"Signed text", &sig, std::slice::from_ref(&gia_pub)), Signature::Verified { .. }),
            "GnuPG's detached signature"
        );
        assert_eq!(verify_detached(b"Changed text", &sig, std::slice::from_ref(&gia_pub)), Signature::Bad, "changed text");
        // A key made by an earlier version, once upgraded, gets SHA-256 or better from GnuPG.
        let mut old = key_without_preferences("old@example.com");
        add_preferences(&mut old).unwrap();
        let (_, log) = gpg.run(&["--import"], armor_public(&old.to_public_key()).unwrap().as_bytes());
        assert!(log.contains("IMPORT_OK"), "GnuPG took the upgraded key: {log}");
        let (sealed, log) = gpg.run(
            &["--armor", "--encrypt", "--sign", "--local-user", "gia@example.com", "--recipient", "old@example.com"],
            b"Hello.",
        );
        let (_, sig) = decrypt(&String::from_utf8(sealed).unwrap(), std::slice::from_ref(&old), std::slice::from_ref(&gia_pub))
            .unwrap_or_else(|e| panic!("{e}: {log}"));
        assert!(matches!(sig, Signature::Verified { .. }), "signature to an upgraded key checked: {sig:?}");
        // GnuPG's private key, imported into TimeStack, opens what GnuPG encrypted to itself.
        let (sealed, _) = gpg.run(&["--armor", "--encrypt", "--recipient", "gia@example.com"], b"For Gia.");
        let (plain, _) = decrypt(&String::from_utf8(sealed).unwrap(), std::slice::from_ref(&gia), &[]).unwrap();
        assert_eq!(plain, b"For Gia.", "an imported GnuPG key decrypts");
    }

    #[test]
    fn only_whole_body_encryption_is_opened() {
        let mixed = b"Content-Type: multipart/mixed; boundary=\"x\"\r\n\r\n--x\r\nContent-Type: text/html\r\n\r\n<img src=\"https://evil.example/?\r\n--x\r\nContent-Type: text/plain\r\n\r\n-----BEGIN PGP MESSAGE-----\r\nabc\r\n-----END PGP MESSAGE-----\r\n--x--\r\n";
        assert!(encrypted_payload(mixed).is_none(), "a PGP block among other parts is not opened");
        assert_eq!(protection(mixed), Protection::Plain, "plain");
        let inline = b"Content-Type: text/plain\r\n\r\n-----BEGIN PGP MESSAGE-----\r\nabc\r\n-----END PGP MESSAGE-----\r\n";
        assert!(encrypted_payload(inline).is_some(), "inline");
        let trailing =
            b"Content-Type: text/plain\r\n\r\n-----BEGIN PGP MESSAGE-----\r\nabc\r\n-----END PGP MESSAGE-----\r\nmore text\r\n";
        assert!(encrypted_payload(trailing).is_none(), "text after the block");
    }
}
