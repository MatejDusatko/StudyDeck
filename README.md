# StudyDeck

A local flashcard workspace with review scheduling and a Rust server.

## Features

- Create cards grouped into decks.
- Reveal answers and grade each review as Again, Hard, Good or Easy.
- Review cards when they become due.
- Edit and archive cards.
- Track card and review counts in SQLite.

## Run

```sh
cargo run --release --locked
```

Open http://127.0.0.1:8085. Set `STUDYDECK_DB` or `STUDYDECK_ADDR` to change the database path or listening address.

## Scheduling

Again schedules a card in one minute. Hard, Good and Easy increase the review interval using simple multipliers, with minimum intervals of one, one and four days respectively. Intervals are capped at one year.

## License

MIT. See [LICENSE](LICENSE).

## AI assistance

AI tools assisted with code and documentation for this project. I apologize for not making that clear earlier.
