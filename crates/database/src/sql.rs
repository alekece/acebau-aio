use crate::Error;

/// A value read from its SQL representation, which is kept exactly and refused when it breaks the value's rules.
pub trait TryFromSql: Sized {
    /// The SQL representation the value is read from.
    type Sql;
    /// Why a representation is refused.
    type Error;

    /// Reads `value` as it is stored. Fails when it breaks one of the value's rules.
    fn try_from_sql(value: Self::Sql) -> Result<Self, Self::Error>;
}

/// A value PostgreSQL has no type for, written to and read from SQL as the nearest type it has.
pub(crate) trait SqlCompat: Sized {
    /// The SQL type the value is written and read as.
    type Sql;

    /// The value as SQL; one the SQL type cannot hold becomes the nearest one it can.
    fn to_sql(self) -> Self::Sql;

    /// The value `sql` holds. Fails with [`Error::Query`] when the value's type cannot hold it.
    fn from_sql(sql: Self::Sql) -> Result<Self, Error>;
}

impl SqlCompat for usize {
    type Sql = i64;

    fn to_sql(self) -> i64 {
        i64::try_from(self).unwrap_or(i64::MAX)
    }

    fn from_sql(sql: i64) -> Result<Self, Error> {
        Self::try_from(sql).map_err(|error| Error::Query(sqlx::Error::Decode(Box::new(error))))
    }
}
