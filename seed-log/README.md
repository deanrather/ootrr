# Seed log

The hosted web page sends every seed it generates here, so a bug report can name the exact seed by its report code and whoever looks into it can make the same files again.

Only the hosted page sends. The OOTRR app never does: its copy of the page has no seed log address. Players can untick "Send seeds for bug reports" on the Configuration page.

## What is kept

For each seed, for 90 days:

- the seed text, settings string, checksum, app version, generator and the commit the page was built from
- the seed file (for a race seed, only the race file)
- the app's spoiler log, the same text `ootrr generate --spoiler` writes, even when the player turned their spoiler off
- the Spoiler.txt the player got, when they asked for one
- the plandomizer entries and the generator's warnings

Game files, folders, builds and addresses are never sent or kept. The sender's address is used only in memory, to limit each address to 20 seeds a minute.

## API

| Request | Answer |
| --- | --- |
| `POST /api/seeds` | `{id, code}`. Anyone may send. |
| `GET /api/seeds?q=TEXT&limit=N` | Newest first. `q` matches a report code, seed text, checksum start or settings string. |
| `GET /api/seeds/CODE` | One seed's record. |
| `GET /api/seeds/CODE/seed.ootrr` | Its seed file or race file. |
| `GET /api/seeds/CODE/spoiler.txt` | The app's spoiler log. |
| `GET /api/seeds/CODE/page-spoiler.txt` | The player's Spoiler.txt. |

Every GET needs `Authorization: Bearer <READ_KEY>`. Until the `READ_KEY` secret is set, nothing can be read.

## Looking into a report

```sh
export SEED_LOG_URL=https://ootrr-seed-log.<account>.workers.dev SEED_LOG_KEY=<read key>
node seed-log/fetch.mjs list "seed text or code"
node seed-log/fetch.mjs get ABCD-1234
node seed-log/fetch.mjs check ABCD-1234 --exe target/release/ootrr
```

`check` makes the seed again with that `ootrr` and compares the seed file and spoiler byte for byte. Build from the commit in the record for an exact match.

## Setting it up

It runs on Cloudflare Workers with a SQLite Durable Object, like the race relay.

1. The `seed log` workflow deploys it on pushes to main or nightly, with the same `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` secrets as the relay.
2. Set the read key once: `cd seed-log && npx wrangler@4 secret put READ_KEY`.
3. Set the repository variable `SEED_LOG_URL` to the worker's address. The pages workflow then builds the page to send there. Without it, the page sends nothing and hides the setting.

## Running it locally

`node seed-log/dev.mjs [--port 8788] [--db seeds.sqlite] [--key KEY]` runs the same code over `node:sqlite`, with no Cloudflare account and no npm packages. `node seed-log/test.mjs` tests it, and `node site/test/seed_log.mjs --exe <ootrr> --wasm <ootrr.wasm>` tests the page, the log and `fetch.mjs check` together.
