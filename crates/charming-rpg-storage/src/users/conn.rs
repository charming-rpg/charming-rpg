//! A connection which prepares each statement once, and a transaction on it,
//! so a statement is not parsed and planned again, with a round trip, each
//! time it is asked for. `postgres` prepares a statement given as text every
//! time; here the prepared statement is kept by its text, for the life of
//! the connection, which `r2d2` keeps for many requests.

use std::collections::BTreeMap;

use postgres::types::ToSql;
use postgres::{Client, GenericClient, Row, Statement, Transaction};
use r2d2_postgres::PostgresConnectionManager;

use crate::tls::Rustls;

/// How many statements one connection keeps. The store has far fewer, so
/// reaching it means statements made up from changing text, which are not
/// worth keeping, and the lot is let go.
const KEPT: usize = 512;

/// Parameters, as the `postgres` crate takes them.
pub(super) type Params<'a> = &'a [&'a (dyn ToSql + Sync)];

type Statements = BTreeMap<String, Statement>;

/// What a store's statements run on: a connection, or a transaction on one.
pub(super) trait Run {
    fn execute(&mut self, sql: &str, params: Params<'_>) -> Result<u64, postgres::Error>;
    fn query(&mut self, sql: &str, params: Params<'_>) -> Result<Vec<Row>, postgres::Error>;
    fn query_opt(&mut self, sql: &str, params: Params<'_>) -> Result<Option<Row>, postgres::Error>;
    fn query_one(&mut self, sql: &str, params: Params<'_>) -> Result<Row, postgres::Error>;
}

/// The statement for `sql`, prepared on `client` if it is not yet.
fn prepared(
    client: &mut impl GenericClient,
    kept: &mut Statements,
    sql: &str,
) -> Result<Statement, postgres::Error> {
    if let Some(statement) = kept.get(sql) {
        return Ok(statement.clone());
    }
    let statement = client.prepare(sql)?;
    if kept.len() >= KEPT {
        kept.clear();
    }
    kept.insert(sql.to_string(), statement.clone());
    Ok(statement)
}

/// The span of a statement (see Traces, logs and metrics in docs/server/api-server.md),
/// named by what it does and to which table, e.g. `SELECT characters`,
/// with its text, which holds no value, as every value is bound.
fn statement_span(sql: &str) -> tracing::Span {
    tracing::info_span!(
        "statement",
        otel.name = %summary(sql),
        otel.kind = "client",
        db.system.name = "postgresql",
        db.query.text = %sql.trim(),
    )
}

/// What a statement does, and to which table: its first word, and the
/// table it names after `FROM`, `INTO` or `UPDATE`, e.g. `DELETE
/// characters`. A statement which names none, or a query in its place, is
/// its first word alone.
fn summary(sql: &str) -> String {
    let words: Vec<&str> = sql.split_whitespace().collect();
    let Some(first) = words.first() else {
        return "statement".to_string();
    };
    let what = first.to_uppercase();
    let after = match what.as_str() {
        "INSERT" => "INTO",
        "UPDATE" => "UPDATE",
        _ => "FROM",
    };
    let table = words
        .iter()
        .position(|w| w.eq_ignore_ascii_case(after))
        .and_then(|i| words.get(i + 1))
        .map(|t| t.trim_end_matches([',', ';']))
        .map(|t| t.split('(').next().unwrap_or(t))
        .filter(|t| !t.is_empty());
    match table {
        Some(table) => format!("{what} {table}"),
        None => what,
    }
}

macro_rules! run {
    ($this:ident, $client:expr, $kept:expr) => {
        fn execute(&mut $this, sql: &str, params: Params<'_>) -> Result<u64, postgres::Error> {
            let _span = statement_span(sql).entered();
            let statement = prepared($client, $kept, sql)?;
            $client.execute(&statement, params)
        }

        fn query(&mut $this, sql: &str, params: Params<'_>) -> Result<Vec<Row>, postgres::Error> {
            let _span = statement_span(sql).entered();
            let statement = prepared($client, $kept, sql)?;
            $client.query(&statement, params)
        }

        fn query_opt(
            &mut $this,
            sql: &str,
            params: Params<'_>,
        ) -> Result<Option<Row>, postgres::Error> {
            let _span = statement_span(sql).entered();
            let statement = prepared($client, $kept, sql)?;
            $client.query_opt(&statement, params)
        }

        fn query_one(&mut $this, sql: &str, params: Params<'_>) -> Result<Row, postgres::Error> {
            let _span = statement_span(sql).entered();
            let statement = prepared($client, $kept, sql)?;
            $client.query_one(&statement, params)
        }
    };
}

/// A connection of the pool, with the statements prepared on it.
pub(super) struct Conn {
    client: Client,
    kept: Statements,
}

impl Conn {
    pub(super) fn transaction(&mut self) -> Result<Tx<'_>, postgres::Error> {
        Ok(Tx {
            tx: self.client.transaction()?,
            kept: &mut self.kept,
        })
    }

    /// The bare connection, for what is run once, as the layout is brought
    /// up to date.
    pub(super) fn client(&mut self) -> &mut Client {
        &mut self.client
    }
}

impl Run for Conn {
    run!(self, &mut self.client, &mut self.kept);
}

/// A transaction on a `Conn`, with the same statements to hand.
pub(super) struct Tx<'a> {
    tx: Transaction<'a>,
    kept: &'a mut Statements,
}

impl Tx<'_> {
    pub(super) fn commit(self) -> Result<(), postgres::Error> {
        self.tx.commit()
    }
}

impl Run for Tx<'_> {
    run!(self, &mut self.tx, &mut *self.kept);
}

/// Makes and tests connections as `PostgresConnectionManager` does, each
/// with no statements prepared yet.
pub(super) struct Manager(pub(super) PostgresConnectionManager<Rustls>);

impl r2d2::ManageConnection for Manager {
    type Connection = Conn;
    type Error = postgres::Error;

    fn connect(&self) -> Result<Conn, postgres::Error> {
        Ok(Conn {
            client: self.0.connect()?,
            kept: Statements::new(),
        })
    }

    fn is_valid(&self, conn: &mut Conn) -> Result<(), postgres::Error> {
        self.0.is_valid(&mut conn.client)
    }

    fn has_broken(&self, conn: &mut Conn) -> bool {
        self.0.has_broken(&mut conn.client)
    }
}

#[cfg(test)]
mod tests {
    use super::summary;

    #[test]
    fn a_statement_is_named_by_what_it_does_and_its_table() {
        assert_eq!(
            summary("SELECT id, name FROM characters WHERE owner = $1"),
            "SELECT characters"
        );
        assert_eq!(
            summary("INSERT INTO sessions (id, user_id) VALUES ($1, $2)"),
            "INSERT sessions"
        );
        assert_eq!(
            summary("INSERT INTO placements(character, world) VALUES ($1, $2)"),
            "INSERT placements"
        );
        assert_eq!(summary("UPDATE users SET name = $1"), "UPDATE users");
        assert_eq!(
            summary("\n  delete from drafts where owner = $1"),
            "DELETE drafts"
        );
        assert_eq!(summary("SELECT count(*) FROM (SELECT 1) AS t"), "SELECT");
        assert_eq!(summary("SELECT 1"), "SELECT");
        assert_eq!(summary("  "), "statement");
    }
}
