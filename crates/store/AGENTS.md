# crates/store

The only code that touches the SQLite file. Read the root `AGENTS.md` first; these are the rules that matter here.

- **No SQL outside this crate, and no function without an `AccessContext`.** Every query that reads a table takes the
  context and adds `ctx.row_filter("<alias>")`. Future per-vault access works only if there are no exceptions (a helper
  once shipped without it; it was fixed, so do not add another).
- **Schema changes are new migrations.** Add the next numbered file under `migrations/` and list it in `schema.rs`
  (`MIGRATIONS`, driven by `PRAGMA user_version`). Never edit one that has been applied; ask the owner before re-baselining.
- **Writes go through the store functions**, so each one records a revision (what `history.rs` reads and what undo
  relies on). Deleting is setting `deleted_at`; nothing is removed for good.
- **Ids** are UUIDv7 from `ids` (strictly increasing within a process; other code relies on that ordering, for example
  proposal paging). **Dates** are `FuzzyDate` (year, month or day, plus a qualifier); the store keeps Gregorian only and
  `jalali.rs` converts what people type.
- **`names::search_key`** normalises names of any script for search. Changing it changes what every search and list
  filter finds, so run the review crate's listing and search tests too.
- **Jalali oracle data** (`tests/data/jalali_*.txt`) is generated from `jalaali-js`; do not edit it by hand.
- **Passwords** use SQLCipher (`crypto.rs`, `tree.rs`: create, open, protect, change, recover, back up with `VACUUM INTO`).
  Never log a key or a recovery key. `--fast-kdf-for-tests` (a binary flag) exists only to make tests quick.
- **Tests:** `cargo test -p family-store`. Use `Store::open_in_memory()`; `tests/common.rs` has the helpers.
