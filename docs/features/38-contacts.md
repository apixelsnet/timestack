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
Code: `Person`, `Birthday`, `read_vcards` and `write_vcards` in `crates/timestack-core/src/contact.rs`; records of kind `person`, `people`, `put_person`, `delete_person`, the Birthdays calendar (`BIRTHDAYS`, `birthdays_calendar`) and `birthdays_between` (in `items_between`) in `crates/timestack-store/src/lib.rs`; `mail_people` in `crates/timestack-store/src/mail.rs`; `crates/timestack/src/people.rs` (save, import, export, suggestions); commands `people_list`, `person_save`, `person_delete`, `people_import`, `people_export`, `people_suggest` in `crates/timestack/src/commands.rs`; `ui/src/views/Contacts.svelte`, the To and Cc suggestions in `ui/src/components/Compose.svelte`, Add to Contacts in `ui/src/views/Mail.svelte`, the Birthdays callout in `ui/src/views/Calendar.svelte`.
- **Contacts** (a section of its own in the rail): a list with search, favorites first, a lock on people with a key; a card with every field, Write, Edit and Delete (with Undo). Every address is checked and kept in lower case; web pages must start with `https://`; a key must be an OpenPGP public key whose own signatures hold. At most 20 addresses, numbers or pages per person.
- **Birthdays**: a date, or a day and month with Year unknown (stored as `--MM-DD`). A birthday makes the Birthdays calendar (read-only, its own check box under Calendars) and an all-day event each year: "Sam Lee turns 36", or "Sam Lee's birthday" without a year; February 29 falls on February 28 in other years. The event opens the person in Contacts; it cannot be edited or deleted in the calendar.
- **Suggestions** in To and Cc: from the first letter, up to 8 people whose name, address, company or number matches, Contacts first, then the people of the newest 2,000 matching emails, most often first; never your own addresses. Arrow keys move, Enter or Tab takes one, Esc closes.
- **vCard**: Import .vcf reads versions 2.1, 3.0 and 4.0 (up to 8 MB and 10,000 people; photos and sounds are skipped, links that are not https are dropped); someone with an address already in Contacts is filled in, not added twice. Export .vcf writes vCard 3.0 to Downloads as `TimeStack contacts YYYY-MM-DD.vcf`.

Verified: Rust tests (`contact.rs`: birthdays, checks, vCard round trip); browser e2e (`ui/e2e/contacts-tools.spec.ts`): add with a bad link refused, year unknown, edit, delete and Undo, import with one new person and one filled in, export; the birthday on the calendar, read-only, opening the person; suggestions in To. Store tests: people in mail (once each, LIKE wildcards as text), backups with Contacts and the birthday back on the calendar. Release exe (`ui/e2e-app/run.mjs`, with a test mail server): a person saved and their birthday on the calendar, the birthday refused by Save, a javascript: link refused, suggestions from mail without your own address, the .vcf file written.
Not verified: a .vcf file exported from Outlook or Apple Contacts.

## Result (2026-12-01) — the new design
Code: `ui/src/views/Contacts.svelte`. The labels are above the fields, with **Create person** or **Save changes**.

Verified: e2e (`ui/e2e/contacts-tools.spec.ts`).
