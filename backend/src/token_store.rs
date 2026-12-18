use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use rand::Rng;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

const TOKEN_BYTES: usize = 32;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TokenMetadata {
    pub id: String,
    pub created_at: u64,
    pub created_by: String,
    pub last_used: Option<u64>,
    pub expires_at: Option<u64>,
    pub permissions: Vec<String>,
    pub status: String,
}

#[derive(Debug, Serialize)]
pub struct CreatedToken {
    pub token: String,
    pub metadata: TokenMetadata,
}

pub struct TokenStore {
    connection: Connection,
}

impl TokenStore {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, rusqlite::Error> {
        Self::from_connection(Connection::open(path)?)
    }

    pub fn in_memory() -> Result<Self, rusqlite::Error> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(connection: Connection) -> Result<Self, rusqlite::Error> {
        connection.execute_batch(
            "CREATE TABLE IF NOT EXISTS managed_tokens (
                id TEXT PRIMARY KEY NOT NULL,
                token_hash TEXT UNIQUE NOT NULL,
                created_at INTEGER NOT NULL,
                created_by TEXT NOT NULL,
                last_used INTEGER,
                expires_at INTEGER,
                permissions TEXT NOT NULL,
                revoked_at INTEGER
            );
            CREATE INDEX IF NOT EXISTS idx_managed_tokens_hash
                ON managed_tokens(token_hash);",
        )?;
        Ok(Self { connection })
    }

    pub fn create(
        &mut self,
        created_by: &str,
        expires_in_secs: Option<u64>,
        permissions: &[String],
    ) -> Result<CreatedToken, rusqlite::Error> {
        let now = unix_time();
        let expires_at = expires_in_secs
            .map(|ttl| {
                now.checked_add(ttl)
                    .ok_or_else(|| conversion_error("token expiry exceeds supported range"))
            })
            .transpose()?;
        let secret = random_secret();
        let id = random_id();
        let metadata = TokenMetadata {
            id,
            created_at: now,
            created_by: created_by.to_string(),
            last_used: None,
            expires_at,
            permissions: permissions.to_vec(),
            status: "active".to_string(),
        };
        let serialized_permissions = serde_json::to_string(permissions)
            .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;

        self.connection.execute(
            "INSERT INTO managed_tokens
                (id, token_hash, created_at, created_by, expires_at, permissions)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                metadata.id,
                hash_token(&secret),
                to_sql_integer(metadata.created_at)?,
                metadata.created_by,
                metadata.expires_at.map(to_sql_integer).transpose()?,
                serialized_permissions,
            ],
        )?;

        Ok(CreatedToken {
            token: secret,
            metadata,
        })
    }

    pub fn list(&self) -> Result<Vec<TokenMetadata>, rusqlite::Error> {
        let now = to_sql_integer(unix_time())?;
        let mut statement = self.connection.prepare(
            "SELECT id, created_at, created_by, last_used, expires_at, permissions, revoked_at
             FROM managed_tokens ORDER BY created_at DESC, id",
        )?;
        let rows = statement.query_map([], |row| {
            let permissions_json: String = row.get(5)?;
            let permissions: Vec<String> =
                serde_json::from_str(&permissions_json).map_err(|error| {
                    rusqlite::Error::FromSqlConversionFailure(
                        5,
                        rusqlite::types::Type::Text,
                        Box::new(error),
                    )
                })?;
            Ok(TokenMetadata {
                id: row.get(0)?,
                created_at: from_sql_integer(row.get(1)?)?,
                created_by: row.get(2)?,
                last_used: row
                    .get::<_, Option<i64>>(3)?
                    .map(from_sql_integer)
                    .transpose()?,
                expires_at: row
                    .get::<_, Option<i64>>(4)?
                    .map(from_sql_integer)
                    .transpose()?,
                permissions,
                status: token_status(
                    row.get::<_, Option<i64>>(6)?,
                    row.get::<_, Option<i64>>(4)?,
                    now,
                ),
            })
        })?;
        rows.collect()
    }

    pub fn revoke(&mut self, id: &str) -> Result<bool, rusqlite::Error> {
        let changed = self.connection.execute(
            "UPDATE managed_tokens SET revoked_at = COALESCE(revoked_at, ?1) WHERE id = ?2",
            params![to_sql_integer(unix_time())?, id],
        )?;
        Ok(changed != 0)
    }

    pub fn rotate(&mut self, id: &str) -> Result<Option<CreatedToken>, rusqlite::Error> {
        let now = unix_time();
        let now_sql = to_sql_integer(now)?;
        let transaction = self.connection.transaction()?;
        let old_token = transaction
            .query_row(
                "SELECT created_by, expires_at, permissions, revoked_at
                 FROM managed_tokens WHERE id = ?1",
                [id],
                |row| {
                    let permissions_json: String = row.get(2)?;
                    let permissions: Vec<String> = serde_json::from_str(&permissions_json)
                        .map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                2,
                                rusqlite::types::Type::Text,
                                Box::new(error),
                            )
                        })?;
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<i64>>(1)?,
                        permissions,
                        row.get::<_, Option<i64>>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((created_by, expires_at, permissions, revoked_at)) = old_token else {
            return Ok(None);
        };
        if revoked_at.is_some() || expires_at.is_some_and(|expiry| expiry <= now_sql) {
            return Ok(None);
        }

        let secret = random_secret();
        let new_id = random_id();
        transaction.execute(
            "INSERT INTO managed_tokens
                (id, token_hash, created_at, created_by, expires_at, permissions)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                new_id,
                hash_token(&secret),
                to_sql_integer(now)?,
                created_by,
                expires_at,
                serde_json::to_string(&permissions).map_err(|error| {
                    rusqlite::Error::ToSqlConversionFailure(Box::new(error))
                })?,
            ],
        )?;
        transaction.execute(
            "UPDATE managed_tokens SET revoked_at = ?1 WHERE id = ?2",
            params![now_sql, id],
        )?;
        transaction.commit()?;

        Ok(Some(CreatedToken {
            token: secret,
            metadata: TokenMetadata {
                id: new_id,
                created_at: now,
                created_by,
                last_used: None,
                expires_at: expires_at.map(from_sql_integer).transpose()?,
                permissions,
                status: "active".to_string(),
            },
        }))
    }

    pub fn authenticate(&mut self, token: &str) -> Result<Option<Vec<String>>, rusqlite::Error> {
        let hash = hash_token(token);
        let now = unix_time();
        let now_sql = to_sql_integer(now)?;
        let record = self
            .connection
            .query_row(
                "SELECT id, permissions, expires_at, revoked_at
                 FROM managed_tokens WHERE token_hash = ?1",
                [hash],
                |row| {
                    let permissions_json: String = row.get(1)?;
                    let permissions: Vec<String> = serde_json::from_str(&permissions_json)
                        .map_err(|error| {
                            rusqlite::Error::FromSqlConversionFailure(
                                1,
                                rusqlite::types::Type::Text,
                                Box::new(error),
                            )
                        })?;
                    Ok((
                        row.get::<_, String>(0)?,
                        permissions,
                        row.get::<_, Option<i64>>(2)?,
                        row.get::<_, Option<i64>>(3)?,
                    ))
                },
            )
            .optional()?;
        let Some((id, permissions, expires_at, revoked_at)) = record else {
            return Ok(None);
        };
        if revoked_at.is_some()
            || expires_at.is_some_and(|expiry| expiry <= now_sql)
            || !permissions
                .iter()
                .any(|permission| permission == "tunnel:connect")
        {
            return Ok(None);
        }
        self.connection.execute(
            "UPDATE managed_tokens SET last_used = ?1 WHERE id = ?2",
            params![now_sql, id],
        )?;
        Ok(Some(permissions))
    }
}

fn random_secret() -> String {
    let mut bytes = [0; TOKEN_BYTES];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn random_id() -> String {
    let mut bytes = [0; 12];
    rand::rng().fill_bytes(&mut bytes);
    format!("tok_{}", URL_SAFE_NO_PAD.encode(bytes))
}

fn hash_token(token: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

fn unix_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn token_status(revoked_at: Option<i64>, expires_at: Option<i64>, now: i64) -> String {
    if revoked_at.is_some() {
        "revoked".to_string()
    } else if expires_at.is_some_and(|expiry| expiry <= now) {
        "expired".to_string()
    } else {
        "active".to_string()
    }
}

fn to_sql_integer(value: u64) -> Result<i64, rusqlite::Error> {
    i64::try_from(value).map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn from_sql_integer(value: i64) -> Result<u64, rusqlite::Error> {
    u64::try_from(value).map_err(|error| {
        rusqlite::Error::FromSqlConversionFailure(
            0,
            rusqlite::types::Type::Integer,
            Box::new(error),
        )
    })
}

fn conversion_error(message: &'static str) -> rusqlite::Error {
    rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::other(message)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn managed_tokens_are_listed_without_secrets_and_can_be_revoked() {
        let mut store = TokenStore::in_memory().unwrap();
        let created = store
            .create("test-user", Some(60), &["tunnel:connect".to_string()])
            .unwrap();

        assert!(store.authenticate(&created.token).unwrap().is_some());
        let listed = store.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, created.metadata.id);
        assert!(listed[0].last_used.is_some());
        assert!(!serde_json::to_string(&listed[0])
            .unwrap()
            .contains(&created.token));

        assert!(store.revoke(&created.metadata.id).unwrap());
        assert!(store.authenticate(&created.token).unwrap().is_none());
        assert_eq!(store.list().unwrap()[0].status, "revoked");
    }

    #[test]
    fn rotating_a_token_revokes_the_previous_secret() {
        let mut store = TokenStore::in_memory().unwrap();
        let created = store
            .create("test-user", None, &["tunnel:connect".to_string()])
            .unwrap();
        let rotated = store.rotate(&created.metadata.id).unwrap().unwrap();

        assert!(store.authenticate(&created.token).unwrap().is_none());
        assert!(store.authenticate(&rotated.token).unwrap().is_some());
        let old_token = store
            .list()
            .unwrap()
            .into_iter()
            .find(|token| token.id == created.metadata.id)
            .unwrap();
        assert_eq!(old_token.status, "revoked");
    }

    #[test]
    fn managed_tokens_persist_and_enforce_connect_scope() {
        let path = std::env::temp_dir().join(format!("tunly-{}.sqlite3", random_id()));
        let created = {
            let mut store = TokenStore::open(&path).unwrap();
            store
                .create("test-user", None, &["tunnel:connect".to_string()])
                .unwrap()
        };
        let mut store = TokenStore::open(&path).unwrap();
        assert!(store.authenticate(&created.token).unwrap().is_some());

        let proxy_only = store
            .create("test-user", None, &["tunnel:proxy".to_string()])
            .unwrap();
        assert!(store.authenticate(&proxy_only.token).unwrap().is_none());
        drop(store);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn expired_tokens_are_rejected_and_reported() {
        let mut store = TokenStore::in_memory().unwrap();
        let created = store
            .create("test-user", Some(60), &["tunnel:connect".to_string()])
            .unwrap();
        store
            .connection
            .execute(
                "UPDATE managed_tokens SET expires_at = ?1 WHERE id = ?2",
                params![
                    to_sql_integer(unix_time().saturating_sub(1)).unwrap(),
                    created.metadata.id
                ],
            )
            .unwrap();

        assert!(store.authenticate(&created.token).unwrap().is_none());
        assert_eq!(store.list().unwrap()[0].status, "expired");
    }
}
