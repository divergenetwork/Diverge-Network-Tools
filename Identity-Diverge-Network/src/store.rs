//! The accounts, in the image's database.
//!
//! An account is one user of one issuer, GitHub or Google, written
//! `<issuer>.<id>`. What the tool keeps of one is what its issuer
//! answered its sign-in with, and every renewal since: its tokens,
//! which are the account.
//!
//! The proxy beside the program serves it Postgres in three scopes.
//! The accounts are in `Image`: every tool of this image on the daemon
//! keeps, and reaches, the same accounts.
//!
//! The rules of an account's username at `identity.diverge.network`,
//! which is the first part of every subject of its and its namespace
//! at the registry:
//!
//! 1. **Kept once learned.** A row's `username` is null until
//!    `identity.diverge.network` says the account has one, and is not
//!    asked for again once it does: a username never changes.
//! 2. **Learned by asking, as the account.** An account that cannot
//!    be asked, being signed out at its issuer, keeps the null it has,
//!    and is asked again the next time.

use std::time::{SystemTime, UNIX_EPOCH};

use diverge_sdk::container_proxy::inside::{Client, Scope};
use diverge_sdk::identity_diverge_network::{self, Error, Issuer, SERVICE, Tokens, Which};

use crate::page::{self, Asked};
use serde::Serialize;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row as _};
use tokio::sync::OnceCell;

/// Every statement that makes the table, in order; each `if not
/// exists`, so ensuring it again changes nothing. The four token
/// columns are the SDK's [`Tokens`], member for member.
const STATEMENTS: [&str; 1] = ["create table if not exists accounts (
        issuer text not null,
        id text not null,
        access_token text,
        access_expires bigint,
        refresh_token text,
        id_token text,
        username text,
        added timestamptz not null default now(),
        primary key (issuer, id)
    )"];

/// One account, as the tool lists it: no token.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    /// The account, written `<issuer>.<id>`: what a caller names it
    /// by.
    pub account: String,
    /// Its issuer's name: `github` or `google`.
    pub issuer: String,
    /// Its id at that issuer.
    pub id: String,
    /// Its username at `identity.diverge.network`, or null where it
    /// has set none, or could not be asked.
    pub username: Option<String>,
    /// When it was first signed in here, in seconds since 1970.
    pub added: i64,
}

/// Now, in seconds since the Unix epoch.
fn now() -> i64 {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map(|since| since.as_secs()).unwrap_or(0);
    i64::try_from(seconds).unwrap_or(i64::MAX)
}

/// An account's issuer and its id there, from `<issuer>.<id>`, as a
/// caller names one. The id is everything after the first period.
pub fn named(account: &str) -> Result<(&str, &str), String> {
    match account.split_once('.') {
        Some((issuer, id)) if !issuer.is_empty() && !id.is_empty() => Ok((issuer, id)),
        _ => Err(format!("`account` is `<issuer>.<id>`, as `github.12345` is, and {account:?} is not")),
    }
}

/// A failure of the database, said.
fn failed(error: sqlx::Error) -> String {
    format!("the accounts could not be reached: {error}")
}

/// The pool, made and the table ensured on first use. A failure
/// leaves nothing behind, so the next use tries again.
#[derive(Default)]
pub struct Store {
    pool: OnceCell<PgPool>,
}

impl Store {
    /// The pool, through the proxy's loopback pgwire.
    async fn pool(&self, client: &Client) -> Result<&PgPool, String> {
        self.pool
            .get_or_try_init(|| async {
                let pool = PgPoolOptions::new().max_connections(4).connect(&client.postgres_url(Scope::Image)).await?;
                for statement in STATEMENTS {
                    sqlx::query(statement).execute(&pool).await?;
                }
                Ok(pool)
            })
            .await
            .map_err(failed)
    }

    /// Every account kept, by issuer and then id, as the rows have
    /// them: no token is read, and nobody is asked.
    async fn rows(&self, client: &Client) -> Result<Vec<Account>, String> {
        let rows = sqlx::query("select issuer, id, username, extract(epoch from added)::bigint as added from accounts order by issuer, id").fetch_all(self.pool(client).await?).await.map_err(failed)?;
        rows.iter()
            .map(|row| {
                let (issuer, id): (String, String) = (row.try_get("issuer")?, row.try_get("id")?);
                Ok(Account { account: format!("{issuer}.{id}"), issuer, id, username: row.try_get("username")?, added: row.try_get("added")? })
            })
            .collect::<Result<_, sqlx::Error>>()
            .map_err(failed)
    }

    /// The page of the accounts kept that is `asked` for, sorted by
    /// `account`, each with its username, and whether there are
    /// accounts before the page and after it. One of the page whose
    /// username is not kept yet is asked for it: rule 2. That one
    /// could not be asked is no failure of the list.
    pub async fn list(&self, client: &Client, http: &reqwest::Client, asked: Asked<'_>) -> Result<(Vec<Account>, bool, bool), String> {
        let mut accounts = self.rows(client).await?;
        accounts.sort_by(|a, b| a.account.cmp(&b.account));
        let (mut accounts, more_before, more_after) = page::cut(accounts, asked, |sorted, cursor| page::by_key(sorted, cursor, |account| &account.account))?;
        for account in &mut accounts {
            if account.username.is_none()
                && let Ok(issuer) = identity_diverge_network::issuer(&account.issuer)
            {
                account.username = self.learn(client, http, issuer, &account.id).await.ok().flatten();
            }
        }
        Ok((accounts, more_before, more_after))
    }

    /// Keep the account `id` at `issuer`, with `tokens`: a new row, or,
    /// for an account signed in again, the row it has, its tokens
    /// replaced by these and its username kept.
    pub async fn add(&self, client: &Client, issuer: &Issuer, id: &str, tokens: &Tokens) -> Result<(), String> {
        sqlx::query(
            "insert into accounts (issuer, id, access_token, access_expires, refresh_token, id_token)
             values ($1, $2, $3, $4, $5, $6)
             on conflict (issuer, id) do update
             set access_token = excluded.access_token, access_expires = excluded.access_expires,
                 refresh_token = excluded.refresh_token, id_token = excluded.id_token",
        )
        .bind(issuer.name)
        .bind(id)
        .bind(&tokens.access_token)
        .bind(tokens.access_expires)
        .bind(&tokens.refresh_token)
        .bind(&tokens.id_token)
        .execute(self.pool(client).await?)
        .await
        .map_err(failed)?;
        Ok(())
    }

    /// Forget the account `id` at `issuer`: whether there was one. Its
    /// tokens are deleted here and ended nowhere: the account's own
    /// sign-in at its issuer stands until it is ended there, what it
    /// signed in elsewhere stays signed in, and its username is its
    /// own still.
    pub async fn remove(&self, client: &Client, issuer: &str, id: &str) -> Result<bool, String> {
        let removed = sqlx::query("delete from accounts where issuer = $1 and id = $2").bind(issuer).bind(id).execute(self.pool(client).await?).await.map_err(failed)?;
        Ok(removed.rows_affected() > 0)
    }

    /// The username of the account `id` at `issuer`: the one kept, or,
    /// where none is kept yet, the one it is asked for now. `None`
    /// where it has set none. An account that is not kept is the
    /// failure.
    pub async fn username(&self, client: &Client, http: &reqwest::Client, issuer: &'static Issuer, id: &str) -> Result<Option<String>, String> {
        let row = sqlx::query("select username from accounts where issuer = $1 and id = $2").bind(issuer.name).bind(id).fetch_optional(self.pool(client).await?).await.map_err(failed)?;
        let row = row.ok_or_else(|| format!("no account {}.{id} is kept", issuer.name))?;
        match row.try_get::<Option<String>, _>("username").map_err(failed)? {
            Some(username) => Ok(Some(username)),
            None => self.learn(client, http, issuer, id).await,
        }
    }

    /// Ask `identity.diverge.network` the username of the account `id`
    /// at `issuer`, as the account, and keep it where it has one:
    /// rules 1 and 2. `None` where the account has set none.
    pub async fn learn(&self, client: &Client, http: &reqwest::Client, issuer: &'static Issuer, id: &str) -> Result<Option<String>, String> {
        let token = self.token(client, http, issuer, id, issuer.presents).await?;
        let username = identity_diverge_network::username(http, SERVICE, issuer, &token).await.map_err(|error| format!("identity.diverge.network could not be asked the username: {error}"))?;
        if let Some(username) = &username {
            sqlx::query("update accounts set username = $3 where issuer = $1 and id = $2").bind(issuer.name).bind(id).bind(username).execute(self.pool(client).await?).await.map_err(failed)?;
        }
        Ok(username)
    }

    /// Set the username of the account `id` at `issuer`, at
    /// `identity.diverge.network`, as the account, and keep it. Once:
    /// a username is never changed, and never given up. The rules:
    ///
    /// 1. An account that has one already is refused, with the one it
    ///    has, which is kept.
    /// 2. A username that is another account's, or that nobody may
    ///    have, is refused.
    /// 3. One that may be no username is refused, with the rule as
    ///    `identity.diverge.network` says it.
    pub async fn set_username(&self, client: &Client, http: &reqwest::Client, issuer: &'static Issuer, id: &str, username: &str) -> Result<String, String> {
        let account = format!("{}.{id}", issuer.name);
        let token = self.token(client, http, issuer, id, issuer.presents).await?;
        let set = match identity_diverge_network::set_username(http, SERVICE, issuer, &token, username).await {
            Ok(set) => set,
            Err(Error::Service { code, description, .. }) => {
                return Err(match code.as_str() {
                    // Rule 1.
                    "username_set" => match self.learn(client, http, issuer, id).await {
                        Ok(Some(has)) => format!("the account {account} already has the username {has}, and a username never changes"),
                        _ => format!("the account {account} already has a username, and a username never changes"),
                    },
                    // Rule 2.
                    "username_taken" => format!("the username {username} is taken: choose another"),
                    // Rule 3.
                    "invalid_request" => format!("{username:?} may not be a username: {}", description.unwrap_or(code)),
                    _ => format!("identity.diverge.network refused, `{code}`: {}", description.unwrap_or_default()),
                });
            }
            Err(error) => return Err(format!("identity.diverge.network could not be asked to set the username: {error}")),
        };
        sqlx::query("update accounts set username = $3 where issuer = $1 and id = $2").bind(issuer.name).bind(id).bind(&set).execute(self.pool(client).await?).await.map_err(failed)?;
        Ok(set)
    }

    /// The token, `which` of the two, of the account `id` at `issuer`,
    /// good to use now. One transaction, the row locked in it. In
    /// order:
    ///
    /// 1. **The row is read, and locked**, `for update`: of two calls
    ///    that find a token expired, one renews it and the other
    ///    waits, and reads what the first wrote.
    /// 2. **A token still good is answered** as it is.
    /// 3. **Any other is renewed**, the row written and the
    ///    transaction committed, before the token is answered: the
    ///    lock is let go before the request the token is for.
    /// 4. **Signed out.** A renewal the issuer refuses, and one that
    ///    answers a token no better, leave the row as it was, and say
    ///    the account is signed out.
    pub async fn token(&self, client: &Client, http: &reqwest::Client, issuer: &Issuer, id: &str, which: Which) -> Result<String, String> {
        let account = format!("{}.{id}", issuer.name);
        let signed_out = || format!("the account {account} is signed out at its issuer: sign it in again");
        let mut transaction = self.pool(client).await?.begin().await.map_err(failed)?;
        // Rule 1.
        let row = sqlx::query("select access_token, access_expires, refresh_token, id_token from accounts where issuer = $1 and id = $2 for update")
            .bind(issuer.name)
            .bind(id)
            .fetch_optional(&mut *transaction)
            .await
            .map_err(failed)?
            .ok_or_else(|| format!("no account {account} is kept"))?;
        let read = |column: &str| row.try_get::<Option<String>, _>(column).map_err(failed);
        let mut tokens = Tokens { access_token: read("access_token")?, access_expires: row.try_get("access_expires").map_err(failed)?, refresh_token: read("refresh_token")?, id_token: read("id_token")? };
        // Rule 2.
        if let Some(token) = tokens.good(which, now()) {
            return Ok(token.to_string());
        }
        // Rules 3 and 4.
        tokens.renew(http, issuer, now()).await.map_err(|error| match error {
            Error::Refused { .. } => signed_out(),
            error => format!("the account {account} could not be renewed at its issuer: {error}"),
        })?;
        let token = tokens.good(which, now()).map(str::to_string).ok_or_else(signed_out)?;
        sqlx::query("update accounts set access_token = $3, access_expires = $4, refresh_token = $5, id_token = $6 where issuer = $1 and id = $2")
            .bind(issuer.name)
            .bind(id)
            .bind(&tokens.access_token)
            .bind(tokens.access_expires)
            .bind(&tokens.refresh_token)
            .bind(&tokens.id_token)
            .execute(&mut *transaction)
            .await
            .map_err(failed)?;
        transaction.commit().await.map_err(failed)?;
        Ok(token)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_with_no_username_says_null() {
        let account = Account { account: "github.12345".to_string(), issuer: "github".to_string(), id: "12345".to_string(), username: None, added: 7 };
        assert_eq!(serde_json::to_value(&account).expect("JSON"), serde_json::json!({ "account": "github.12345", "issuer": "github", "id": "12345", "username": null, "added": 7 }));
    }

    #[test]
    fn an_account_is_its_issuer_and_its_id() {
        assert_eq!(named("github.12345"), Ok(("github", "12345")));
        assert_eq!(named("google.1.2"), Ok(("google", "1.2")));
        for account in ["github", "github.", ".12345", ""] {
            assert!(named(account).is_err(), "{account}");
        }
    }
}
