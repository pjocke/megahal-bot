# megahal-bot

A Rust reimplementation of the classic [MegaHAL](https://en.wikipedia.org/wiki/MegaHAL) chatbot by Jason Hutchens (1998), wired up as a Slack bot.

MegaHAL generates replies using a **5th-order bidirectional Markov chain**. It learns from text it observes, extracts keywords from user input, and generates responses that are guaranteed to contain those keywords — often producing entertaining mashups of unrelated topics.

## How it works

The algorithm is a faithful port of the [original C implementation](https://github.com/pteichman/megahal):

1. **Training**: Sentences are tokenized and fed into two n-gram tries (forward and backward), building a 5th-order Markov model.
2. **Keyword extraction**: Input words are filtered through ban/auxiliary lists and pronoun-swapped (I↔YOU, WHY↔BECAUSE, etc.).
3. **Reply generation**: A keyword seeds bidirectional generation — the forward model extends the sentence to the end, the backward model extends it to the beginning.
4. **Scoring**: Multiple candidates are generated over a 1-second window and scored by "surprise" (information-theoretic entropy of keyword appearances), normalized by length.
5. **Capitalization**: The raw uppercase output is post-processed to look natural.

### Key differences from the original C version

- **Arena-based tree** instead of raw pointers — safe Rust, no `unsafe` in the core engine.
- **Unicode-aware tokenization** — supports Swedish (å, ä, ö) and other non-ASCII alphabets.
- **Slack Socket Mode** integration instead of a terminal REPL.
- **Binary brain format** is compatible with the original C `MegaHALv8` format.

## Quick start

### Prerequisites

- [Rust](https://rustup.rs/) (1.75+)
- A Slack workspace (for bot mode)

### Build

```sh
cargo build --release
```

### Run in CLI mode (no Slack)

```sh
MEGAHAL_TRN=swedish.trn cargo run
```

This trains on `data/swedish.trn` and drops you into an interactive prompt:

```
MegaHAL: Monark är ett av världens sjörikaste länder.
You: Berätta om fiskar
MegaHAL: Fiskar är en grupp vattenlevande ryggradsdjur med fenor...
```

Type `#quit` to exit and save the brain.

### Run as a Slack bot

1. Create a Slack app at [api.slack.com/apps](https://api.slack.com/apps)
2. Enable **Socket Mode** and generate an App-Level Token (`xapp-...`) with the `connections:write` scope
3. Under **OAuth & Permissions**, add these Bot Token Scopes:
   - `app_mentions:read`
   - `channels:history`
   - `chat:write`
   - `im:history`
4. Install the app to your workspace and copy the **Bot User OAuth Token** (`xoxb-...`)
5. Under **Event Subscriptions**, subscribe to:
   - `app_mention`
   - `message.channels`
   - `message.im`

```sh
SLACK_APP_TOKEN=xapp-... \
SLACK_BOT_TOKEN=xoxb-... \
MEGAHAL_TRN=swedish.trn \
RUST_LOG=info \
cargo run --release
```

The bot will:
- **Reply** when @mentioned in a channel or messaged via DM
- **Learn** from all plain messages in channels it's in (excluding mentions, code blocks, and quotes)
- **Auto-save** the brain periodically and on shutdown (Ctrl-C)

## Configuration

All configuration is via environment variables:

| Variable | Default | Description |
|----------|---------|-------------|
| `SLACK_APP_TOKEN` | *(none)* | Slack Socket Mode token (`xapp-...`). If unset, runs in CLI mode. |
| `SLACK_BOT_TOKEN` | *(none)* | Slack Bot OAuth token (`xoxb-...`). |
| `MEGAHAL_TRAIN` | `./data` | Directory containing training and personality files. |
| `MEGAHAL_TRN` | `megahal.trn` | Training file name (inside `MEGAHAL_TRAIN` directory). |
| `MEGAHAL_EXTRA_TRN` | *(none)* | Comma-separated list of additional training files to append on top of a loaded brain. |
| `MEGAHAL_BRAIN` | `./megahal.brn` | Path to the binary brain file (saved/loaded automatically). |
| `MEGAHAL_ORDER` | `5` | Markov model order. Lower values (2-3) produce more creative output with small training sets. |
| `MEGAHAL_SAVE_INTERVAL` | `300` | Auto-save interval in seconds. |
| `MEGAHAL_FORCE_TRAIN` | `0` | Set to `1` to ignore an existing brain file and retrain from scratch. |
| `RUST_LOG` | *(none)* | Log level (`info`, `debug`, `trace`). Use `debug` to see extracted keywords. |

## Training data

Training files are plain text with one sentence per line. Lines starting with `#` are skipped.

The `data/` directory includes:

- `swedish.trn` — 130 sentences from Swedish Wikipedia (kungafamiljen, fiskar, Sverige, Stockholm, dalahästar, köttbullar, allemansrätten, midsommar, älgar, ABBA, Nobelpriset, fika, Monark)
- `monark.trn` — 10 sentences about Monark cyklar (for supplementary training demo)
- `megahal.trn` — The original English MegaHAL training corpus
- `megahal.ban` / `megahal.aux` / `megahal.swp` / `megahal.grt` — Keyword filter lists from the original MegaHAL

### Adding more training data

Append sentences to your `.trn` file, or use supplementary training:

```sh
# Retrain from scratch with updated file
MEGAHAL_FORCE_TRAIN=1 MEGAHAL_TRN=swedish.trn cargo run

# Or append extra data on top of an existing brain
MEGAHAL_EXTRA_TRN=monark.trn,more_data.trn cargo run
```

More training data = more overlapping vocabulary = more creative (and absurd) mashups.

## Architecture

```
src/
  main.rs          — Entry point, CLI mode, tokio runtime
  brain.rs         — Core MegaHAL engine (arena-based trie, dictionary, Markov generation)
  words.rs         — Unicode-aware word tokenization and capitalization
  keywords.rs      — Keyword extraction with ban/aux/swap lists
  personality.rs   — Training file loading, binary brain save/load
  slack.rs         — Slack Socket Mode event handling
```

## Tests

```sh
cargo test
```

17 tests covering dictionary operations, tokenization (including Swedish), keyword extraction, brain save/load roundtrip, and keyword presence in generated output.

## Credits

- Original MegaHAL by [Jason Hutchens](http://megahal.sourceforge.net) (1998)
- C source from [pteichman/megahal](https://github.com/pteichman/megahal)
- Ruby reimplementation from [pjocke/megahal](https://github.com/pjocke/megahal)

## License

GPL-2.0 (matching the original MegaHAL license)
