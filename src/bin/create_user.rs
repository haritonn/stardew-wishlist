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
    check_account_available(&mut db, login).await?;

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

    insert_account(&mut db, login, &hash).await?;
    println!("Created account: {login}");
    Ok(())
}

const ACCOUNT_LIMIT_ERROR: &str = "account limit reached: maximum 2 users";
const ACCOUNT_LIMIT_MESSAGE: &str =
    "Creating account is unavailable: application already has 2 accounts.";
const DUPLICATE_MESSAGE: &str =
    "An account with this login already exists; its password was not changed";

type AccountResult = Result<(), Box<dyn std::error::Error>>;

async fn check_account_available(db: &mut SqliteConnection, login: &str) -> AccountResult {
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM users WHERE login = ?)")
        .bind(login)
        .fetch_one(&mut *db)
        .await?;
    if exists {
        return Err(DUPLICATE_MESSAGE.into());
    }
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(db)
        .await?;
    if count >= 2 {
        return Err(ACCOUNT_LIMIT_MESSAGE.into());
    }
    Ok(())
}

async fn insert_account(db: &mut SqliteConnection, login: &str, hash: &str) -> AccountResult {
    // The preflight check is only for UX. The trigger enforces the limit even
    // if another administrator creates an account while the password is typed.
    let result = sqlx::query(
        "INSERT INTO users (login, password_hash) VALUES (?, ?)
         ON CONFLICT(login) DO NOTHING",
    )
    .bind(login)
    .bind(hash)
    .execute(db)
    .await
    .map_err(|error| -> Box<dyn std::error::Error> {
        if error
            .as_database_error()
            .is_some_and(|error| error.message() == ACCOUNT_LIMIT_ERROR)
        {
            ACCOUNT_LIMIT_MESSAGE.into()
        } else {
            Box::new(error)
        }
    })?;
    if result.rows_affected() == 0 {
        return Err(DUPLICATE_MESSAGE.into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn preflight_and_racing_insert_report_account_limit() {
        let mut db = SqliteConnection::connect("sqlite::memory:").await.unwrap();
        sqlx::migrate!().run(&mut db).await.unwrap();
        check_account_available(&mut db, "one").await.unwrap();
        insert_account(&mut db, "one", "original-hash")
            .await
            .unwrap();
        // Both administrators can pass preflight while there is one free slot.
        check_account_available(&mut db, "two").await.unwrap();
        check_account_available(&mut db, "three").await.unwrap();
        insert_account(&mut db, "two", "hash").await.unwrap();
        assert_eq!(
            check_account_available(&mut db, "three")
                .await
                .unwrap_err()
                .to_string(),
            ACCOUNT_LIMIT_MESSAGE
        );
        assert_eq!(
            insert_account(&mut db, "three", "hash")
                .await
                .unwrap_err()
                .to_string(),
            ACCOUNT_LIMIT_MESSAGE
        );
        // Re-running create_user for an existing login still gives the specific
        // duplicate message, even when both slots are occupied.
        assert_eq!(
            check_account_available(&mut db, "one")
                .await
                .unwrap_err()
                .to_string(),
            DUPLICATE_MESSAGE
        );
        let hash: String =
            sqlx::query_scalar("SELECT password_hash FROM users WHERE login = 'one'")
                .fetch_one(&mut db)
                .await
                .unwrap();
        assert_eq!(hash, "original-hash");
    }
}
