use rusqlite::{Connection, OptionalExtension, params};

use crate::db::{new_id, now};
use crate::error::{ApiError, ApiResult};

/// Leaves out characters that are easily confused when read aloud or copied by hand:
/// 0/O, 1/I/L, 5/S, 2/Z and 8/B are each reduced to at most one of the pair.
const ALPHABET: &[u8] = b"ACDEFGHJKMNPQRTUVWXY2345679";

const SETUP_NOTE: &str = "first-run setup";

const USABLE: &str = "revoked_at IS NULL
    AND (expires_at IS NULL OR expires_at > ?2)
    AND (max_uses IS NULL OR uses < max_uses)";

pub struct Invite {
    pub code: String,
    pub note: Option<String>,
    pub uses: i64,
    pub max_uses: Option<i64>,
    pub status: &'static str,
}

/// "abcd-efgh" and "ABCDEFGH" are the same code.
pub fn normalize(raw: &str) -> String {
    raw.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_uppercase()
}

/// Random characters from the unambiguous alphabet. Bytes past the largest multiple of
/// its length are discarded, which keeps every character equally likely.
pub fn random_code(length: usize) -> ApiResult<String> {
    let limit = 256 - 256 % ALPHABET.len();
    let mut code = String::with_capacity(length);
    while code.len() < length {
        let mut byte = [0u8];
        getrandom::fill(&mut byte).map_err(ApiError::internal)?;
        let value = usize::from(byte[0]);
        if value < limit {
            code.push(char::from(ALPHABET[value % ALPHABET.len()]));
        }
    }
    Ok(code)
}

pub fn create(
    conn: &Connection,
    note: Option<&str>,
    max_uses: Option<u32>,
    expires_at: Option<i64>,
) -> ApiResult<String> {
    let code = format!("{}-{}", random_code(4)?, random_code(4)?);
    conn.execute(
        "INSERT INTO invite_codes (id, code, code_normalized, note, max_uses, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![new_id(), code, normalize(&code), note, max_uses, expires_at, now()],
    )?;
    Ok(code)
}

/// One message for unknown, revoked, expired and used up, so that a stranger cannot
/// probe for codes that exist.
fn invalid() -> ApiError {
    ApiError::field("inviteCode", "That invitation code is not valid.")
}

pub fn find_usable(conn: &Connection, normalized: &str) -> ApiResult<String> {
    conn.query_row(
        &format!("SELECT id FROM invite_codes WHERE code_normalized = ?1 AND {USABLE}"),
        params![normalized, now()],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(invalid)
}

/// Uses the code once and returns its id. Checking and counting in one statement means
/// two registrations cannot both take the last use.
pub fn claim(conn: &Connection, normalized: &str) -> ApiResult<String> {
    conn.query_row(
        &format!(
            "UPDATE invite_codes SET uses = uses + 1
             WHERE code_normalized = ?1 AND {USABLE} RETURNING id"
        ),
        params![normalized, now()],
        |row| row.get(0),
    )
    .optional()?
    .ok_or_else(invalid)
}

pub fn revoke(conn: &Connection, code: &str) -> ApiResult<()> {
    let changed = conn.execute(
        "UPDATE invite_codes SET revoked_at = coalesce(revoked_at, ?2) WHERE code_normalized = ?1",
        params![normalize(code), now()],
    )?;
    if changed == 0 {
        Err(ApiError::not_found("There is no such invitation code."))
    } else {
        Ok(())
    }
}

pub fn list(conn: &Connection) -> ApiResult<Vec<Invite>> {
    let mut statement = conn.prepare(
        "SELECT code, note, uses, max_uses,
                CASE WHEN revoked_at IS NOT NULL THEN 'revoked'
                     WHEN expires_at <= ?1 THEN 'expired'
                     WHEN uses >= max_uses THEN 'used up'
                     ELSE 'active' END
         FROM invite_codes ORDER BY created_at",
    )?;
    let rows = statement.query_map([now()], |row| {
        Ok(Invite {
            code: row.get(0)?,
            note: row.get(1)?,
            uses: row.get(2)?,
            max_uses: row.get(3)?,
            status: match row.get_ref(4)?.as_str()? {
                "revoked" => "revoked",
                "expired" => "expired",
                "used up" => "used up",
                _ => "active",
            },
        })
    })?;
    Ok(rows.collect::<Result<_, _>>()?)
}

/// The code that creates the first account, or None once any account exists. Requiring
/// it means a stranger who finds a brand-new server cannot claim it first.
pub fn setup_code(conn: &Connection) -> ApiResult<Option<String>> {
    let has_users: bool =
        conn.query_row("SELECT EXISTS (SELECT 1 FROM users)", [], |row| row.get(0))?;
    if has_users {
        return Ok(None);
    }
    let existing = conn
        .query_row(
            "SELECT code FROM invite_codes WHERE note = ?1 AND uses = 0 AND revoked_at IS NULL",
            [SETUP_NOTE],
            |row| row.get(0),
        )
        .optional()?;
    match existing {
        Some(code) => Ok(Some(code)),
        None => create(conn, Some(SETUP_NOTE), Some(1), None).map(Some),
    }
}
