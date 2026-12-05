use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let login = args.next().ok_or("Usage: delete_user <login>")?;
    if args.next().is_some() || login.trim().is_empty() {
        return Err("Usage: delete_user <login>".into());
    }

    let options = SqliteConnectOptions::new().filename("wishlist.sqlite3");
    let mut db = SqliteConnection::connect_with(&options).await?;
    sqlx::migrate!().run(&mut db).await?;
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM wishes WHERE owner_id IN (SELECT id FROM users WHERE login = ?)")
        .bind(login.trim())
        .execute(&mut *tx)
        .await?;
    let result = sqlx::query("DELETE FROM users WHERE login = ?")
        .bind(login.trim())
        .execute(&mut *tx)
        .await?;
    if result.rows_affected() == 0 {
        return Err("Account not found".into());
    }
    tx.commit().await?;
    println!("Deleted account and its data: {}", login.trim());
    Ok(())
}
