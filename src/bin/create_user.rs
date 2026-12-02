use argon2::{
    Argon2, PasswordHasher,
    password_hash::{SaltString, rand_core::OsRng},
};
use sqlx::{Connection, SqliteConnection, sqlite::SqliteConnectOptions};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let login = args.next().ok_or("Usage: create_user <login>")?;
    if args.next().is_some() {
        return Err("Usage: create_user <login>; enter the password only at the prompt".into());
    }
    let login = login.trim();
    if login.is_empty() || login.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err("Login must be nonempty and contain no spaces or control characters".into());
    }
    if login == "local" {
        return Err("The login 'local' is reserved for the temporary local list".into());
    }

    // Open the server's existing database, never create one in the wrong directory.
    let options = SqliteConnectOptions::new().filename("wishlist.sqlite3");
    let mut db = SqliteConnection::connect_with(&options).await?;
    sqlx::migrate!().run(&mut db).await?;

    let hash = {
        let password = rpassword::prompt_password("Password: ")?;
        if password.trim().is_empty() {
            return Err("Password must not be blank".into());
        }
        let confirmation = rpassword::prompt_password("Repeat password: ")?;
        if password != confirmation {
            return Err("Passwords do not match".into());
        }
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)?
            .to_string()
    };

    let result = sqlx::query(
        "INSERT INTO users (login, password_hash) VALUES (?, ?)
         ON CONFLICT(login) DO NOTHING",
    )
    .bind(login)
    .bind(hash)
    .execute(&mut db)
    .await?;
    if result.rows_affected() == 0 {
        return Err(
            "An account with this login already exists; its password was not changed".into(),
        );
    }
    println!("Created account: {login}");
    Ok(())
}
