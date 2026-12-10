/// A value read from its SQL representation, which is kept exactly and refused when it breaks the value's rules.
pub trait TryFromSql: Sized {
    /// The SQL representation the value is read from.
    type Sql;
    /// Why a representation is refused.
    type Error;

    /// Reads `value` as it is stored. Fails when it breaks one of the value's rules.
    fn try_from_sql(value: Self::Sql) -> Result<Self, Self::Error>;
}
