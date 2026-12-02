mod cards;
mod routes;
use sqlx::{SqlitePool, sqlite::SqliteConnectOptions};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_options = SqliteConnectOptions::new()
        .filename("wishlist.sqlite3")
        .create_if_missing(true);
    let pool = SqlitePool::connect_with(db_options).await?;
    sqlx::migrate!().run(&pool).await?;
    // let id = sqlx::query_scalar(
    //     "
    //     INSERT INTO users (login) VALUES (?)
    //     ON CONFLICT(login) DO UPDATE SET login = excluded.login
    //     RETURNING id",
    // )
    // .bind("local")
    // .fetch_one(&pool)
    // .await?;

    let app = routes::build_app(pool);
    let listener = TcpListener::bind("127.0.0.1:3000").await?;
    axum::serve(listener, app).await?;
    Ok(())
}
