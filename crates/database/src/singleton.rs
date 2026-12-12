use crate::Error;

/// The value of type `T` stored at most once.
pub trait Singleton<T> {
    /// The fields that a client may change.
    type Patch: Send;

    /// The stored value, or its default when none is stored yet.
    fn fetch(&mut self) -> impl Future<Output = Result<T, Error>> + Send;

    /// Changes the fields `patch` holds and keeps the others, atomically: concurrent changes of other fields are
    /// kept. Answers the value as stored.
    fn update(&mut self, patch: Self::Patch) -> impl Future<Output = Result<T, Error>> + Send;

    /// Stores `value` when none is stored yet, and otherwise keeps the stored one.
    fn insert_if_new(&mut self, value: &T) -> impl Future<Output = Result<(), Error>> + Send;
}
