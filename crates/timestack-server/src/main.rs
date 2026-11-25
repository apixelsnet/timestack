//! TimeStack's sync server, run on your own server next to Postgres:
//! accounts (email and password), device tokens, the change log that keeps
//! TimeStack's own data the same on every device, subscribe links (.ics of
//! a space) and booking pages.
//!
//! Settings: `DATABASE_URL` (a Postgres connection string), `LISTEN`
//! (default `0.0.0.0:8080`).
//!
//! Feature doc: docs/features/32-accounts-and-devices.md

use std::sync::Arc;

use anyhow::Context;
use axum::extract::{Form, Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use timestack_server::{
    Taken, Window, esc, hash_password, new_token, page, slots, thanks, token_hash, valid_email, valid_slug, verify_password,
};
use tokio_postgres::{Client, NoTls};

type St = Arc<Client>;
type Res = Result<Response, (StatusCode, String)>;

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS accounts(id BIGSERIAL PRIMARY KEY, email TEXT UNIQUE NOT NULL, pw TEXT NOT NULL, created BIGINT NOT NULL);
CREATE TABLE IF NOT EXISTS sessions(token_hash TEXT PRIMARY KEY, account BIGINT NOT NULL REFERENCES accounts(id), device TEXT NOT NULL, name TEXT NOT NULL, created BIGINT NOT NULL, seen BIGINT NOT NULL);
CREATE TABLE IF NOT EXISTS changes(seq BIGSERIAL PRIMARY KEY, account BIGINT NOT NULL REFERENCES accounts(id), entity TEXT NOT NULL, id TEXT NOT NULL, op TEXT NOT NULL, data TEXT, at BIGINT NOT NULL, device TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS changes_account ON changes(account, seq);
CREATE TABLE IF NOT EXISTS feeds(id TEXT PRIMARY KEY, account BIGINT NOT NULL REFERENCES accounts(id), space TEXT NOT NULL, ics TEXT NOT NULL, updated BIGINT NOT NULL, UNIQUE(account, space));
CREATE TABLE IF NOT EXISTS booking(slug TEXT PRIMARY KEY, account BIGINT UNIQUE NOT NULL REFERENCES accounts(id), title TEXT NOT NULL, tz TEXT NOT NULL, minutes TEXT NOT NULL, windows TEXT NOT NULL, updated BIGINT NOT NULL);
CREATE TABLE IF NOT EXISTS bookings(id BIGSERIAL PRIMARY KEY, account BIGINT NOT NULL REFERENCES accounts(id), slug TEXT NOT NULL, date TEXT NOT NULL, start INT NOT NULL, minutes INT NOT NULL, name TEXT NOT NULL, email TEXT NOT NULL, note TEXT NOT NULL, created BIGINT NOT NULL);
";

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn fail(code: StatusCode, msg: &str) -> (StatusCode, String) {
    (code, json!({ "error": msg }).to_string())
}

fn db(e: &tokio_postgres::Error) -> (StatusCode, String) {
    eprintln!("database: {e}");
    fail(StatusCode::INTERNAL_SERVER_ERROR, "The server could not reach its database.")
}

async fn auth(st: &St, headers: &HeaderMap) -> Result<(i64, String), (StatusCode, String)> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or_default();
    let row = st
        .query_opt("UPDATE sessions SET seen=$2 WHERE token_hash=$1 RETURNING account, device", &[&token_hash(token), &now()])
        .await
        .map_err(|e| db(&e))?
        .ok_or_else(|| fail(StatusCode::UNAUTHORIZED, "Sign in again."))?;
    Ok((row.get(0), row.get(1)))
}

#[derive(Deserialize)]
struct SignIn {
    email: String,
    password: String,
    device: String,
    name: String,
}

async fn session(st: &St, account: i64, b: &SignIn) -> Res {
    let token = new_token(32).map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e))?;
    st.execute(
        "INSERT INTO sessions(token_hash,account,device,name,created,seen) VALUES($1,$2,$3,$4,$5,$5)",
        &[&token_hash(&token), &account, &b.device, &b.name.chars().take(80).collect::<String>(), &now()],
    )
    .await
    .map_err(|e| db(&e))?;
    Ok(Json(json!({ "token": token })).into_response())
}

async fn signup(State(st): State<St>, Json(b): Json<SignIn>) -> Res {
    let email = b.email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(fail(StatusCode::BAD_REQUEST, "That is not an email address."));
    }
    if b.password.chars().count() < 10 {
        return Err(fail(StatusCode::BAD_REQUEST, "Use a password of at least 10 characters."));
    }
    let pw = hash_password(&b.password).map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e))?;
    let row = st
        .query_opt(
            "INSERT INTO accounts(email,pw,created) VALUES($1,$2,$3) ON CONFLICT(email) DO NOTHING RETURNING id",
            &[&email, &pw, &now()],
        )
        .await
        .map_err(|e| db(&e))?
        .ok_or_else(|| fail(StatusCode::CONFLICT, "There is already an account for that email. Sign in instead."))?;
    session(&st, row.get(0), &b).await
}

async fn signin(State(st): State<St>, Json(b): Json<SignIn>) -> Res {
    let email = b.email.trim().to_lowercase();
    let row = st.query_opt("SELECT id, pw FROM accounts WHERE email=$1", &[&email]).await.map_err(|e| db(&e))?;
    match row {
        Some(r) if verify_password(&b.password, r.get::<_, &str>(1)) => session(&st, r.get(0), &b).await,
        _ => Err(fail(StatusCode::UNAUTHORIZED, "The email or password is not right.")),
    }
}

async fn devices(State(st): State<St>, h: HeaderMap) -> Res {
    let (account, me) = auth(&st, &h).await?;
    let rows = st
        .query("SELECT device, name, MAX(seen) FROM sessions WHERE account=$1 GROUP BY device, name ORDER BY 3 DESC", &[&account])
        .await
        .map_err(|e| db(&e))?;
    let list: Vec<Value> = rows.iter().map(|r| json!({ "device": r.get::<_, String>(0), "name": r.get::<_, String>(1), "seen": r.get::<_, i64>(2), "me": r.get::<_, String>(0) == me })).collect();
    Ok(Json(list).into_response())
}

async fn sign_out(State(st): State<St>, h: HeaderMap, Path(device): Path<String>) -> Res {
    let (account, _) = auth(&st, &h).await?;
    st.execute("DELETE FROM sessions WHERE account=$1 AND device=$2", &[&account, &device]).await.map_err(|e| db(&e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[derive(Deserialize)]
struct Change {
    entity: String,
    id: String,
    op: String,
    data: Option<String>,
    at: i64,
}

#[derive(Deserialize)]
struct Push {
    changes: Vec<Change>,
}

async fn push(State(st): State<St>, h: HeaderMap, Json(b): Json<Push>) -> Res {
    let (account, device) = auth(&st, &h).await?;
    if b.changes.len() > 2000 {
        return Err(fail(StatusCode::PAYLOAD_TOO_LARGE, "Send at most 2000 changes at a time."));
    }
    let mut last = 0i64;
    for c in &b.changes {
        if !matches!(c.op.as_str(), "put" | "delete") || c.entity.len() > 32 || c.id.len() > 200 {
            return Err(fail(StatusCode::BAD_REQUEST, "A change is not valid."));
        }
        let row = st
            .query_one(
                "INSERT INTO changes(account,entity,id,op,data,at,device) VALUES($1,$2,$3,$4,$5,$6,$7) RETURNING seq",
                &[&account, &c.entity, &c.id, &c.op, &c.data, &c.at, &device],
            )
            .await
            .map_err(|e| db(&e))?;
        last = row.get(0);
    }
    Ok(Json(json!({ "seq": last })).into_response())
}

#[derive(Deserialize)]
struct Since {
    since: Option<i64>,
}

async fn pull(State(st): State<St>, h: HeaderMap, Query(q): Query<Since>) -> Res {
    let (account, _) = auth(&st, &h).await?;
    let since = q.since.unwrap_or(0);
    let rows = st
        .query(
            "SELECT seq,entity,id,op,data,at,device FROM changes WHERE account=$1 AND seq>$2 ORDER BY seq LIMIT 1000",
            &[&account, &since],
        )
        .await
        .map_err(|e| db(&e))?;
    let changes: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({ "seq": r.get::<_, i64>(0), "entity": r.get::<_, String>(1), "id": r.get::<_, String>(2), "op": r.get::<_, String>(3),
                    "data": r.get::<_, Option<String>>(4), "at": r.get::<_, i64>(5), "device": r.get::<_, String>(6) })
        })
        .collect();
    let last = rows.last().map_or(since, |r| r.get(0));
    Ok(Json(json!({ "changes": changes, "last": last })).into_response())
}

async fn put_feed(State(st): State<St>, h: HeaderMap, Path(space): Path<String>, body: String) -> Res {
    let (account, _) = auth(&st, &h).await?;
    if !body.starts_with("BEGIN:VCALENDAR") || body.len() > 4_000_000 {
        return Err(fail(StatusCode::BAD_REQUEST, "That is not a calendar file."));
    }
    let id = new_token(16).map_err(|e| fail(StatusCode::INTERNAL_SERVER_ERROR, &e))?;
    let row = st
        .query_one(
            "INSERT INTO feeds(id,account,space,ics,updated) VALUES($1,$2,$3,$4,$5) ON CONFLICT(account,space) DO UPDATE SET ics=excluded.ics, updated=excluded.updated RETURNING id",
            &[&id, &account, &space, &body, &now()],
        )
        .await
        .map_err(|e| db(&e))?;
    Ok(Json(json!({ "path": format!("feeds/{}.ics", row.get::<_, String>(0)) })).into_response())
}

async fn delete_feed(State(st): State<St>, h: HeaderMap, Path(space): Path<String>) -> Res {
    let (account, _) = auth(&st, &h).await?;
    st.execute("DELETE FROM feeds WHERE account=$1 AND space=$2", &[&account, &space]).await.map_err(|e| db(&e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

async fn feed(State(st): State<St>, Path(file): Path<String>) -> Res {
    let id = file.strip_suffix(".ics").unwrap_or(&file);
    let row = st
        .query_opt("SELECT ics FROM feeds WHERE id=$1", &[&id])
        .await
        .map_err(|e| db(&e))?
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such calendar."))?;
    Ok(([(header::CONTENT_TYPE, "text/calendar; charset=utf-8")], row.get::<_, String>(0)).into_response())
}

#[derive(Deserialize)]
struct BookingIn {
    slug: String,
    title: String,
    tz: String,
    minutes: Vec<u16>,
    windows: Vec<Window>,
}

async fn put_booking(State(st): State<St>, h: HeaderMap, Json(b): Json<BookingIn>) -> Res {
    let (account, _) = auth(&st, &h).await?;
    if !valid_slug(&b.slug) || b.minutes.is_empty() || b.minutes.iter().any(|m| !(5..=480).contains(m)) || b.windows.len() > 500 {
        return Err(fail(StatusCode::BAD_REQUEST, "The booking page is not valid."));
    }
    let owner: Option<i64> =
        st.query_opt("SELECT account FROM booking WHERE slug=$1", &[&b.slug]).await.map_err(|e| db(&e))?.map(|r| r.get(0));
    if owner.is_some_and(|o| o != account) {
        return Err(fail(StatusCode::CONFLICT, "That link name is taken. Choose another."));
    }
    let minutes = serde_json::to_string(&b.minutes).unwrap_or_default();
    let windows = serde_json::to_string(&b.windows).unwrap_or_default();
    st.execute("DELETE FROM booking WHERE account=$1 AND slug<>$2", &[&account, &b.slug]).await.map_err(|e| db(&e))?;
    st.execute(
        "INSERT INTO booking(slug,account,title,tz,minutes,windows,updated) VALUES($1,$2,$3,$4,$5,$6,$7)
         ON CONFLICT(slug) DO UPDATE SET title=excluded.title, tz=excluded.tz, minutes=excluded.minutes, windows=excluded.windows, updated=excluded.updated",
        &[&b.slug, &account, &b.title.chars().take(100).collect::<String>(), &b.tz, &minutes, &windows, &now()],
    )
    .await
    .map_err(|e| db(&e))?;
    Ok(Json(json!({ "path": format!("book/{}", b.slug) })).into_response())
}

async fn delete_booking(State(st): State<St>, h: HeaderMap) -> Res {
    let (account, _) = auth(&st, &h).await?;
    st.execute("DELETE FROM booking WHERE account=$1", &[&account]).await.map_err(|e| db(&e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

struct Page {
    account: i64,
    title: String,
    tz: String,
    minutes: Vec<u16>,
    windows: Vec<Window>,
    taken: Vec<Taken>,
}

async fn load_page(st: &St, slug: &str) -> Result<Page, (StatusCode, String)> {
    let r = st
        .query_opt("SELECT account,title,tz,minutes,windows FROM booking WHERE slug=$1", &[&slug])
        .await
        .map_err(|e| db(&e))?
        .ok_or_else(|| fail(StatusCode::NOT_FOUND, "No such booking page."))?;
    let account: i64 = r.get(0);
    let taken = st
        .query("SELECT date,start,minutes FROM bookings WHERE account=$1", &[&account])
        .await
        .map_err(|e| db(&e))?
        .iter()
        .map(|t| Taken {
            date: t.get(0),
            start: u16::try_from(t.get::<_, i32>(1)).unwrap_or(0),
            minutes: u16::try_from(t.get::<_, i32>(2)).unwrap_or(0),
        })
        .collect();
    Ok(Page {
        account,
        title: r.get(1),
        tz: r.get(2),
        minutes: serde_json::from_str(r.get::<_, &str>(3)).unwrap_or_default(),
        windows: serde_json::from_str(r.get::<_, &str>(4)).unwrap_or_default(),
        taken,
    })
}

#[derive(Deserialize)]
struct Len {
    minutes: Option<u16>,
}

async fn book_page(State(st): State<St>, Path(slug): Path<String>, Query(q): Query<Len>) -> Res {
    let p = load_page(&st, &slug).await?;
    let m = q.minutes.filter(|m| p.minutes.contains(m)).or_else(|| p.minutes.first().copied()).unwrap_or(30);
    Ok(Html(page(&slug, &p.title, &p.tz, &p.minutes, m, &slots(&p.windows, m, &p.taken, 30))).into_response())
}

#[derive(Deserialize)]
struct Ask {
    slot: String,
    minutes: u16,
    name: String,
    email: String,
    note: Option<String>,
}

async fn book(State(st): State<St>, Path(slug): Path<String>, Form(a): Form<Ask>) -> Res {
    let p = load_page(&st, &slug).await?;
    let (date, start) = a
        .slot
        .split_once('|')
        .and_then(|(d, s)| Some((d.to_owned(), s.parse::<u16>().ok()?)))
        .ok_or_else(|| fail(StatusCode::BAD_REQUEST, "Pick a time."))?;
    let name = a.name.trim().chars().take(100).collect::<String>();
    if name.is_empty() || !valid_email(&a.email) || !p.minutes.contains(&a.minutes) {
        return Err(fail(StatusCode::BAD_REQUEST, "Fill in your name and email."));
    }
    if !slots(&p.windows, a.minutes, &p.taken, 30).iter().any(|(d, s)| *d == date && *s == start) {
        return Ok((
            StatusCode::CONFLICT,
            Html(format!(
                "<!doctype html><p>That time was just taken. <a href=\"/book/{}\">Pick another time</a>.</p>",
                esc(&slug)
            )),
        )
            .into_response());
    }
    let note: String = a.note.unwrap_or_default().chars().take(1000).collect();
    st.execute(
        "INSERT INTO bookings(account,slug,date,start,minutes,name,email,note,created) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)",
        &[&p.account, &slug, &date, &i32::from(start), &i32::from(a.minutes), &name, &a.email.trim(), &note, &now()],
    )
    .await
    .map_err(|e| db(&e))?;
    Ok(Html(thanks(&p.title, &date, start, a.minutes)).into_response())
}

async fn bookings(State(st): State<St>, h: HeaderMap) -> Res {
    let (account, _) = auth(&st, &h).await?;
    let rows = st
        .query("SELECT id,date,start,minutes,name,email,note FROM bookings WHERE account=$1 ORDER BY id", &[&account])
        .await
        .map_err(|e| db(&e))?;
    let list: Vec<Value> = rows
        .iter()
        .map(|r| {
            json!({ "id": r.get::<_, i64>(0), "date": r.get::<_, String>(1), "start": r.get::<_, i32>(2), "minutes": r.get::<_, i32>(3),
                    "name": r.get::<_, String>(4), "email": r.get::<_, String>(5), "note": r.get::<_, String>(6) })
        })
        .collect();
    Ok(Json(list).into_response())
}

async fn done_booking(State(st): State<St>, h: HeaderMap, Path(id): Path<i64>) -> Res {
    let (account, _) = auth(&st, &h).await?;
    st.execute("DELETE FROM bookings WHERE account=$1 AND id=$2", &[&account, &id]).await.map_err(|e| db(&e))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    let url = std::env::var("DATABASE_URL").context("set DATABASE_URL")?;
    let listen = std::env::var("LISTEN").unwrap_or_else(|_| "0.0.0.0:8080".to_owned());
    let (client, conn) = tokio_postgres::connect(&url, NoTls).await.context("connect to Postgres")?;
    tokio::spawn(async move {
        if let Err(e) = conn.await {
            eprintln!("database connection: {e}");
        }
        // Without its database the server cannot answer; the container restarts it.
        std::process::exit(1);
    });
    client.batch_execute(SCHEMA).await.context("create tables")?;
    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .route("/v1/signup", post(signup))
        .route("/v1/signin", post(signin))
        .route("/v1/devices", get(devices))
        .route("/v1/devices/{device}", delete(sign_out))
        .route("/v1/changes", post(push).get(pull))
        .route("/v1/feeds/{space}", put(put_feed).delete(delete_feed))
        .route("/feeds/{file}", get(feed))
        .route("/v1/booking", put(put_booking).delete(delete_booking))
        .route("/v1/bookings", get(bookings))
        .route("/v1/bookings/{id}", delete(done_booking))
        .route("/book/{slug}", get(book_page).post(book))
        .with_state(Arc::new(client));
    let listener = tokio::net::TcpListener::bind(&listen).await.with_context(|| format!("listen on {listen}"))?;
    println!("TimeStack sync server on {listen}");
    axum::serve(listener, app).await?;
    Ok(())
}
