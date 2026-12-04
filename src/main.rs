mod app;
mod auth;
mod cards;
mod profiles;
mod wishes;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_options = SqliteConnectOptions::new()
        .filename("wishlist.sqlite3")
        .journal_mode(SqliteJournalMode::Wal)
        .create_if_missing(true);
    // Two accounts do not need a pool of competing SQLite writers.
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(db_options)
        .await?;
    sqlx::migrate!().run(&pool).await?;

    let app = app::build_app(pool);
    let listener = TcpListener::bind("127.0.0.1:3000").await?;
    eprintln!("Wishlist listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
