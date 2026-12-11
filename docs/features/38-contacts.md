# 38 — Contacts and birthdays

## Scope
- An address book on this PC: names, email addresses, phone numbers, company, job title, birthday, postal address, web pages, notes, favorites, and an OpenPGP public key.
- Suggestions while typing an address in a new email: Contacts first, then people from mail.
- Add to Contacts from an email; Write from a person.
- Import and export vCard (.vcf) files, for Outlook, Google Contacts and Apple Contacts.
- A read-only Birthdays calendar made from the birthdays in Contacts.

## Notes
- Contacts stay on this PC: they are not synced with Google or Microsoft, and they go into backups.
- Birthdays are not sent to AI, not written to .ics exports and not copied to other calendars.

## Done when
People can be added, edited and removed, the To field suggests them, a .vcf file round-trips, and birthdays show on the calendar.

## Result (2026-11-28)
Code: `Person`, `Birthday`, `read_vcards` and `write_vcards` in `crates/timestack-core/src/contact.rs`; records of kind `person`, `people`, `put_person`, `delete_person`, the Birthdays calendar (`BIRTHDAYS`, `birthdays_calendar`) and `birthdays_between` (in `items_between`) in `crates/timestack-store/src/lib.rs`; `mail_people` in `crates/timestack-store/src/mail.rs`; `crates/timestack/src/people.rs` (save, import, export, suggestions); commands `people_list`, `person_save`, `person_delete`, `people_import`, `people_export`, `people_suggest` in `crates/timestack/src/commands/contacts.rs`; `ui/src/views/Contacts.svelte`, the To and Cc suggestions in `ui/src/components/Compose.svelte`, Add to Contacts in `ui/src/views/Mail.svelte`, the Birthdays callout in `ui/src/views/Calendar.svelte`.
- **Contacts** (a section of its own in the rail): a list with search, favorites first, a lock on people with a key; a card with every field, Write, Edit and Delete (with Undo). Every address is checked and kept in lower case; web pages must start with `https://`; a key must be an OpenPGP public key whose own signatures hold. At most 20 addresses, numbers or pages per person.
- **Birthdays**: a date, or a day and month with Year unknown (stored as `--MM-DD`). A birthday makes the Birthdays calendar (read-only, its own check box under Calendars) and an all-day event each year: "Sam Lee turns 36", or "Sam Lee's birthday" without a year; February 29 falls on February 28 in other years. The event opens the person in Contacts; it cannot be edited or deleted in the calendar.
- **Suggestions** in To and Cc: from the first letter, up to 8 people whose name, address, company or number matches, Contacts first, then the people of the newest 2,000 matching emails, most often first; never your own addresses. Arrow keys move, Enter or Tab takes one, Esc closes.
- **vCard**: Import .vcf reads versions 2.1, 3.0 and 4.0 (up to 8 MB and 10,000 people; photos and sounds are skipped, links that are not https are dropped); someone with an address already in Contacts is filled in, not added twice. Export .vcf writes vCard 3.0 to Downloads as `TimeStack contacts YYYY-MM-DD.vcf`.

Verified: Rust tests (`contact.rs`: birthdays, checks, vCard round trip); browser e2e (`ui/e2e/contacts-tools.spec.ts`): add with a bad link refused, year unknown, edit, delete and Undo, import with one new person and one filled in, export; the birthday on the calendar, read-only, opening the person; suggestions in To. Store tests: people in mail (once each, LIKE wildcards as text), backups with Contacts and the birthday back on the calendar. Release exe (`ui/e2e-app/run.mjs`, with a test mail server): a person saved and their birthday on the calendar, the birthday refused by Save, a javascript: link refused, suggestions from mail without your own address, the .vcf file written.
Not verified: a .vcf file exported from Outlook or Apple Contacts.

## Result (2026-12-01) — the new design
Code: `ui/src/views/Contacts.svelte`. The labels are above the fields, with **Create person** or **Save changes**.

Verified: e2e (`ui/e2e/contacts-tools.spec.ts`).

## Result (2026-12-07) — a person's email and files, and their card from an email
Code: `ui/src/components/PersonMail.svelte` (Recent email and Files), `ui/src/components/PersonCard.svelte` (the card from an email), `showPersonMail` in `ui/src/lib/mail-state.svelte.ts`, the sender in `ui/src/views/Mail.svelte`, `views/Contacts.svelte`; the `with:` search word in `crates/timestack-core/src/mailsearch.rs` and `crates/timestack-store/src/mail.rs`.
- Under a person's details in Contacts: **Recent email**, the newest email of each of the 5 newest conversations with any of their addresses (every folder but Spam and Trash), each opening in Mail, and **Show all**, which searches Mail for `with:` and their addresses. **Files**, the 6 newest attachments of email with them, opening as in Attachments, shows only when there are some. Both are read after the card shows. **Upcoming events** waits for guests on events (docs/features/20-event-editing-and-quick-add.md), rather than showing empty.
- In the reader, the sender's name (a button) and picture open their card: name, address, title and company when they are in Contacts, the same two lists, and **Write**, **Search their email**, and **Open in Contacts** or **Add to Contacts**. People who are not in Contacts get a card too, made from mail. The card takes the keyboard's focus; Esc closes it and gives the focus back to the name, as does a click elsewhere.
- `with:` (a search word): the email is from or to someone (Cc too) whose name or address contains it; several, split by commas, for any of them.

Verified: `ui/e2e/contact-card.spec.ts` (a contact's recent email opens in Mail, Show all, the card from an email, Esc and the focus, Search their email, Add to Contacts); `mailsearch::tests::search_words` and `mail::tests::search_words_narrow_the_list` (`with:`); the remote CI.
Not verified: a screen reader; a person with many addresses and much mail.

## Result (2026-12-07) — Upcoming events
Code: `upcoming` in `ui/src/components/PersonMail.svelte`.
- A person's card, in Contacts and from an email, shows **Upcoming events** first when there are some: up to 3 events in the next 60 days they are a guest of or invited you to (docs/features/45-guests.md), each opening in Calendar.

Verified: `ui/e2e/event-guests.spec.ts`.

## Result (2026-12-11) — .vcf files from Outlook and Apple Contacts
Code: `read_vcards`, `quoted_printable`, `windows_1252` and `preferred` in `crates/timestack-core/src/contact.rs`; `vcardText` in `ui/src/views/Contacts.svelte`.
- vCard 2.1 from classic Outlook: quoted-printable names, notes and addresses (`=C3=BC`, soft line breaks ending in `=`), UTF-8 or, without a charset, Windows-1252; a byte order mark at the start; Outlook's own lines skipped.
- vCard 3.0 from macOS and iOS Contacts: grouped items (`item1.EMAIL`), `type=pref` in any of its forms, and a birthday without a year, which Apple writes as the year 1604.
- The address or number marked preferred (`PREF`, `type=pref`, `PREF=1`) comes first, so it is the one used by default.
- The file is read as UTF-16 when it starts with its byte order mark, as UTF-8 when it is valid UTF-8, and as Windows-1252 otherwise. Before, an older Outlook file showed accented letters as �.

Verified: Rust tests `vcards_from_outlook_are_read` and `vcards_from_apple_contacts_are_read`, on cards written as Outlook 2021 and macOS 15 Contacts write them (photo, labels, Outlook's design line), and on vCard 4 as Google Contacts writes it.
Not verified: files exported from a real Outlook or iPhone on this PC (none here); importing them in the exe.
