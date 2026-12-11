//! The settings shared by every screen and the MCP server, and their PostgreSQL storage.

use std::str::FromStr;

use acebau_unit::{Decimal, Fraction};
use derive_more::Display;
#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use struct_patch::Patch;
use thiserror::Error;

use crate::{Apply, Error, Executor, Singleton, types::Positive};

/// Why a setting cannot be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SettingError {
    #[error("the setting is not an exact decimal number")]
    NotADecimal,
    #[error("the setting is out of its range")]
    OutOfRange,
}

/// What multiplies a cost to cover what it leaves out, such as filament lost while printing or unexpected expenses:
/// 1.3 for 30 % more. At least 1. Read from and written as the exact decimal it holds, such as `1.3`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, sqlx::Type)]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(value_type = Fraction))]
pub struct CostFactor(Decimal);

impl CostFactor {
    pub fn new(factor: Decimal) -> Result<Self, SettingError> {
        if factor < Decimal::ONE {
            return Err(SettingError::OutOfRange);
        }

        Ok(Self(factor))
    }

    pub fn get(self) -> Decimal {
        self.0
    }
}

impl FromStr for CostFactor {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let factor = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(factor)
    }
}

/// The share of its machine model's average lifetime from which a machine shows as ageing, above 0 and at most 1: 0.8
/// for 80 %. Read from and written as the exact decimal it holds, such as `0.8`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[display("{}", _0.value())]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct LifetimeWarning(Fraction);

impl LifetimeWarning {
    pub fn new(share: Fraction) -> Result<Self, SettingError> {
        if share <= Fraction::default() || share > Fraction::new(Decimal::ONE) {
            return Err(SettingError::OutOfRange);
        }

        Ok(Self(share))
    }

    pub fn get(self) -> Fraction {
        self.0
    }
}

impl FromStr for LifetimeWarning {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let share = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(Fraction::new(share))
    }
}

/// The margin of a sales channel under which a margin shows as a warning, at least 0 and below 1: 0.7 for 70 %. Read
/// from and written as the exact decimal it holds, such as `0.7`.
#[derive(Debug, Display, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, sqlx::Type)]
#[display("{}", _0.value())]
#[sqlx(transparent, no_pg_array)]
#[cfg_attr(
    feature = "serde",
    derive(serde_with::DeserializeFromStr, serde_with::SerializeDisplay)
)]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct TargetMargin(Fraction);

impl TargetMargin {
    pub fn new(margin: Fraction) -> Result<Self, SettingError> {
        if margin < Fraction::default() || margin >= Fraction::new(Decimal::ONE) {
            return Err(SettingError::OutOfRange);
        }

        Ok(Self(margin))
    }

    pub fn get(self) -> Fraction {
        self.0
    }
}

impl FromStr for TargetMargin {
    type Err = SettingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let share = Decimal::from_str_exact(text.trim()).map_err(|_| SettingError::NotADecimal)?;

        Self::new(Fraction::new(share))
    }
}

/// Which of a variant's manufacturing costs, one per machine able to print its pieces, is shown and gives its
/// margins.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "shown_cost", rename_all = "lowercase")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "lowercase"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema), schema(rename_all = "lowercase"))]
pub enum ShownCost {
    Lowest,
    #[default]
    Median,
    Average,
    Highest,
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
    /// Which of a variant's manufacturing costs is shown and gives its margins; the median by default.
    pub shown_cost: ShownCost,
    /// What multiplies a filament's cost for the filament lost while printing; 1.05 by default.
    pub loss_factor: CostFactor,
    /// What multiplies a machine's electricity and amortization for unexpected expenses; 1.3 by default.
    pub overhead_factor: CostFactor,
    /// The margin of direct sales under which it shows as a warning; 0.7 by default.
    pub direct_target_margin: TargetMargin,
    /// The margin of sales to resellers under which it shows as a warning; 0.45 by default.
    pub reseller_target_margin: TargetMargin,
    /// The share of its machine model's average lifetime from which a machine shows as ageing; 0.8 by default.
    pub lifetime_warning: LifetimeWarning,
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
    fn default() -> Self {
        Self {
            shown_cost: ShownCost::default(),
            loss_factor: CostFactor(Decimal::new(105, 2)),
            overhead_factor: CostFactor(Decimal::new(13, 1)),
            direct_target_margin: TargetMargin(Fraction::new(Decimal::new(7, 1))),
            reseller_target_margin: TargetMargin(Fraction::new(Decimal::new(45, 2))),
            lifetime_warning: LifetimeWarning(Fraction::new(Decimal::new(8, 1))),
            list_rows_per_page: Positive(15),
            table_rows_per_page: Positive(10),
            length_unit: PreferredLengthUnit::default(),
            mass_unit: PreferredMassUnit::default(),
            power_unit: PreferredPowerUnit::default(),
            duration_unit: PreferredDurationUnit::default(),
        }
    }
}

impl<D: Executor> Singleton<Settings> for D {
    type Patch = SettingsPatch;

    async fn fetch(&mut self) -> Result<Settings, Error> {
        let stored = sqlx::query_as("SELECT * FROM settings")
            .fetch_optional(self.executor())
            .await?;

        Ok(stored.unwrap_or_default())
    }

    async fn update(&mut self, patch: SettingsPatch) -> Result<Settings, Error> {
        if patch == SettingsPatch::default() {
            return Singleton::<Settings>::fetch(self).await;
        }

        let mut transaction = self.begin().await?;

        let defaults = Settings::default();

        sqlx::query(
            "INSERT INTO settings (shown_cost, loss_factor, overhead_factor, direct_target_margin, \
             reseller_target_margin, lifetime_warning, list_rows_per_page, table_rows_per_page, length_unit, mass_unit, \
             power_unit, duration_unit) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(defaults.shown_cost)
        .bind(defaults.loss_factor)
        .bind(defaults.overhead_factor)
        .bind(defaults.direct_target_margin)
        .bind(defaults.reseller_target_margin)
        .bind(defaults.lifetime_warning)
        .bind(defaults.list_rows_per_page)
        .bind(defaults.table_rows_per_page)
        .bind(defaults.length_unit)
        .bind(defaults.mass_unit)
        .bind(defaults.power_unit)
        .bind(defaults.duration_unit)
        .execute(transaction.executor())
        .await?;

        let stored: Settings = sqlx::query_as("SELECT * FROM settings FOR UPDATE")
            .fetch_one(transaction.executor())
            .await?;
        let settings = patch.apply(stored);

        sqlx::query(
            "UPDATE settings SET \
             shown_cost = $1, \
             loss_factor = $2, \
             overhead_factor = $3, \
             direct_target_margin = $4, \
             reseller_target_margin = $5, \
             lifetime_warning = $6, \
             list_rows_per_page = $7, \
             table_rows_per_page = $8, \
             length_unit = $9, \
             mass_unit = $10, \
             power_unit = $11, \
             duration_unit = $12",
        )
        .bind(settings.shown_cost)
        .bind(settings.loss_factor)
        .bind(settings.overhead_factor)
        .bind(settings.direct_target_margin)
        .bind(settings.reseller_target_margin)
        .bind(settings.lifetime_warning)
        .bind(settings.list_rows_per_page)
        .bind(settings.table_rows_per_page)
        .bind(settings.length_unit)
        .bind(settings.mass_unit)
        .bind(settings.power_unit)
        .bind(settings.duration_unit)
        .execute(transaction.executor())
        .await?;
        transaction.commit().await?;

        Ok(settings)
    }

    async fn initialize(&mut self, settings: &Settings) -> Result<(), Error> {
        sqlx::query(
            "INSERT INTO settings (shown_cost, loss_factor, overhead_factor, direct_target_margin, \
             reseller_target_margin, lifetime_warning, list_rows_per_page, table_rows_per_page, length_unit, mass_unit, \
             power_unit, duration_unit) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12) \
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(settings.shown_cost)
        .bind(settings.loss_factor)
        .bind(settings.overhead_factor)
        .bind(settings.direct_target_margin)
        .bind(settings.reseller_target_margin)
        .bind(settings.lifetime_warning)
        .bind(settings.list_rows_per_page)
        .bind(settings.table_rows_per_page)
        .bind(settings.length_unit)
        .bind(settings.mass_unit)
        .bind(settings.power_unit)
        .bind(settings.duration_unit)
        .execute(self.executor())
        .await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use rust_decimal::dec;
    use sqlx::PgPool;

    use super::*;
    use crate::Database;

    #[test]
    fn settings_parse_only_exact_decimals_within_their_bounds() {
        assert_eq!("1".parse::<CostFactor>().unwrap().get(), dec!(1));
        assert_eq!("1".parse::<LifetimeWarning>().unwrap().get(), Fraction::new(1));
        assert_eq!("0".parse::<TargetMargin>().unwrap().get(), Fraction::new(0));
        assert_eq!("0.99".parse::<CostFactor>(), Err(SettingError::OutOfRange));
        assert_eq!("0".parse::<LifetimeWarning>(), Err(SettingError::OutOfRange));
        assert_eq!("1.01".parse::<LifetimeWarning>(), Err(SettingError::OutOfRange));
        assert_eq!("1".parse::<TargetMargin>(), Err(SettingError::OutOfRange));
        assert_eq!("-0.01".parse::<TargetMargin>(), Err(SettingError::OutOfRange));

        for invalid in ["", "high", "1.00000000000000000000000000001"] {
            assert_eq!(
                invalid.parse::<CostFactor>(),
                Err(SettingError::NotADecimal),
                "{invalid}"
            );
        }
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn settings_keep_their_defaults_until_set_then_keep_what_is_set(pool: PgPool) {
        let mut database = Database::from(pool);

        assert_eq!(
            Singleton::<Settings>::fetch(&mut database).await.unwrap(),
            Settings::default()
        );

        let first = SettingsPatch {
            overhead_factor: Some("1.5".parse().unwrap()),
            ..SettingsPatch::default()
        };
        let second = SettingsPatch {
            mass_unit: Some(PreferredMassUnit::Kilogram),
            ..SettingsPatch::default()
        };

        Singleton::<Settings>::update(&mut database, first).await.unwrap();

        let changed = Singleton::<Settings>::update(&mut database, second).await.unwrap();

        assert_eq!(
            changed,
            Settings {
                overhead_factor: "1.5".parse().unwrap(),
                mass_unit: PreferredMassUnit::Kilogram,
                ..Settings::default()
            }
        );
        assert_eq!(Singleton::<Settings>::fetch(&mut database).await.unwrap(), changed);

        Singleton::<Settings>::initialize(&mut database, &Settings::default())
            .await
            .unwrap();

        assert_eq!(
            Singleton::<Settings>::fetch(&mut database).await.unwrap(),
            changed,
            "settings already set are kept"
        );
    }

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn an_empty_settings_patch_does_not_store_defaults(pool: PgPool) {
        let mut database = Database::from(pool);

        assert_eq!(
            Singleton::<Settings>::update(&mut database, SettingsPatch::default())
                .await
                .unwrap(),
            Settings::default()
        );

        let configured = Settings {
            overhead_factor: "1.5".parse().unwrap(),
            ..Settings::default()
        };
        Singleton::<Settings>::initialize(&mut database, &configured)
            .await
            .unwrap();

        assert_eq!(Singleton::<Settings>::fetch(&mut database).await.unwrap(), configured);
    }
}
