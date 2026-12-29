//! Single-charge Shopify Payments payouts from the transaction export.

use std::collections::{BTreeMap, BTreeSet};

use acebau_unit::Decimal;
use csv::{ReaderBuilder, Trim};
use time::{Date, macros::format_description};

/// A paid euro charge. The order total less the fee exactly equals the bank credit.
#[derive(Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "utoipa", derive(utoipa::ToSchema))]
#[non_exhaustive]
pub struct Payout {
    pub id: String,
    pub order: String,
    pub date: Date,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub gross: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub fee: Decimal,
    #[cfg_attr(feature = "utoipa", schema(value_type = String))]
    pub net: Decimal,
}

/// Paid transactions and the number of rows left for review, including all lines of a grouped payout.
pub struct PayoutExport {
    pub payouts: Vec<Payout>,
    /// Bank credits by payout ID and date. Groups can rule out a match even though
    /// only a single charge can be reconciled.
    pub totals: BTreeMap<(String, Date), Decimal>,
    pub skipped: usize,
}

impl PayoutExport {
    /// Returns nothing for an unreadable CSV, missing columns or an ambiguous header.
    pub fn parse(text: &str) -> Option<Self> {
        if text.contains(['\0', '\u{fffd}']) {
            return None;
        }

        let mut reader = ReaderBuilder::new().trim(Trim::All).from_reader(text.as_bytes());
        let header = reader.headers().ok()?;

        if header.iter().collect::<BTreeSet<_>>().len() != header.len() {
            return None;
        }

        let column = |name| header.iter().position(|value| value == name);
        let id = column("Payout ID")?;
        let order = column("Order")?;
        let date = column("Payout Date")?;
        let status = column("Payout Status")?;
        let kind = column("Type")?;
        let currency = column("Currency")?;
        let gross = column("Amount")?;
        let fee = column("Fee")?;
        let net = column("Net")?;

        let mut unique = BTreeMap::new();
        let mut totals = BTreeMap::new();
        let mut count = 0;

        for row in reader.records() {
            let row = row.ok()?;
            count += 1;

            if row[id].is_empty() {
                continue;
            }

            let paid = row[status].eq_ignore_ascii_case("paid") && &row[currency] == "EUR";
            let sent = Date::parse(&row[date], format_description!("[year]-[month]-[day]")).ok();
            let signed_net = Decimal::from_str_exact(&row[net]).ok().filter(|n| n.scale() <= 2);

            if let (true, Some(day), Some(amount)) = (paid, sent, signed_net) {
                let total = totals.entry((row[id].to_owned(), day)).or_insert(Decimal::ZERO);
                *total = total.checked_add(amount)?;
            }

            // A second line, including a refund or adjustment, invalidates the first.
            unique
                .entry(row[id].to_owned())
                .and_modify(|previous| *previous = None)
                .or_insert_with(|| {
                    if !paid
                        || !row[kind].eq_ignore_ascii_case("charge")
                        || row[order].is_empty()
                        || row[order].len() > 128
                        || row[id].len() > 128
                    {
                        return None;
                    }

                    let date = sent?;
                    let money = |s: &str| {
                        let amount = Decimal::from_str_exact(s).ok()?;
                        (amount.scale() <= 2 && amount >= Decimal::ZERO).then_some(amount)
                    };
                    let gross = money(&row[gross])?;
                    let fee = money(&row[fee])?;
                    let net = signed_net?;

                    (net > Decimal::ZERO && gross.checked_sub(fee) == Some(net)).then(|| Payout {
                        id: row[id].to_owned(),
                        order: row[order].to_owned(),
                        date,
                        gross,
                        fee,
                        net,
                    })
                });
        }

        let payouts: Vec<_> = unique.into_values().flatten().collect();

        Some(Self {
            skipped: count - payouts.len(),
            payouts,
            totals,
        })
    }
}

#[cfg(test)]
mod tests {
    use acebau_unit::Decimal;

    use super::PayoutExport;

    const HEADER: &str = "Type,Order,Payout Status,Payout Date,Payout ID,Amount,Fee,Net,Currency\n";
    const CHARGE: &str = "charge,\"#1,2\",paid,2026-03-16,101,120.00,2.50,117.50,EUR\n";

    #[test]
    fn only_a_complete_balanced_single_charge_can_explain_a_payout() {
        let export = PayoutExport::parse(&format!("\u{feff}{HEADER}{CHARGE}")).unwrap();

        assert_eq!(export.skipped, 0);
        assert_eq!(export.payouts[0].order, "#1,2");
        assert_eq!(export.payouts[0].fee, Decimal::new(250, 2));

        for other in ["refund", "charge"] {
            let export = PayoutExport::parse(&format!("{HEADER}{CHARGE}{}", CHARGE.replace("charge", other))).unwrap();

            assert_eq!(export.skipped, 2);
            assert!(export.payouts.is_empty());
        }

        for (original, replacement) in [
            ("paid", "pending"),
            ("charge", "adjustment"),
            ("EUR", "USD"),
            ("101", ""),
            ("2.50", "-1"),
            ("117.50", "117.51"),
            ("2026-03-16", "invalid"),
        ] {
            let export = PayoutExport::parse(&format!("{HEADER}{}", CHARGE.replace(original, replacement))).unwrap();

            assert!(export.payouts.is_empty());
            assert_eq!(export.skipped, 1);
        }

        assert!(PayoutExport::parse("Type,Order\ncharge,#123").is_none());
        assert!(PayoutExport::parse(&HEADER.replace("Type,", "Type,Type,")).is_none());
        assert!(PayoutExport::parse(&format!("{HEADER}charge,incomplete")).is_none());
    }
}
