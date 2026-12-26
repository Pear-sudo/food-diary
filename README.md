# Food & Digestion Diary

A private diary for people managing chronic digestive problems. Log meals by ingredient
and bowel movements on the Bristol stool scale, see which ingredients tend to come
before a bad day, and export it all for your doctor.

It runs on your own computer or server as **one small program with one data file**. It
makes no outgoing connections: no analytics, no accounts elsewhere, no email address.

> This is a record-keeping tool, not a medical device. The insights page shows
> correlations in a small personal sample. It does not diagnose anything.

**Status:** early development. A rewrite in Rust of an earlier Kotlin version started in
September 2026.

## Features

- **Meals by ingredient**, with autocomplete that tolerates typos. "Olive Oil" and
  " olive oil." are the same ingredient, and two spellings can be merged later.
- **Bowel movements** on the standard seven-type Bristol scale, with urgency and blood. Pick
  two types when it was in between or mixed.
- **Symptoms** with a severity from 1 to 5.
- **Timeline** of everything, ordered by when it happened rather than when you typed it.
- **Insights**: how often each ingredient was followed, 6 to 48 hours later, by a stool
  entry with a type other than 3 or 4, compared with your overall rate.
- **Export** to PDF or CSV, in your own time zone.

## Run it

With Docker:

```bash
docker compose up -d
```

Or build it yourself, with a current stable Rust and Node 24 or newer:

```bash
(cd frontend && npm ci && npm run build)
cargo build --release
./target/release/food-diary serve
```

Then create an invitation for your own account. If you built it yourself, do this in a
second terminal, in the same folder:

```bash
docker compose exec food-diary /food-diary invite new   # with Docker
./target/release/food-diary invite new                  # built yourself
```

It prints a code that works once. Enter it at <http://localhost:8080/register>. Nobody can
sign up without a code from you.

| Option | Environment variable | Default |
| --- | --- | --- |
| `--db` | `FOOD_DIARY_DB` | `food-diary.db` |
| `serve --listen` | `FOOD_DIARY_LISTEN` | `127.0.0.1:8080` |
| `serve --open-signup` | `FOOD_DIARY_OPEN_SIGNUP` | off |
| `serve --demo` | `FOOD_DIARY_DEMO` | off |

The demo adds a button that gives each visitor a diary with sample data for 24 hours. It is
meant for showing the app in public; you don't need it for your own diary.

**Use HTTPS for anything beyond your own computer.** Put a reverse proxy such as Caddy
or nginx in front, and have it set two headers: `X-Forwarded-Proto`, so that the session
cookie is marked secure, and `X-Forwarded-For`, so that the limit on wrong passwords
applies to each visitor. Without the second one, a stranger's guesses block you too.

### On a server

For a Debian server that has nginx and Certbot, with the domain already pointing to it.
Your own computer needs Rust, Node, Python and [Ansible](https://docs.ansible.com).

```bash
deploy/server.sh configure <host> <domain>   # user, service, certificate, nginx
deploy/server.sh update <host>               # builds here and puts it online
```

On the server, the commands above and below start with
`sudo -u food-diary food-diary --db /var/lib/food-diary/food-diary.db`.

## Look after it

In place of `food-diary`, use `docker compose exec food-diary /food-diary` with Docker, or
`./target/release/food-diary` if you built it yourself.

```bash
food-diary backup diary-2026-01-31.db    # a complete copy, safe while running
food-diary invite new "for my partner"   # let someone else create an account
food-diary invite list
food-diary invite revoke ABCD-EFGH
food-diary reset-password alice          # also signs the account out everywhere
```

To restore a backup, stop the server, remove any `-wal` and `-shm` files beside the
database, and put the backup in its place. Don't back up by copying the live file: recent
entries may still be in the `-wal` file.

## Privacy

- The diary is a SQLite file that only your user account can read.
- **It is not encrypted**, and neither are backups. Use full-disk encryption, and keep
  backups somewhere you trust.
- Whoever runs the server can read every diary on it. Accounts are only separated from
  each other.
- Deleted entries are overwritten in the file, but remain in earlier backups.
- After 10 wrong passwords within 15 minutes, an address has to wait before trying again.
- Passwords are stored as Argon2id hashes and session tokens as SHA-256 hashes.
- Requests are not logged. A reverse proxy may keep its own logs.

## Limits

- The PDF covers Western European characters. Others appear as "?", with a note saying
  so; the CSV is always complete.
- Not built yet: changing a password or deleting an account from within the app, and
  encryption.

## Development

```bash
cargo run -- serve                 # the API on port 8080
(cd frontend && npm run dev)       # the UI on port 5173, reloading as you edit
```

```bash
cargo test
cargo clippy --all-targets
(cd frontend && npm run typecheck && npm test)
```

Each backend test gets its own database, so none needs Docker. Schema changes go in a new
file in `migrations/`, listed in `src/db.rs`.

## License

Copyright © 2026 Pear-sudo. Licensed under the [GNU AGPL, version 3](LICENSE). You are free
to use, change and share it. If you let others use a changed version, including over a
network, you must offer them its source under the same license.

For other licensing, contact [@Pear-sudo](https://github.com/Pear-sudo) by opening an issue.
