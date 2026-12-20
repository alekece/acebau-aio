//! The colour names filaments use, with the shades they show.

#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{
    Connection, Error, View,
    types::{NonBlank, Shade},
};

/// A colour name filaments already use, with a shade it shows, for a field to pick from.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentColour {
    pub name: NonBlank,
    pub shade: Shade,
}

impl<C: Connection> View<FilamentColour> for C {
    type Filter = ();

    /// The colour names filaments use, each with every shade it shows, in alphabetical order.
    async fn find(&mut self, (): ()) -> Result<Vec<FilamentColour>, Error> {
        let colours = sqlx::query_as("SELECT DISTINCT colour AS name, shade FROM filaments ORDER BY name, shade")
            .fetch_all(self.executor())
            .await?;

        Ok(colours)
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{
        Database,
        testing::{assert_view_contract, name, store_filaments},
    };

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_view_contract(pool: PgPool) {
        let mut database = Database::from(pool);
        let shade = store_filaments(&mut database).await;

        let colours = ["Pearl", "Silver"].map(|colour| FilamentColour {
            name: name(colour),
            shade: shade.clone(),
        });

        assert_view_contract(&mut database, &colours, (), &colours).await;
    }
}
