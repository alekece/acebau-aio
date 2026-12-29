//! Business dates and the fiscal categories of receipt activities.

use std::collections::HashSet;

#[cfg(feature = "serde")]
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use time::Date;

use crate::{Connection, Error, Executor, Singleton, types::NonBlank};

/// Whether the business is exempt or the date its VAT liability begins.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum VatLiability {
    Exempt,
    From(Date),
}

impl VatLiability {
    pub(super) fn from_row(row: &PgRow) -> Result<Option<Self>, sqlx::Error> {
        if row.try_get("vat_exempt")? {
            Ok(Some(Self::Exempt))
        } else {
            Ok(row.try_get::<Option<Date>, _>("vat_start")?.map(Self::From))
        }
    }

    fn start(self) -> Option<Date> {
        match self {
            Self::Exempt => None,
            Self::From(date) => Some(date),
        }
    }
}

/// The category under which turnover is declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, sqlx::Type)]
#[sqlx(type_name = "fiscal_category", rename_all = "snake_case")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub enum FiscalCategory {
    BicGoods,
    BicServices,
    BncServices,
}

/// A named activity and its category, null when unassigned.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "activity_categories")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ActivityCategory {
    pub activity: NonBlank,
    #[cfg_attr(feature = "serde", serde(deserialize_with = "Deserialize::deserialize"))]
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub category: Option<FiscalCategory>,
}

impl ActivityCategory {
    async fn assign<C: Connection>(changes: &[Self], connection: &mut C) -> Result<(), Error> {
        if changes.is_empty() {
            return Ok(());
        }

        let mut names = HashSet::new();

        if !changes.iter().all(|change| names.insert(&change.activity)) {
            return Err(Error::InvalidValue("an activity may have only one category".into()));
        }

        sqlx::query(
            "MERGE INTO activity_categories a USING unnest($1::activity_categories[]) c ON a.activity = c.activity
             WHEN MATCHED AND c.category IS NULL THEN DELETE
             WHEN MATCHED THEN UPDATE SET category = c.category
             WHEN NOT MATCHED AND c.category IS NOT NULL THEN INSERT VALUES (c.activity, c.category)",
        )
        .bind(changes)
        .execute(connection.executor())
        .await?;

        Ok(())
    }
}

/// Live records that still use a business activity.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::Type)]
#[sqlx(type_name = "activity_usage")]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct ActivityUsage {
    pub activity: NonBlank,
    pub invoices: i64,
    pub purchases: i64,
    pub receipts: i64,
}

/// Dates are unknown until supplied. Every current receipt activity is included, even without a category.
#[derive(Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BusinessSettings {
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub trade_name: Option<NonBlank>,
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub activity_usage: Vec<ActivityUsage>,
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub business_start: Option<Date>,
    #[cfg_attr(feature = "utoipa", schema(required))]
    pub vat_liability: Option<VatLiability>,
    pub activities: Vec<ActivityCategory>,
}

impl FromRow<'_, PgRow> for BusinessSettings {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            trade_name: row.try_get("trade_name")?,
            activity_usage: row.try_get("activity_usage")?,
            business_start: row.try_get("business_start")?,
            vat_liability: VatLiability::from_row(row)?,
            activities: row.try_get("activities")?,
        })
    }
}

/// Omitted fields and activities keep their values. Null clears a date, VAT status or category.
/// An activity may appear at most once.
#[derive(Debug, Default)]
#[cfg_attr(feature = "serde", derive(Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
pub struct BusinessSettingsPatch {
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub trade_name: Option<Option<NonBlank>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub business_start: Option<Option<Date>>,
    #[cfg_attr(feature = "serde", serde(default, with = "::serde_with::rust::double_option"))]
    #[cfg_attr(feature = "utoipa", schema(nullable = true))]
    pub vat_liability: Option<Option<VatLiability>>,
    #[cfg_attr(feature = "serde", serde(default))]
    #[cfg_attr(feature = "utoipa", schema(required = false))]
    pub activities: Vec<ActivityCategory>,
}

impl<C: Connection> Singleton<BusinessSettings> for C {
    type Patch = BusinessSettingsPatch;

    async fn fetch(&mut self) -> Result<BusinessSettings, Error> {
        Ok(sqlx::query_as(
            "WITH usage AS (
                SELECT activity, count(*) FILTER (WHERE kind = 'invoice') AS invoices,
                       count(*) FILTER (WHERE kind = 'purchase') AS purchases,
                       count(*) FILTER (WHERE kind = 'receipt') AS receipts
                FROM (SELECT activity, 'invoice' AS kind FROM issued_invoices WHERE cancelled_on IS NULL
                      UNION ALL SELECT activity, 'purchase' FROM purchases WHERE activity IS NOT NULL
                      UNION ALL SELECT activity, 'receipt' FROM receipts) records
                GROUP BY activity
             )
             SELECT trade_name, business_start, coalesce(vat_exempt, false) AS vat_exempt, vat_start,
                    ARRAY(SELECT ROW(usage.*)::activity_usage FROM usage ORDER BY activity) AS activity_usage,
                    ARRAY(SELECT ROW(activity, category)::activity_categories
                          FROM usage FULL JOIN activity_categories USING (activity) ORDER BY activity) AS activities
             FROM (VALUES (true)) AS business(id) LEFT JOIN business_settings USING (id)",
        )
        .fetch_one(self.executor())
        .await?)
    }

    async fn update(&mut self, patch: Self::Patch) -> Result<BusinessSettings, Error> {
        let mut transaction = self.begin().await?;
        let liability = patch.vat_liability.flatten();

        sqlx::query(
            "INSERT INTO business_settings AS b (business_start, vat_exempt, vat_start, trade_name) VALUES ($1, $2, $3, $6)
             ON CONFLICT (id) DO UPDATE SET
                trade_name = CASE WHEN $7 THEN excluded.trade_name ELSE b.trade_name END,
                business_start = CASE WHEN $4 THEN excluded.business_start ELSE b.business_start END,
                vat_exempt = CASE WHEN $5 THEN excluded.vat_exempt ELSE b.vat_exempt END,
                vat_start = CASE WHEN $5 THEN excluded.vat_start ELSE b.vat_start END",
        )
        .bind(patch.business_start.flatten())
        .bind(liability == Some(VatLiability::Exempt))
        .bind(liability.and_then(VatLiability::start))
        .bind(patch.business_start.is_some())
        .bind(patch.vat_liability.is_some())
        .bind(patch.trade_name.as_ref().and_then(Option::as_ref))
        .bind(patch.trade_name.is_some())
        .execute(transaction.executor())
        .await?;

        ActivityCategory::assign(&patch.activities, &mut transaction).await?;

        let settings = transaction.singleton::<BusinessSettings>().fetch().await?;

        transaction.commit().await?;

        Ok(settings)
    }

    async fn insert_if_new(&mut self, value: &BusinessSettings) -> Result<(), Error> {
        let mut transaction = self.begin().await?;

        let inserted = sqlx::query(
            "INSERT INTO business_settings (business_start, vat_exempt, vat_start, trade_name) VALUES ($1, $2, $3, $4)
             ON CONFLICT (id) DO NOTHING",
        )
        .bind(value.business_start)
        .bind(value.vat_liability == Some(VatLiability::Exempt))
        .bind(value.vat_liability.and_then(VatLiability::start))
        .bind(&value.trade_name)
        .execute(transaction.executor())
        .await?;

        if inserted.rows_affected() > 0 {
            ActivityCategory::assign(&value.activities, &mut transaction).await?;
        }

        transaction.commit().await?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use sqlx::PgPool;

    use super::*;
    use crate::{Database, testing::assert_singleton_contract};

    #[sqlx::test(migrator = "crate::MIGRATOR")]
    async fn follows_the_singleton_contract(pool: PgPool) {
        let mut database = Database::from(pool);

        let initial = BusinessSettings {
            activities: vec![ActivityCategory {
                activity: NonBlank::new("Studio").unwrap(),
                category: Some(FiscalCategory::BncServices),
            }],
            ..Default::default()
        };

        let patch = || BusinessSettingsPatch {
            vat_liability: Some(Some(VatLiability::Exempt)),
            ..Default::default()
        };

        let expected = BusinessSettings {
            vat_liability: Some(VatLiability::Exempt),
            activities: initial.activities.clone(),
            ..Default::default()
        };

        let mut transaction = database.begin().await.unwrap();

        assert_singleton_contract(&mut transaction, &initial, patch(), &expected).await;
        transaction.rollback().await.unwrap();
        assert_singleton_contract(&mut database, &initial, patch(), &expected).await;
    }
}
