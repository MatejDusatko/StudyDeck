use axum::{
    extract::{DefaultBodyLimit, Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    sync::{Arc, Mutex},
    time::{SystemTime, UNIX_EPOCH},
};
type Db = Arc<Mutex<Connection>>;

#[derive(Clone, Serialize, Deserialize)]
struct Card {
    id: i64,
    deck: String,
    front: String,
    back: String,
    due: i64,
    interval_days: f64,
    reviews: i64,
    lapses: i64,
    archived: bool,
}
#[derive(Deserialize)]
struct CardInput {
    deck: String,
    front: String,
    back: String,
    #[serde(default)]
    archived: bool,
}
#[derive(Deserialize)]
struct Grade {
    grade: String,
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Card> {
    Ok(Card {
        id: r.get(0)?,
        deck: r.get(1)?,
        front: r.get(2)?,
        back: r.get(3)?,
        due: r.get(4)?,
        interval_days: r.get(5)?,
        reviews: r.get(6)?,
        lapses: r.get(7)?,
        archived: r.get(8)?,
    })
}
fn find(c: &Connection, id: i64) -> rusqlite::Result<Card> {
    c.query_row("SELECT id,deck,front,back,due,interval_days,reviews,lapses,archived FROM cards WHERE id=?1",[id],row)
}
fn list(c: &Connection) -> rusqlite::Result<Vec<Card>> {
    let mut s=c.prepare_cached("SELECT id,deck,front,back,due,interval_days,reviews,lapses,archived FROM cards ORDER BY due,id")?;
    let rows = s.query_map([], row)?;
    rows.collect()
}
impl CardInput {
    fn valid(&self) -> bool {
        [&self.deck, &self.front, &self.back]
            .iter()
            .all(|s| !s.trim().is_empty())
            && self.deck.chars().count() <= 100
            && self.front.chars().count() <= 4000
            && self.back.chars().count() <= 8000
    }
}
fn save(c: &Connection, id: Option<i64>, i: CardInput) -> rusqlite::Result<Card> {
    let id = if let Some(id) = id {
        if c.execute(
            "UPDATE cards SET deck=?1,front=?2,back=?3,archived=?4 WHERE id=?5",
            params![i.deck.trim(), i.front.trim(), i.back.trim(), i.archived, id],
        )? == 0
        {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }
        id
    } else {
        c.execute("INSERT INTO cards(deck,front,back,due,interval_days,reviews,lapses,archived) VALUES (?1,?2,?3,?4,0,0,0,?5)",
            params![i.deck.trim(),i.front.trim(),i.back.trim(),now(),i.archived])?;
        c.last_insert_rowid()
    };
    find(c, id)
}
fn review(c: &Connection, id: i64, grade: &str) -> rusqlite::Result<Card> {
    let tx = c.unchecked_transaction()?;
    let card = find(&tx, id)?;
    if card.archived {
        return Err(rusqlite::Error::InvalidQuery);
    }
    let (interval, seconds, lapse) = match grade {
        "again" => (0.0, 60, 1),
        "hard" => {
            let d = (card.interval_days * 1.2).max(1.0);
            (d, (d * 86400.0) as i64, 0)
        }
        "good" => {
            let d = (card.interval_days * 2.5).max(1.0);
            (d, (d * 86400.0) as i64, 0)
        }
        "easy" => {
            let d = (card.interval_days * 3.5).max(4.0);
            (d, (d * 86400.0) as i64, 0)
        }
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let interval: f64 = interval.min(365.0);
    let seconds = if grade == "again" {
        60
    } else {
        ((interval * 86400.0) as i64).min(seconds)
    };
    tx.execute(
        "UPDATE cards SET due=?1,interval_days=?2,reviews=reviews+1,lapses=lapses+?3 WHERE id=?4",
        params![now() + seconds, interval, lapse, id],
    )?;
    let result = find(&tx, id)?;
    tx.commit()?;
    Ok(result)
}
fn err(code: StatusCode, msg: &str) -> Response {
    (code, Json(json!({"error":msg}))).into_response()
}
async fn db_call<T, F>(db: Db, f: F) -> Response
where
    T: Serialize + Send + 'static,
    F: FnOnce(&Connection) -> rusqlite::Result<T> + Send + 'static,
{
    match tokio::task::spawn_blocking(move || {
        let c = db.lock().map_err(|_| rusqlite::Error::InvalidQuery)?;
        f(&c)
    })
    .await
    {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(rusqlite::Error::QueryReturnedNoRows)) => {
            err(StatusCode::NOT_FOUND, "Card not found.")
        }
        _ => err(
            StatusCode::INTERNAL_SERVER_ERROR,
            "Could not save the card.",
        ),
    }
}
async fn all(State(db): State<Db>) -> Response {
    db_call(db, list).await
}
async fn create(State(db): State<Db>, Json(i): Json<CardInput>) -> Response {
    if !i.valid() {
        return err(
            StatusCode::BAD_REQUEST,
            "Deck, question and answer are required.",
        );
    }
    db_call(db, move |c| save(c, None, i)).await
}
async fn update(State(db): State<Db>, Path(id): Path<i64>, Json(i): Json<CardInput>) -> Response {
    if !i.valid() {
        return err(
            StatusCode::BAD_REQUEST,
            "Deck, question and answer are required.",
        );
    }
    db_call(db, move |c| save(c, Some(id), i)).await
}
async fn grade(State(db): State<Db>, Path(id): Path<i64>, Json(g): Json<Grade>) -> Response {
    if !matches!(g.grade.as_str(), "again" | "hard" | "good" | "easy") {
        return err(StatusCode::BAD_REQUEST, "Invalid grade.");
    }
    db_call(db, move |c| review(c, id, &g.grade)).await
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let c = Connection::open(
        std::env::var_os("STUDYDECK_DB").unwrap_or_else(|| "studydeck.sqlite3".into()),
    )?;
    c.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS cards(
      id INTEGER PRIMARY KEY AUTOINCREMENT,deck TEXT NOT NULL,front TEXT NOT NULL,back TEXT NOT NULL,
      due INTEGER NOT NULL,interval_days REAL NOT NULL,reviews INTEGER NOT NULL,lapses INTEGER NOT NULL,archived INTEGER NOT NULL);")?;
    let app = Router::new()
        .route(
            "/",
            get(|| async { axum::response::Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../web/app.css"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route("/api/cards", get(all).post(create))
        .route("/api/cards/{id}", axum::routing::put(update))
        .route("/api/cards/{id}/review", axum::routing::post(grade))
        .layer(DefaultBodyLimit::max(65536))
        .with_state(Arc::new(Mutex::new(c)));
    let addr = std::env::var("STUDYDECK_ADDR").unwrap_or_else(|_| "127.0.0.1:8085".into());
    let l = tokio::net::TcpListener::bind(addr).await?;
    println!("StudyDeck: http://{}", l.local_addr()?);
    axum::serve(l, app)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
