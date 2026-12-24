//! Thin helpers over tokio-postgres: prepared statements, typed rows and partial updates.
use cyberlab_common::Settings;
use cyberlab_domain::{Error, Result};
use deadpool_postgres::{Config, GenericClient, ManagerConfig, PoolConfig, RecyclingMethod, Runtime, Timeouts};
use serde::{Serialize, Serializer, de::DeserializeOwned};
use std::error::Error as StdError;
use std::future::Future;
use std::time::Duration;
use tokio_postgres::error::SqlState;
use tokio_postgres::types::{FromSql, FromSqlOwned, Json, ToSql, Type};
use tokio_postgres::{NoTls, Row};

pub type Db = deadpool_postgres::Pool;
pub type Params<'a> = &'a [&'a (dyn ToSql + Sync)];
type SqlResult<T> = std::result::Result<T, tokio_postgres::Error>;

pub fn connect(settings: &Settings) -> Result<Db> {
    let wait = Some(Duration::from_secs(5));
    let config = Config {
        url: Some(settings.database_url.expose().to_owned()),
        application_name: Some("cyberlab".into()),
        // Days and weeks in reports are UTC, whatever the server default is.
        options: Some("-c TimeZone=UTC".into()),
        connect_timeout: wait,
        manager: Some(ManagerConfig { recycling_method: RecyclingMethod::Fast }),
        pool: Some(PoolConfig {
            max_size: settings.database_pool_size,
            timeouts: Timeouts { wait, create: wait, recycle: wait },
            ..PoolConfig::default()
        }),
        ..Config::default()
    };
    // The error may quote the URL, which holds the password.
    config
        .create_pool(Some(Runtime::Tokio1), NoTls)
        .map_err(|_| Error::internal("DATABASE_URL is not a valid PostgreSQL URL"))
}

pub trait FromRow: Sized {
    fn from_row(row: &Row) -> SqlResult<Self>;
}

/// Queries with cached prepared statements, on a connection or in a transaction.
pub trait Sql: GenericClient + Sync {
    fn rows<T: FromRow + Send>(&self, sql: &str, params: Params<'_>) -> impl Future<Output = SqlResult<Vec<T>>> + Send {
        async move {
            let statement = self.prepare_cached(sql).await?;
            self.query(&statement, params).await?.iter().map(T::from_row).collect()
        }
    }
    fn opt<T: FromRow + Send>(
        &self,
        sql: &str,
        params: Params<'_>,
    ) -> impl Future<Output = SqlResult<Option<T>>> + Send {
        async move {
            let statement = self.prepare_cached(sql).await?;
            self.query_opt(&statement, params).await?.as_ref().map(T::from_row).transpose()
        }
    }
    fn one<T: FromRow + Send>(&self, sql: &str, params: Params<'_>) -> impl Future<Output = SqlResult<T>> + Send {
        async move {
            let statement = self.prepare_cached(sql).await?;
            T::from_row(&self.query_one(&statement, params).await?)
        }
    }
    /// The first column of the only row.
    fn scalar<T: FromSqlOwned + Send>(
        &self,
        sql: &str,
        params: Params<'_>,
    ) -> impl Future<Output = SqlResult<T>> + Send {
        async move {
            let statement = self.prepare_cached(sql).await?;
            self.query_one(&statement, params).await?.try_get(0)
        }
    }
    /// The first column of every row.
    fn column<T: FromSqlOwned + Send>(
        &self,
        sql: &str,
        params: Params<'_>,
    ) -> impl Future<Output = SqlResult<Vec<T>>> + Send {
        async move {
            let statement = self.prepare_cached(sql).await?;
            self.query(&statement, params).await?.iter().map(|row| row.try_get(0)).collect()
        }
    }
    /// Returns the number of changed rows.
    fn run(&self, sql: &str, params: Params<'_>) -> impl Future<Output = SqlResult<u64>> + Send {
        async move {
            let statement = self.prepare_cached(sql).await?;
            self.execute(&statement, params).await
        }
    }
}
impl<C: GenericClient + Sync> Sql for C {}

/// Declares a struct that is read from the columns with the same names and shown as JSON.
macro_rules! record {
    ($($(#[$meta:meta])* pub struct $name:ident { $($(#[$field_meta:meta])* pub $field:ident : $type:ty),* $(,)? })*) => {$(
        $(#[$meta])*
        #[derive(Debug, Clone, serde::Serialize, utoipa::ToSchema)]
        pub struct $name { $($(#[$field_meta])* pub $field: $type),* }

        impl $crate::db::FromRow for $name {
            fn from_row(row: &tokio_postgres::Row) -> std::result::Result<Self, tokio_postgres::Error> {
                Ok(Self { $($field: row.try_get(stringify!($field))?),* })
            }
        }
    )*};
}
pub(crate) use record;

macro_rules! tuples {
    ($($($name:ident $index:tt),*;)*) => {$(
        impl<$($name: FromSqlOwned),*> FromRow for ($($name,)*) {
            fn from_row(row: &Row) -> SqlResult<Self> {
                Ok(($(row.try_get::<_, $name>($index)?,)*))
            }
        }
    )*};
}
tuples! { A 0, B 1; A 0, B 1, C 2; A 0, B 1, C 2, D 3; A 0, B 1, C 2, D 3, E 4; A 0, B 1, C 2, D 3, E 4, F 5; }

/// A JSON column. SQL NULL reads as the default value.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Js<T>(pub T);

impl<T: Serialize> Serialize for Js<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

impl<'a, T: DeserializeOwned + Default> FromSql<'a> for Js<T> {
    fn from_sql(ty: &Type, raw: &'a [u8]) -> std::result::Result<Self, Box<dyn StdError + Sync + Send>> {
        // Old rows can hold the JSON value null instead of SQL NULL.
        Json::<Option<T>>::from_sql(ty, raw).map(|json| Self(json.0.unwrap_or_default()))
    }
    fn from_sql_null(_: &Type) -> std::result::Result<Self, Box<dyn StdError + Sync + Send>> {
        Ok(Self::default())
    }
    fn accepts(ty: &Type) -> bool {
        matches!(*ty, Type::JSON | Type::JSONB)
    }
}

/// Collects the columns of a partial update.
#[derive(Default)]
pub struct Changes {
    columns: Vec<&'static str>,
    values: Vec<Box<dyn ToSql + Sync + Send>>,
}

impl Changes {
    /// `None` leaves the column alone.
    pub fn set<T: ToSql + Sync + Send + 'static>(&mut self, column: &'static str, value: Option<T>) -> &mut Self {
        if let Some(value) = value {
            self.columns.push(column);
            self.values.push(Box::new(value));
        }
        self
    }
    pub fn json<T: Serialize + std::fmt::Debug + Sync + Send + 'static>(
        &mut self,
        column: &'static str,
        value: Option<T>,
    ) -> &mut Self {
        self.set(column, value.map(Json))
    }
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
    }
    /// `always` is appended to the assignments, for example `updated_at = now()`.
    pub async fn apply(&self, tx: &impl GenericClient, table: &str, id: uuid::Uuid, always: &str) -> SqlResult<u64> {
        let mut assignments: Vec<_> =
            self.columns.iter().enumerate().map(|(i, column)| format!("{column} = ${}", i + 2)).collect();
        if !always.is_empty() {
            assignments.push(always.to_owned());
        }
        if assignments.is_empty() {
            return Ok(0);
        }
        let sql = format!("UPDATE {table} SET {} WHERE id = $1", assignments.join(", "));
        let mut params: Vec<&(dyn ToSql + Sync)> = vec![&id];
        params.extend(self.values.iter().map(|value| &**value as &(dyn ToSql + Sync)));
        tx.execute(sql.as_str(), &params).await
    }
}

/// Turns a unique or foreign key violation into `expected`; other errors stay internal.
pub fn violation(error: tokio_postgres::Error, expected: Error) -> Error {
    match error.code() {
        Some(&SqlState::UNIQUE_VIOLATION | &SqlState::FOREIGN_KEY_VIOLATION) => expected.because(error),
        _ => error.into(),
    }
}

/// `%` and `_` in a search text are ordinary characters.
pub fn like(text: &str) -> String {
    format!("%{}%", text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_text_is_literal() {
        assert_eq!(super::like("50%_a\\"), "%50\\%\\_a\\\\%");
    }
}
