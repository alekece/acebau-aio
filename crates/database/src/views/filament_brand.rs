//! The brands filaments use.

#[cfg(feature = "serde")]
use serde::Serialize;

use crate::{Connection, Error, View, types::NonBlank};

/// A brand filaments already use, for a field to pick from.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct FilamentBrand {
    pub name: NonBlank,
}

impl<C: Connection> View<FilamentBrand> for C {
    type Filter = ();

    /// The brands filaments use, in alphabetical order.
    async fn find(&mut self, (): ()) -> Result<Vec<FilamentBrand>, Error> {
        let brands = sqlx::query_as("SELECT DISTINCT brand AS name FROM filaments ORDER BY name")
            .fetch_all(self.executor())
            .await?;

        Ok(brands)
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

        store_filaments(&mut database).await;

        let brands = ["Extrudo", "Plastica"].map(|brand| FilamentBrand { name: name(brand) });

        assert_view_contract(&mut database, &brands, (), &brands).await;
    }
}
