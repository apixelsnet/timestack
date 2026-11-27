# 43 — Encrypted email (OpenPGP)

## Scope
- Your OpenPGP keys: make one for an address, add one you have, save a passphrase-locked copy, delete.
- People's keys: in Contacts, or sent along in their email (Autocrypt).
- Encrypt and sign what you send (PGP/MIME); open encrypted email and check signatures on what you get.
- The subject of encrypted email hidden as "...", with the real one inside.

## Notes
- OpenPGP, not S/MIME: no certificate authority needed, and it works with Thunderbird, Proton Mail, GnuPG and Mailvelope.
- Private keys never reach the window and are never stored readable: each is sealed (XChaCha20-Poly1305 with an Argon2 key) with a random key kept in Windows Credential Manager (`TimeStack/openpgp-seal`).
- Decrypted email is never written to the database or its search index, and never sent to AI.
- Only encryption with integrity protection is read, and only an email whose whole body is encrypted is opened: decrypted text is never joined with parts an attacker could add around it (EFAIL).

## Done when
An email encrypted to someone's key reaches them readable only with their key, an encrypted email to you opens with your key, and signatures are checked against the sender's key.

## Result (2026-11-28)
Code: `crates/timestack-mail/src/pgp.rs` (rPGP 0.21: keys, `protect`, `decrypt`, `verify_detached`, `encrypted_payload`, `signed_parts`, protected subject, Autocrypt); `Protection` and `OwnKey` in `crates/timestack-core/src/mail.rs`; `protection` and `autocrypt` in `parse.rs` (an encrypted body is not kept: no text, snippet "Encrypted email", no attachments); records of kind `ownkey` (`own_keys`, `put_own_key`, `delete_own_key`); `crates/timestack/src/secure.rs` (sealing, keys of people, `protect` and `with_autocrypt` on send, `open` and `attachment` on read); `queue` and `intake` in `crates/timestack/src/mail.rs`; `mail_body`, `mail_attachment` and commands `pgp_keys`, `pgp_create`, `pgp_import`, `pgp_export`, `pgp_delete`, `pgp_key_info`, `pgp_recipients`, `pgp_autocrypt_key` in `crates/timestack/src/commands.rs`; `ui/src/components/EncryptionKeys.svelte` (Settings › Mail › Encryption), Encrypt and Sign in `ui/src/components/Compose.svelte`, the banner and pills in `ui/src/views/Mail.svelte`, the key in `ui/src/views/Contacts.svelte`.
- **Your keys** (Settings › Mail › Encryption): Make a key for one of your addresses (Ed25519 to sign, Curve25519 to encrypt, your name from Settings › Mail › Your name); Add a key you already have (paste or open its .asc file, with its passphrase; it must be for one of your addresses and its own signatures must hold); Copy public key; Save a copy (locked with a passphrase of at least 8 characters, to Downloads as `<address> private key.asc`); Delete (asks first). One key per address; a new one replaces the one before. A key sealed on another PC (from a backup) must be added again.
- **People's keys**: the key in the person's Contacts card (checked when saved; Use the key from their email fills it in), else the key their email sent along in an Autocrypt header (kept per address, newest email wins, only when it names that address; shown as "not checked by you"). A contact's key always wins over Autocrypt.
- **Sending**: Encrypt beside Send turns on when every recipient has a key; it says whose key came only with their email. The email is encrypted to every recipient and to your own key (so Sent can be read), signed inside when you have a key; Sign alone signs it readable (multipart/signed). Your public key goes along as an Autocrypt header (Send my public key along, on at first). Hide the subject (on at first) puts "..." outside and the real subject inside (protected headers). Encrypt when everyone has a key and Sign email (both off at first) set what a new email starts with.
- **Reading**: the list shows Encrypted or Signed; an encrypted email shows its inner subject and a banner: Encrypted, or Encrypted and signed by the sender with the key's fingerprint, or signed but not checked (no key in Contacts), or the signature does not match. Without a key, it says where to add one. Attachments of encrypted email open from the decrypted content. Summarize, Draft reply, Find dates and Reply ideas are not offered on encrypted email.
- Bcc is not offered, so no hidden recipient's key can show in an encrypted email.
- Opening reads at most 100 MB of decrypted content, so a small compressed message cannot fill the memory.

Known advisories: rPGP 0.21.1, the newest release, depends on `rsa` 0.9 (RUSTSEC-2023-0071, Marvin) and `crypto-bigint` 0.5 through `cx448` (RUSTSEC-2026-0387). Both are timing side channels on secret-key arithmetic, needing an attacker who can make the key decrypt or sign on demand and time it; TimeStack uses a private key only when you open or send an email on this PC. `cargo deny` reports both and fails until they are accepted in `deny.toml` or rPGP moves to `rsa` 0.10.

Verified: Rust tests (`pgp.rs`): a key made and read back, encrypted, signed inside and decrypted by the recipient with the protected subject and nothing readable outside, an unknown signer, another key refused, signed only with a good, a wrong-key and a changed-content check, a locked copy with a wrong and a right passphrase, the binary round trip, Autocrypt only for the sender's address, and a PGP block among other parts not opened; browser e2e with the sample (`ui/e2e/contacts-tools.spec.ts`): the no-key banner, make a key, Save a copy needing 8 characters, the encrypted sample opened with its inner subject, Encrypt off for a recipient without a key and on for one with a key, the email queued encrypted with "..." as its subject.
Not verified: exchanging email with Thunderbird, Proton Mail or GnuPG, and the release exe (its build stops at `cargo deny` as above).
