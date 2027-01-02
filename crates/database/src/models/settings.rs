//! The settings shared by every screen and the MCP server, and their PostgreSQL storage.

use acebau_unit::{Decimal, Scalar};
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;

use crate::{
    Apply, Connection, Error, Executor, Singleton,
    types::{NonNegative, Percentage, Positive, SkuPattern, WholePercentage},
};

/// Which of a variant's manufacturing costs is shown and gives its margins.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "shown_cost", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "snake_case"))]
pub enum ShownCost {
    /// Each printed piece on the profile and machine that print it for least.
    BestPrice,
    /// Each printed piece on its best rated profiles, on the one and the machine that print it for least.
    #[default]
    BestQuality,
}

/// The unit a length field opens in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "preferred_length_unit")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum PreferredLengthUnit {
    #[sqlx(rename = "mm")]
    #[cfg_attr(feature = "serde", serde(rename = "mm"))]
    Millimetre,
    #[default]
    #[sqlx(rename = "cm")]
    #[cfg_attr(feature = "serde", serde(rename = "cm"))]
    Centimetre,
    #[sqlx(rename = "m")]
    #[cfg_attr(feature = "serde", serde(rename = "m"))]
    Metre,
}

/// The unit a mass field opens in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "preferred_mass_unit")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum PreferredMassUnit {
    #[default]
    #[sqlx(rename = "g")]
    #[cfg_attr(feature = "serde", serde(rename = "g"))]
    Gram,
    #[sqlx(rename = "kg")]
    #[cfg_attr(feature = "serde", serde(rename = "kg"))]
    Kilogram,
}

/// The unit a power field opens in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "preferred_power_unit")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum PreferredPowerUnit {
    #[default]
    #[sqlx(rename = "W")]
    #[cfg_attr(feature = "serde", serde(rename = "W"))]
    Watt,
    #[sqlx(rename = "kW")]
    #[cfg_attr(feature = "serde", serde(rename = "kW"))]
    Kilowatt,
}

/// The unit a duration field opens in.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "preferred_duration_unit")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum PreferredDurationUnit {
    #[default]
    #[sqlx(rename = "min")]
    #[cfg_attr(feature = "serde", serde(rename = "min"))]
    Minute,
    #[sqlx(rename = "h")]
    #[cfg_attr(feature = "serde", serde(rename = "h"))]
    Hour,
}

/// The settings shared by every screen and the MCP server, each with its default until it is set.
#[derive(Debug, Clone, PartialEq, Eq, Patch, sqlx::FromRow)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[patch(attribute(cfg_attr(
    feature = "serde",
    serde_with::apply(
        Option<_> => #[serde(default, deserialize_with = "::serde_with::rust::unwrap_or_skip::deserialize")],
    )
)))]
#[patch(attribute(cfg_attr(
    feature = "utoipa",
    serde_with::apply(
        Option<_> => #[schema(nullable = false)],
    )
)))]
#[patch(attribute(derive(Debug, Default, PartialEq)))]
#[patch(attribute(cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))))]
#[patch(attribute(cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))))]
pub struct Settings {
    /// The pattern new variants' SKUs are made from; `{collection}-{category}-{name}-{options}` by default.
    pub sku_pattern: SkuPattern,
    /// Which of a variant's manufacturing costs is shown and gives its margins; at best quality by default.
    pub shown_cost: ShownCost,
    /// The share a filament's cost is increased by for the filament lost while printing, at least 0: 0.05 for 5 %
    /// more by default.
    pub loss_rate: NonNegative<Scalar>,
    /// The share a machine's electricity and amortization are increased by for unexpected expenses, at least 0: 0.3
    /// for 30 % more by default.
    pub overhead_rate: NonNegative<Scalar>,
    /// VAT on public prices, from 0 to 1. Initially 0.2 for 20 %.
    pub vat_rate: Percentage,
    /// The margin of direct sales under which it shows as a warning, from 0 to 1; 0.7 by default.
    pub direct_target_margin: Percentage,
    /// The margin of sales to resellers under which it shows as a warning, from 0 to 1; 0.45 by default.
    pub reseller_target_margin: Percentage,
    /// The share of its machine model's average lifetime from which a machine shows as ageing, above 0 and at most 1;
    /// 0.8 by default.
    pub lifetime_warning: Positive<Percentage>,
    /// Discount on a unit with a minor defect, initially 10 %.
    pub minor_defect_discount: WholePercentage,
    /// Discount on a unit with a moderate defect, initially 20 %.
    pub moderate_defect_discount: WholePercentage,
    /// Discount on a unit with a major defect, initially 30 %.
    pub major_defect_discount: WholePercentage,
    /// How many rows a page of a list shows, above 0; 15 by default.
    pub list_rows_per_page: Positive<i32>,
    /// How many rows a page of a table inside a page shows, above 0; 10 by default.
    pub table_rows_per_page: Positive<i32>,
    /// The unit a length field opens in; centimetres by default.
    pub length_unit: PreferredLengthUnit,
    /// The unit a mass field opens in; grams by default.
    pub mass_unit: PreferredMassUnit,
    /// The unit a power field opens in; watts by default.
    pub power_unit: PreferredPowerUnit,
    /// The unit a duration field opens in; minutes by default.
    pub duration_unit: PreferredDurationUnit,
}

impl Default for Settings {
    #[expect(clippy::expect_used, reason = "the defaults are within their bounds")]
    fn default() -> Self {
        let percentage = |share| Percentage::new(Scalar::from_number(share)).expect("the share is from 0 to 1");
        let discount = |value| WholePercentage::try_from(value).expect("the discount is from 0 to 100");

        Self {
            sku_pattern: SkuPattern::default(),
            shown_cost: ShownCost::default(),
            loss_rate: NonNegative::new(Scalar::from_number(Decimal::new(5, 2))).expect("0.05 is not negative"),
            overhead_rate: NonNegative::new(Scalar::from_number(Decimal::new(3, 1))).expect("0.3 is not negative"),
            vat_rate: percentage(Decimal::new(2, 1)),
            direct_target_margin: percentage(Decimal::new(7, 1)),
            reseller_target_margin: percentage(Decimal::new(45, 2)),
            lifetime_warning: Positive::new(percentage(Decimal::new(8, 1))).expect("0.8 is positive"),
            minor_defect_discount: discount(10),
            moderate_defect_discount: discount(20),
            major_defect_discount: discount(30),
            list_rows_per_page: Positive::new(15).expect("15 is positive"),
            table_rows_per_page: Positive::new(10).expect("10 is positive"),
            length_unit: PreferredLengthUnit::default(),
            mass_unit: PreferredMassUnit::default(),
            power_unit: PreferredPowerUnit::default(),
            duration_unit: PreferredDurationUnit::default(),
        }
    }
}

impl<C: Connection> Singleton<Settings> for C {
    type Patch = SettingsPatch;

    async fn fetch(&mut self) -> Result<Settings, Error> {
        let settings = sqlx::query_as("SELECT * FROM settings")
            .fetch_optional(self.executor())
            .await?;

        Ok(settings.unwrap_or_default())
    }

    async fn update(&mut self, patch: SettingsPatch) -> Result<Settings, Error> {
        let mut transaction = self.begin().await?;

        transaction
            .singleton::<Settings>()
            .insert_if_new(&Settings::default())
            .await?;

        let current: Settings = sqlx::query_as("SELECT * FROM settings FOR UPDATE")
            .fetch_one(transaction.executor())
            .await?;

        let settings = patch.apply(current);

        sqlx::query(
            "UPDATE settings SET \
             shown_cost = $1, \
             loss_rate = $2, \
             overhead_rate = $3, \
             direct_target_margin = $4, \
             reseller_target_margin = $5, \
             lifetime_warning = $6, \
             list_rows_per_page = $7, \
             table_rows_per_page = $8, \
             length_unit = $9, \
             mass_unit = $10, \
             power_unit = $11, \
             duration_unit = $12, \
             sku_pattern = $13, vat_rate = $14, \
             minor_defect_discount = $15, moderate_defect_discount = $16, major_defect_discount = $17",
        )
        .bind(settings.shown_cost)
        .bind(settings.loss_rate)
        .bind(settings.overhead_rate)
        .bind(settings.direct_target_margin)
        .bind(settings.reseller_target_margin)
        .bind(settings.lifetime_warning)
        .bind(settings.list_rows_per_page)
        .bind(settings.table_rows_per_page)
        .bind(settings.length_unit)
        .bind(settings.mass_unit)
        .bind(settings.power_unit)
        .bind(settings.duration_unit)
        .bind(&settings.sku_pattern)
        .bind(settings.vat_rate)
        .bind(settings.minor_defect_discount)
        .bind(settings.moderate_defect_discount)
        .bind(settings.major_defect_discount)
        .execute(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(settings)
    }

    async fn insert_if_new(&mut self, settings: &Settings) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO settings (shown_cost, loss_rate, overhead_rate, direct_target_margin, \
             reseller_target_margin, lifetime_warning, list_rows_per_page, table_rows_per_page, length_unit, mass_unit, \
             power_unit, duration_unit, sku_pattern, vat_rate, \
             minor_defect_discount, moderate_defect_discount, major_defect_discount) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(settings.shown_cost)
        .bind(settings.loss_rate)
        .bind(settings.overhead_rate)
        .bind(settings.direct_target_margin)
        .bind(settings.reseller_target_margin)
        .bind(settings.lifetime_warning)
        .bind(settings.list_rows_per_page)
        .bind(settings.table_rows_per_page)
        .bind(settings.length_unit)
        .bind(settings.mass_unit)
        .bind(settings.power_unit)
        .bind(settings.duration_unit)
        .bind(&settings.sku_pattern)
        .bind(settings.vat_rate)
        .bind(settings.minor_defect_discount)
        .bind(settings.moderate_defect_discount)
        .bind(settings.major_defect_discount)
        .execute(self.executor())
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, testing::assert_singleton_contract};

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn settings_keep_their_defaults_until_set_then_keep_what_is_set(pool: PgPool) {
        let mut database = Database::from(pool);

        assert_eq!(
            database.singleton::<Settings>().fetch().await.unwrap(),
            Settings::default()
        );

        let first = SettingsPatch {
            overhead_rate: Some(NonNegative::new(Scalar::from_number(Decimal::new(5, 1))).unwrap()),
            ..SettingsPatch::default()
        };

        let second = SettingsPatch {
            mass_unit: Some(PreferredMassUnit::Kilogram),
            ..SettingsPatch::default()
        };

        database.singleton::<Settings>().update(first).await.unwrap();

        let changed = database.singleton::<Settings>().update(second).await.unwrap();

        assert_eq!(
            changed,
            Settings {
                overhead_rate: NonNegative::new(Scalar::from_number(Decimal::new(5, 1))).unwrap(),
                mass_unit: PreferredMassUnit::Kilogram,
                ..Settings::default()
            }
        );
        assert_eq!(database.singleton::<Settings>().fetch().await.unwrap(), changed);

        database
            .singleton::<Settings>()
            .insert_if_new(&Settings::default())
            .await
            .unwrap();

        assert_eq!(
            database.singleton::<Settings>().fetch().await.unwrap(),
            changed,
            "settings already set are kept"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_singleton_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        let initial = Settings {
            shown_cost: ShownCost::BestPrice,
            ..Default::default()
        };

        let patch = || SettingsPatch {
            length_unit: Some(PreferredLengthUnit::Metre),
            ..Default::default()
        };

        let expected = Settings {
            length_unit: PreferredLengthUnit::Metre,
            ..initial.clone()
        };

        let mut transaction = database.begin().await.unwrap();

        assert_singleton_contract(&mut transaction, &initial, patch(), &expected).await;
        transaction.rollback().await.unwrap();
        assert_singleton_contract(&mut database, &initial, patch(), &expected).await;
    }
}
