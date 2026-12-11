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
Code: `crates/timestack-mail/src/pgp.rs` (rPGP 0.21: keys, `protect`, `decrypt`, `verify_detached`, `encrypted_payload`, `signed_parts`, protected subject, Autocrypt); `Protection` and `OwnKey` in `crates/timestack-core/src/mail.rs`; `protection` and `autocrypt` in `parse.rs` (an encrypted body is not kept: no text, snippet "Encrypted email", no attachments); records of kind `ownkey` (`own_keys`, `put_own_key`, `delete_own_key`); `crates/timestack/src/secure.rs` (sealing, keys of people, `protect` and `with_autocrypt` on send, `open` and `attachment` on read); `queue` and `intake` in `crates/timestack/src/mail/send.rs`, `crates/timestack/src/mail/sync.rs`; `mail_body`, `mail_attachment` and commands `pgp_keys`, `pgp_create`, `pgp_import`, `pgp_export`, `pgp_delete`, `pgp_key_info`, `pgp_recipients`, `pgp_autocrypt_key` in `crates/timestack/src/commands/contacts.rs`, `crates/timestack/src/commands/mailbox.rs`; `ui/src/components/EncryptionKeys.svelte` (Settings › Mail › Encryption), Encrypt and Sign in `ui/src/components/Compose.svelte`, the banner and pills in `ui/src/views/Mail.svelte`, the key in `ui/src/views/Contacts.svelte`.
- **Your keys** (Settings › Mail › Encryption): Make a key for one of your addresses (Ed25519 to sign, Curve25519 to encrypt, your name from Settings › Mail › Your name); Add a key you already have (paste or open its .asc file, with its passphrase; it must be for one of your addresses, its own signatures must hold, and it must be Ed25519/Curve25519: RSA, Curve448 and NIST-curve private keys are refused, see below); Copy public key; Save a copy (locked with a passphrase of at least 8 characters, to Downloads as `<address> private key.asc`); Delete (asks first). One key per address; a new one replaces the one before. A key sealed on another PC (from a backup) must be added again.
- **People's keys**: the key in the person's Contacts card (checked when saved; Use the key from their email fills it in), else the key their email sent along in an Autocrypt header (kept per address, newest email wins, only when it names that address; shown as "not checked by you"). A contact's key always wins over Autocrypt.
- **Sending**: Encrypt beside Send turns on when every recipient has a key; it says whose key came only with their email. The email is encrypted to every recipient and to your own key (so Sent can be read), signed inside when you have a key; Sign alone signs it readable (multipart/signed). Your public key goes along as an Autocrypt header (Send my public key along, on at first). Hide the subject (on at first) puts "..." outside and the real subject inside (protected headers). Encrypt when everyone has a key and Sign email (both off at first) set what a new email starts with.
- **Reading**: the list shows Encrypted or Signed; an encrypted email shows its inner subject and a banner: Encrypted, or Encrypted and signed by the sender with the key's fingerprint, or signed but not checked (no key in Contacts), or the signature does not match. Without a key, it says where to add one. Attachments of encrypted email open from the decrypted content. Summarize, Draft reply, Find dates and Reply ideas are not offered on encrypted email.
- Bcc is not offered, so no hidden recipient's key can show in an encrypted email.
- Opening reads at most 100 MB of decrypted content, so a small compressed message cannot fill the memory.

Advisories: rPGP 0.21.1, the newest release (its main branch too), depends on `rsa` 0.9 (RUSTSEC-2023-0071, Marvin) and `crypto-bigint` 0.5 through `cx448` and `elliptic-curve` (RUSTSEC-2026-0387), timing side channels in big-number arithmetic, with no fixed version reachable. No private key of yours ever runs through it: TimeStack refuses RSA, Curve448 and NIST-curve private keys (made, added or read from storage), its own keys use the dalek crates, and it does not encrypt to X448 keys. Checking RSA, NIST or Ed448 signatures uses only public data. Encrypting to someone's RSA or NIST key still works; the one secret that touches the affected code there is the one-time value made for that email, which only a program measuring that one operation on this PC could learn, and which reveals only that email, which its recipients can read anyway. The two advisories are accepted in `deny.toml` with these reasons, to be removed when rPGP moves to `rsa` 0.10 and `crypto-bigint` 0.7.6.

Verified: Rust tests (`pgp.rs`): a key made and read back, encrypted, signed inside and decrypted by the recipient with the protected subject and nothing readable outside, an unknown signer, another key refused, signed only with a good, a wrong-key and a changed-content check, a locked copy with a wrong and a right passphrase, the binary round trip, Autocrypt only for the sender's address, and a PGP block among other parts not opened; browser e2e with the sample (`ui/e2e/contacts-tools.spec.ts`): the no-key banner, make a key, Save a copy needing 8 characters, the encrypted sample opened with its inner subject, Encrypt off for a recipient without a key and on for one with a key, the email queued encrypted with "..." as its subject.
Also: an RSA key made in the test is refused as your own, from text and from storage, and email still encrypts to it. Release exe with a test mail server (`ui/e2e-app/run.mjs`): a key made for the mailbox, an email to yourself sent encrypted and signed, arriving with "..." as subject and nothing of it in the search index, and on opening the subject, the text and a verified signature; a broken private key refused.
Not verified: exchanging email with Thunderbird, Proton Mail or GnuPG.

## Result (2026-11-28) — advisories checked again
Code: `encrypts_to`, `can_encrypt`, `sub_encrypts`, `encrypt` and `NOT_MODERN` in `crates/timestack-mail/src/pgp.rs`; the reasons in `deny.toml`.
- RUSTSEC-2026-0387 covers `crypto-bigint` 0.5 in general (subtraction, division, Montgomery multiplication), which comes in through `elliptic-curve` (NIST curves) as well as `cx448`. NIST private keys were already refused; the docs, `deny.toml` and the refusal message now say so.
- A key whose main part is X448 (no encrypting subkey) was still encrypted to through the main part; X448 is now refused there too.

Verified: the remote build (clippy, deny, tests). Not verified: an X448 test key (rPGP 0.21 does not make one in a test without more code).

## Result (2026-11-30) — built without the AVX-512 code of curve25519-dalek
Code: `.cargo/config.toml`; the `compile_error!` in `crates/timestack-mail/src/pgp.rs`; `unexpected_cfgs` in `Cargo.toml`; `deny.toml`.
- RUSTSEC-2026-0620: the AVX-512 code of `curve25519-dalek` can compute wrong results. The fix is in 5.1.0. rPGP 0.21.1, the newest release, needs version 4 (4.1.3 is locked), and no compatible update was found.
- Every target is built with `curve25519_dalek_backend="serial"`, the advisory's workaround, so the vector code is not compiled, whatever the compiler or the processor. Version 4.1.3 also needs a nightly compiler for the AVX-512 code; `rust-toolchain.toml` and the build image pin stable 1.99.1.
- A build without that setting stops with a message, also when a `RUSTFLAGS` variable replaces it. rustdoc does not get compiler flags and makes no program, so it is left out of the check.
- The owner accepted the advisory in `deny.toml` on these terms, to be removed when rPGP moves to `curve25519-dalek` 5.1. An exception that matches no dependency now fails the build (`unused-ignored-advisory`) instead of only warning.

Verified: the full remote build (deny; 165 Rust tests, among them the five in `pgp.rs`, with the serial backend; the Windows exe, 13.00 MB; the packages). On Linux, and for Windows through `cargo xwin` (which keeps the linker flag too), the flags and the build script of `curve25519-dalek` say `serial`. Without the setting, the build stops on both; with `RUSTFLAGS` set, it stops on Linux. On a copy, `cargo deny` fails with an exception that nothing needs, and fails on RUSTSEC-2026-0620 without its exception. `e2e:app` on that exe, with GreenMail (65 pass): an encrypted and signed email arrives with its subject hidden and opens with its subject, its text and a verified signature; a broken private key is refused.
Not verified: the macOS build; how much slower encrypted email is.

## Result (2026-12-01) — the new design
Code: `ui/src/components/EncryptionKeys.svelte`; `KeyNewDialog`, `KeyImportDialog`, `KeyCopyDialog` and `KeyDeleteDialog` in `ui/src/views/settings/`. The Rust side did not change.
- The keys come first, with **Copy public key** on each, and **Save a copy** and **Delete** in **⋯**. **Create key** and **Import key** open windows. Delete asks in a window, with the focus on Cancel.
- The passphrase of a copy is typed twice, as nobody can reset it. After each try, also one that failed, passphrases are cleared. The text of a private key is cleared once it is imported, and stays when that fails, to be corrected, until the window closes.

Verified: e2e (`ui/e2e/contacts-tools.spec.ts`: create, save a copy; `settings-pages.spec.ts`: a refused import, Cancel and Delete).
Not verified: the exe; importing a real key from a file in this window.

## Result (2026-12-11) — checked with GnuPG
Code: `SYMMETRIC`, `HASHES`, `COMPRESSION`, `generate`, `states_hashes` and `add_preferences` in `crates/timestack-mail/src/pgp.rs`; `unseal` in `crates/timestack/src/secure.rs`.
- Found with GnuPG: a key made here named no preferred hashes, so GnuPG signed every encrypted email to it with SHA-1, and TimeStack showed that signature as bad (Ed25519 with SHA-1 is refused as too weak). New keys now ask for SHA-512 or SHA-256, AES-256 or AES-128, and ZLIB or no compression.
- A key made by an earlier version is signed again once, the first time it is used: its user IDs get the same preferences, with the same fingerprint. The public key shown in Settings and sent in Autocrypt is the new one; people who saved the old one get it with your next email.

Verified: Rust test `works_with_gnupg_both_ways`, with GnuPG 2.4 in the build container and a key it made with `future-default` (Ed25519 and Curve25519): GnuPG decrypts TimeStack's encrypted and signed message and checks its signature and a detached one; TimeStack decrypts GnuPG's encrypted and signed message (compressed) and checks its signature and a detached one, and refuses changed text; a GnuPG private key imported here opens what GnuPG encrypted to it; a key made by an earlier version, once signed again, gets SHA-256 or better from GnuPG. `keys_state_their_preferences`: new keys state them, an old key is signed again once and still reads, encrypts and signs.
Not verified: Thunderbird and Proton Mail (not installed here); the exe signing a stored key again.
