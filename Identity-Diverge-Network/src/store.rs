//! The accounts, in the template's database.
//!
//! An account is one user of one issuer, GitHub or Google, written
//! `<issuer>.<id>`. What the tool keeps of one is what its issuer
//! answered its sign-in with, and every renewal since: its tokens,
//! which are the account.
//!
//! The proxy beside the program serves it Postgres in three scopes.
//! The accounts are in `Template`: every tool of this tool's template
//! keeps, and reaches, the same accounts, and a tool of another
//! template none of them. A template's id is made from its arguments,
//! and the one argument is the namespace, so **the accounts are the
//! namespace's**: two tools made with one namespace share them, and
//! two made with different ones share none. Nothing here names the
//! namespace: the database is already its own.
//!
//! # Many callers at once
//!
//! Every tool of the template, in every container of it, reads and
//! renews the same rows, and one container serves many calls at once.
//! What keeps that right, and fast:
//!
//! 1. **A token that is good is read with no lock.** One `select` of
//!    one row, by its key, and no transaction. Any number of calls
//!    read at once, and none waits for another. This is nearly every
//!    call: a token is renewed once in its life.
//! 2. **A renewal is one at a time, for one account.** Inside this
//!    program, by a lock of the account's own, held in memory: the
//!    others wait holding nothing, not even a connection. Between
//!    programs, by the row's own lock, `for update`. Accounts do not
//!    wait for one another.
//! 3. **Whoever waited reads again before renewing.** The one before
//!    it has just renewed, so it finds a good token and renews
//!    nothing. A refresh token is spent once, by one caller.
//! 4. **A renewal runs to its end, whoever asked for it.** It is a
//!    task of its own, so a caller that goes away part way leaves it
//!    running: a refresh token spent at the issuer is never left
//!    unwritten here.
//! 5. **Nothing is remembered here between calls.** No token is
//!    cached in memory: another container may have removed the
//!    account, or signed it in again, a moment ago, and the row is
//!    what says so. The read of rule 1 is the price, and it is small
//!    beside the request the token is for.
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

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use diverge_sdk::container_proxy::inside::{Client, Scope};
use diverge_sdk::identity_diverge_network::{self, Error, Issuer, SERVICE, Tokens, Which};

use crate::page::{self, Asked};
use futures_util::future::join_all;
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

/// How many connections the pool has at most. A read takes one for
/// one statement. A renewal holds one while its issuer is asked, one
/// for each account being renewed at that moment.
const CONNECTIONS: u32 = 16;

/// How many times the table is ensured before giving up. Two programs
/// that make the same table at the same instant can have one of them
/// refused, though each said `if not exists`; asked again, it finds
/// the table there.
const ENSURED: usize = 3;

/// An account's key: its issuer's name, and its id there.
type Key = (String, String);

/// The pool, made and the table ensured on first use, and the
/// accounts being renewed in this program now. A failure to make the
/// pool leaves nothing behind, so the next use tries again.
#[derive(Default)]
pub struct Store {
    pool: OnceCell<PgPool>,
    /// One lock for each account that is being renewed, or waited on,
    /// now. An account nobody is renewing has none.
    renewing: Renewing,
}

/// The accounts being renewed in this program, each with its lock.
type Renewing = Arc<std::sync::Mutex<HashMap<Key, Arc<tokio::sync::Mutex<()>>>>>;

/// The lock of the account `key`, for a renewal in this program: the
/// one it has, or a new one.
fn turn(renewing: &Renewing, key: &Key) -> Arc<tokio::sync::Mutex<()>> {
    renewing.lock().unwrap_or_else(std::sync::PoisonError::into_inner).entry(key.clone()).or_default().clone()
}

/// The lock `turn` of the account `key` is done with. It is forgotten
/// where nobody else holds or waits for it: every clone is made under
/// the map's lock, so two holders, the map and this caller, is nobody
/// else.
fn done(renewing: &Renewing, key: &Key, turn: Arc<tokio::sync::Mutex<()>>) {
    let mut renewing = renewing.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if Arc::strong_count(&turn) <= 2 {
        renewing.remove(key);
    }
}

/// A token, good now, and when it stops being.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Granted {
    /// The token.
    pub token: String,
    /// When it expires, in seconds since 1970, or `None` for one that
    /// does not: GitHub's.
    pub expires: Option<i64>,
}

/// Why no token was had.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// No such account is kept.
    NotKept(String),
    /// The account is signed out at its issuer: it is signed in again.
    SignedOut(String),
    /// Anything else: the database, or the issuer, could not be asked.
    Failed(String),
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Refused::NotKept(account) => write!(f, "no account {account} is kept"),
            Refused::SignedOut(account) => write!(f, "the account {account} is signed out at its issuer: sign it in again"),
            Refused::Failed(why) => f.write_str(why),
        }
    }
}

/// When the token, `which` of the two, of `tokens` expires. The access
/// token's is what its issuer said, and `None` where it said none. The
/// ID token's is its own `exp`, read from it.
fn expires(tokens: &Tokens, which: Which) -> Option<i64> {
    match which {
        Which::Access => tokens.access_expires,
        Which::Id => {
            use base64::Engine as _;
            let payload = tokens.id_token.as_deref()?.split('.').nth(1)?;
            let claims: serde_json::Value = serde_json::from_slice(&base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
            claims.get("exp")?.as_i64()
        }
    }
}

/// The token, `which` of the two, of `tokens`, where it is good now,
/// with when it expires.
fn granted(tokens: &Tokens, which: Which) -> Option<Granted> {
    tokens.good(which, now()).map(|token| Granted { token: token.to_string(), expires: expires(tokens, which) })
}

/// An account's tokens, read from its row.
fn tokens(row: &sqlx::postgres::PgRow) -> Result<Tokens, sqlx::Error> {
    Ok(Tokens { access_token: row.try_get("access_token")?, access_expires: row.try_get("access_expires")?, refresh_token: row.try_get("refresh_token")?, id_token: row.try_get("id_token")? })
}

impl Store {
    /// The pool, through the proxy's loopback pgwire.
    async fn pool(&self, client: &Client) -> Result<&PgPool, String> {
        self.pool
            .get_or_try_init(|| async {
                let pool = PgPoolOptions::new().max_connections(CONNECTIONS).connect(&client.postgres_url(Scope::Template)).await?;
                let mut attempt = 1;
                loop {
                    let ensured = async {
                        for statement in STATEMENTS {
                            sqlx::query(statement).execute(&pool).await?;
                        }
                        Ok::<_, sqlx::Error>(())
                    };
                    match ensured.await {
                        Ok(()) => break,
                        Err(error) if attempt == ENSURED => return Err(error),
                        Err(_) => attempt += 1,
                    }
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
        // Every account of the page with no username kept is asked at
        // once, not one after another.
        let learned = join_all(accounts.iter().map(|account| async move {
            match (&account.username, identity_diverge_network::issuer(&account.issuer)) {
                (None, Ok(issuer)) => self.learn(client, http, issuer, &account.id).await.ok().flatten(),
                _ => None,
            }
        }))
        .await;
        for (account, learned) in accounts.iter_mut().zip(learned) {
            if account.username.is_none() {
                account.username = learned;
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
    /// good to use now, and when it expires. See
    /// [Many callers at once](self). In order:
    ///
    /// 1. **The row is read, with no lock.** A token still good is
    ///    answered as it is. An account that is not kept is the
    ///    failure.
    /// 2. **Any other waits its turn in this program**, holding
    ///    nothing, and then its turn in the store. From here on it is
    ///    a task of its own, which ends when the renewal has, whether
    ///    or not its caller is still there.
    /// 3. **In the store's turn the row is read again, locked.** A
    ///    token good by now, renewed by whoever was before, is
    ///    answered, and nothing is renewed.
    /// 4. **Otherwise it is renewed**, the row written and the lock let
    ///    go, before the token is answered: no lock is held during the
    ///    request the token is for.
    /// 5. **Signed out.** A renewal the issuer refuses, and one that
    ///    answers a token no better, leave the row as it was, and say
    ///    the account is signed out.
    pub async fn granted(&self, client: &Client, http: &reqwest::Client, issuer: &'static Issuer, id: &str, which: Which) -> Result<Granted, Refused> {
        let pool = self.pool(client).await.map_err(Refused::Failed)?;
        // Rule 1.
        let row = sqlx::query("select access_token, access_expires, refresh_token, id_token from accounts where issuer = $1 and id = $2").bind(issuer.name).bind(id).fetch_optional(pool).await.map_err(|error| Refused::Failed(failed(error)))?;
        let row = row.ok_or_else(|| Refused::NotKept(format!("{}.{id}", issuer.name)))?;
        if let Some(granted) = granted(&tokens(&row).map_err(|error| Refused::Failed(failed(error)))?, which) {
            return Ok(granted);
        }
        // Rule 2.
        let (renewing, pool, http, id) = (Arc::clone(&self.renewing), pool.clone(), http.clone(), id.to_string());
        let renewal = tokio::spawn(async move {
            let key: Key = (issuer.name.to_string(), id.clone());
            let turn = turn(&renewing, &key);
            let renewed = {
                let _held = turn.lock().await;
                renew(&pool, &http, issuer, &id, which).await
            };
            done(&renewing, &key, turn);
            renewed
        });
        renewal.await.map_err(|error| Refused::Failed(format!("the renewal of the account did not end: {error}")))?
    }

    /// The token alone: [`granted`](Self::granted), for a caller here
    /// that uses it at once.
    pub async fn token(&self, client: &Client, http: &reqwest::Client, issuer: &'static Issuer, id: &str, which: Which) -> Result<String, String> {
        self.granted(client, http, issuer, id, which).await.map(|granted| granted.token).map_err(|refused| refused.to_string())
    }

    /// The account whose username is `username`: its issuer's name
    /// and its id there, or `None` where no account kept has it. An
    /// account whose username is not kept yet may have set this one
    /// since, so where no row has it, each such account is asked, all
    /// at once, and the rows read again.
    pub async fn named(&self, client: &Client, http: &reqwest::Client, username: &str) -> Result<Option<Key>, String> {
        let pool = self.pool(client).await?;
        let find = || async {
            let row = sqlx::query("select issuer, id from accounts where username = $1").bind(username).fetch_optional(pool).await.map_err(failed)?;
            row.map(|row| Ok::<Key, sqlx::Error>((row.try_get("issuer")?, row.try_get("id")?))).transpose().map_err(failed)
        };
        if let Some(found) = find().await? {
            return Ok(Some(found));
        }
        let unnamed = sqlx::query("select issuer, id from accounts where username is null").fetch_all(pool).await.map_err(failed)?;
        let unnamed: Vec<Key> = unnamed.iter().map(|row| Ok::<Key, sqlx::Error>((row.try_get("issuer")?, row.try_get("id")?))).collect::<Result<_, _>>().map_err(failed)?;
        if unnamed.is_empty() {
            return Ok(None);
        }
        join_all(unnamed.iter().map(|(issuer, id)| async move {
            if let Ok(issuer) = identity_diverge_network::issuer(issuer) {
                let _ = self.learn(client, http, issuer, id).await;
            }
        }))
        .await;
        find().await
    }
}

/// The store's turn at renewing the account `id` at `issuer`: rules 3
/// to 5 of [`Store::token`]. One transaction, the row locked in it,
/// which is what holds another program off: of two that find a token
/// expired, one renews it and the other waits, and reads what the
/// first wrote.
async fn renew(pool: &PgPool, http: &reqwest::Client, issuer: &Issuer, id: &str, which: Which) -> Result<Granted, Refused> {
    let account = format!("{}.{id}", issuer.name);
    let failed = |error: sqlx::Error| Refused::Failed(failed(error));
    let mut transaction = pool.begin().await.map_err(failed)?;
    // Rule 3.
    let row = sqlx::query("select access_token, access_expires, refresh_token, id_token from accounts where issuer = $1 and id = $2 for update")
        .bind(issuer.name)
        .bind(id)
        .fetch_optional(&mut *transaction)
        .await
        .map_err(failed)?
        .ok_or_else(|| Refused::NotKept(account.clone()))?;
    let mut tokens = tokens(&row).map_err(failed)?;
    if let Some(granted) = granted(&tokens, which) {
        // Ended here, and not left to end by itself: the lock is let
        // go before the token is answered.
        transaction.rollback().await.map_err(failed)?;
        return Ok(granted);
    }
    // Rules 4 and 5.
    tokens.renew(http, issuer, now()).await.map_err(|error| match error {
        Error::Refused { .. } => Refused::SignedOut(account.clone()),
        error => Refused::Failed(format!("the account {account} could not be renewed at its issuer: {error}")),
    })?;
    let granted = granted(&tokens, which).ok_or_else(|| Refused::SignedOut(account.clone()))?;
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
    Ok(granted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_account_being_renewed_has_one_lock_and_one_that_is_not_has_none() {
        let store = Store::default();
        let key: Key = ("github".to_string(), "12345".to_string());
        let other: Key = ("google".to_string(), "9".to_string());
        // Two callers for one account share its lock; another account has its own.
        let renewing = &store.renewing;
        let (first, second, third) = (turn(renewing, &key), turn(renewing, &key), turn(renewing, &other));
        assert!(Arc::ptr_eq(&first, &second));
        assert!(!Arc::ptr_eq(&first, &third));
        let held = |store: &Store| store.renewing.lock().expect("the map").len();
        assert_eq!(held(&store), 2);
        // While another holds or waits for it, the lock is kept.
        done(renewing, &key, first);
        assert_eq!(held(&store), 2);
        // The last one done with it forgets it.
        done(renewing, &key, second);
        assert_eq!(held(&store), 1);
        done(renewing, &other, third);
        assert_eq!(held(&store), 0);
    }

    #[test]
    fn a_token_says_when_it_expires() {
        use base64::Engine as _;
        let far = now() + 3600;
        // An access token expires when its issuer said, or never.
        let github = Tokens { access_token: Some("gho_x".to_string()), access_expires: None, refresh_token: None, id_token: None };
        assert_eq!(granted(&github, Which::Access), Some(Granted { token: "gho_x".to_string(), expires: None }));
        let expiring = Tokens { access_expires: Some(far), ..github.clone() };
        assert_eq!(granted(&expiring, Which::Access).expect("good").expires, Some(far));
        // An ID token expires at its own `exp`.
        let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(format!("{{\"sub\":\"1\",\"exp\":{far}}}"));
        let google = Tokens { access_token: None, access_expires: None, refresh_token: None, id_token: Some(format!("e30.{payload}.sig")) };
        assert_eq!(granted(&google, Which::Id).expect("good").expires, Some(far));
        // One that has expired is not good.
        let past = Tokens { access_expires: Some(now() - 10), ..github };
        assert_eq!(granted(&past, Which::Access), None);
    }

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
