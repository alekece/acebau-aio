//! Accounting overview.

use acebau_database::{
    Connection, Database,
    views::accounting::{AccountingFilter, AccountingOverview},
};
use axum::extract::State;

use crate::{json::Json, query::Query, response::ErrorResponse};

/// Shows income, outstanding invoices, payments and global pending actions.
#[utoipa::path(
    get, path = "/api/accounting", tag = "accounting",
    params(AccountingFilter),
    responses(
        (status = OK, description = "Selected months and outstanding work", body = AccountingOverview),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid period or activity", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_accounting(
    State(mut database): State<Database>,
    Query(filter): Query<AccountingFilter>,
) -> Result<Json<AccountingOverview>, ErrorResponse> {
    Ok(Json(database.view::<AccountingOverview>().overview(filter).await?))
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::{routes::bank::tests::import_month, testing::TestApp};

    async fn overview(app: &TestApp, filter: &str) -> Value {
        let (status, body) = app.get(&format!("/api/accounting{filter}")).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        body
    }

    async fn prepare(app: &TestApp, period: &str) -> Value {
        let (status, body) = app.json("POST", "/api/declarations", &json!({"period":period})).await;

        assert_eq!(status, StatusCode::OK, "{body}");

        body["declarations"].clone()
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn the_overview_only_suggests_the_last_closed_month_once(pool: PgPool) {
        let previous: String = sqlx::query_scalar("SELECT to_char(current_date - interval '1 month', 'YYYY-MM-01')")
            .fetch_one(&pool)
            .await
            .unwrap();
        let current: String = sqlx::query_scalar("SELECT to_char(current_date, 'YYYY-MM-01')")
            .fetch_one(&pool)
            .await
            .unwrap();
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"business_start":previous,"vat_liability":"exempt"}))
            .await;

        prepare(&app, &current).await;
        for prepared in [false, true] {
            if prepared {
                prepare(&app, &previous).await;
            }

            let result = overview(&app, "").await;
            let reminders = result["actions"]["declarations"].as_array().unwrap();

            assert_eq!(reminders.len(), 1);
            assert_eq!(reminders[0]["period"], previous);
            assert_eq!(reminders[0]["authority"], "urssaf");
            assert_eq!(reminders[0]["id"].is_number(), prepared);
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn zero_declared_turnover_has_no_contribution_ratio(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"business_start":"2025-11-02"})).await;

        let returns = prepare(&app, "2025-11-01").await;

        app.file_return(
            &format!("/api/declarations/{}", returns[0]["id"]),
            &json!({
                "filing_date":"2025-12-05", "amount":"0", "figures":[{"field":"bnc_services","amount":"0"}],
                "urssaf_charges":[{"social_contributions":"0","training":"0","versement_liberatoire":"0"}]
            }),
        )
        .await;

        let overview = overview(&app, "?year=2025&month=11").await;

        assert_eq!(overview["totals"]["declared"], "0");
        assert_eq!(overview["totals"]["contribution_ratio"], Value::Null);
        assert_eq!(overview["totals"]["net_income"], "0");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn accounting_keeps_non_recoverable_vat_in_purchase_costs(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"business_start":"2025-01-01","vat_liability":"exempt"}))
            .await;
        let purchase = app
            .create(
                "/api/purchases",
                &json!({
                    "supplier":"Paper", "payment_date":"2025-04-19", "payment_method":"Card",
                    "net":"80","vat":"16","other_taxes":"0","gross":"96","professional_share":"0.5",
                    "vat_status":"retained","retained_vat":"8","vat_box":"20"
                }),
            )
            .await;

        assert_eq!(purchase["payment"]["vat_status"], "excluded");
        assert_eq!(purchase["payment"]["retained_vat"], "0");
        assert_eq!(purchase["payment"]["vat"], "16");
        assert!(purchase["payment"]["deduction_month"].is_null());
        assert_eq!(overview(&app, "?year=2025&month=4").await["totals"]["costs"], "48.0");

        app.set_business_dates(json!({"vat_liability":{"from":"2025-01-01"}}))
            .await;
        let mut taxable = purchase["payment"].clone();
        taxable["vat_status"] = json!("retained");
        taxable["retained_vat"] = json!("8");
        taxable["vat_box"] = json!("20");
        taxable["payment_date"] = json!("2025-05-02");
        app.create("/api/purchases", &taxable).await;
        assert_eq!(overview(&app, "?year=2025&month=5").await["totals"]["costs"], "40.0");
        app.set_business_dates(json!({"vat_liability":"exempt"})).await;
        assert_eq!(overview(&app, "?year=2025&month=5").await["totals"]["costs"], "48.0");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn purchases_before_the_start_of_vat_liability_cost_the_full_amount(pool: PgPool) {
        let app = TestApp::new(pool);
        app.set_business_dates(json!({"business_start":"2025-01-01","vat_liability":{"from":"2025-04-15"}}))
            .await;
        let mut payment = json!({
            "supplier":"Mica","payment_date":"2025-04-10","issue_date":"2025-04-10","payment_method":"Card",
            "net":"80","vat":"16","other_taxes":"0","gross":"96","professional_share":"1",
            "vat_status":"retained","retained_vat":"16","vat_box":"20"
        });
        let early = app.create("/api/purchases", &payment).await;
        assert_eq!(early["payment"]["retained_vat"], "0");
        assert_eq!(early["payment"]["vat_status"], "excluded");
        assert_eq!(overview(&app, "?year=2025&month=4").await["totals"]["costs"], "96");

        payment["payment_date"] = json!("2025-05-04");
        payment["issue_date"] = json!("2025-05-02");
        let eligible = app.create("/api/purchases", &payment).await;
        assert_eq!(eligible["payment"]["retained_vat"], "16");
        assert_eq!(overview(&app, "?year=2025&month=5").await["totals"]["costs"], "80");
        app.set_business_dates(json!({"vat_liability":{"from":"2025-05-03"}}))
            .await;
        assert_eq!(overview(&app, "?year=2025&month=5").await["totals"]["costs"], "96");
        app.set_business_dates(json!({"vat_liability":{"from":"2025-05-02"}}))
            .await;
        assert_eq!(overview(&app, "?year=2025&month=5").await["totals"]["costs"], "80");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn accounting_distinguishes_charges_at_filing_from_debits_and_shared_costs(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({
            "business_start":"2025-04-04","vat_liability":{"from":"2025-04-01"},
            "activities":[{"activity":"Clocks","category":"bic_goods"},{"activity":"Lamps","category":"bic_goods"}]
        }))
        .await;

        for (activity, net, gross) in [("Clocks", "100", "120"), ("Lamps", "200", "220")] {
            app.create(
                "/api/receipts",
                &json!({
                    "issue_date":"2025-03-03","collection_date":"2025-04-04","vat_date":"2025-05-01",
                    "customer":"Lodge","origin":"Store","nature":"Work","payment_method":"Card","vat":"20",
                    "activity":activity,"net":net,"gross":gross
                }),
            )
            .await;
        }

        let purchase = app
            .create(
                "/api/purchases",
                &json!({
                    "supplier":"Lodge","reference":"F-7","issue_date":"2025-04-06","payment_date":"2025-04-08",
                    "category":"Supplies","payment_method":"Card","net":"99","vat":"20","other_taxes":"1","gross":"120",
                    "professional_share":"0.5","vat_status":"retained","retained_vat":"10","vat_box":"20",
                    "original_month":"2025-04-01","deduction_month":"2025-05-01","catch_up_reason":"Late evidence"
                }),
            )
            .await;

        let returns = prepare(&app, "2025-04-01").await;
        let vat = format!("/api/declarations/{}", returns[0]["id"]);
        let urssaf = format!("/api/declarations/{}", returns[1]["id"]);
        let april = "?year=2025&month=4";
        let pending = overview(&app, april).await;

        assert_eq!(pending["totals"]["unfiled"], 1);
        assert!(pending["totals"]["net_income"].is_null());
        assert!(pending["totals"]["contribution_ratio"].is_null());
        assert_eq!(pending["actions"]["missing_evidence"], json!([purchase["id"]]));
        assert_eq!(pending["actions"]["declarations"].as_array().unwrap().len(), 4);

        app.file_return(&vat, &json!({"filing_date":"2025-05-18","amount":"30","figures":[]}))
            .await;
        app.file_return(
            &urssaf,
            &json!({
                "filing_date":"2025-05-28","amount":"85","figures":[{"field":"bic_goods","amount":"300"}],
                "urssaf_charges":[
                    {"social_contributions":"80","training":"5","versement_liberatoire":"0"},
                    {"activity":"Clocks","social_contributions":"22","training":"1","versement_liberatoire":"0"},
                    {"activity":"Lamps","social_contributions":"58"}
                ]
            }),
        )
        .await;

        let company = overview(&app, april).await;
        let totals = &company["totals"];

        assert_eq!(totals["turnover"], "300");
        assert_eq!(totals["costs"], "50.0");
        assert_eq!(totals["net_income"], "165.0");
        assert_eq!(totals["declared"], "300");
        assert_eq!(totals["contribution_ratio"], "0.26666666666666666667");
        assert_eq!(totals["urssaf"], "0");
        assert_eq!(totals["vat"], "0");
        assert_eq!(company["monthly"][0]["indicators"], *totals);
        assert_eq!(company["monthly"][0]["activities"][1]["turnover"], "200");
        assert_eq!(company["recent"][0]["activity"], "Lamps");

        let clocks = overview(&app, "?year=2025&month=4&activity=Clocks").await;
        let activity = &clocks["totals"];

        assert_eq!(activity["turnover"], "100");
        assert_eq!(activity["shared"], "50.0");
        assert_eq!(activity["costs"], "0");
        assert_eq!(activity["vat"], "20");
        assert_eq!(activity["urssaf"], "23");
        assert_eq!(activity["net_income"], "77");
        assert_eq!(activity["declared"], "100");
        assert_eq!(clocks["actions"], company["actions"]);
        assert_eq!(clocks["recent"].as_array().unwrap().len(), 1);

        let lamps = overview(&app, "?year=2025&month=4&activity=Lamps").await;

        assert!(lamps["totals"]["urssaf"].is_null());
        assert!(lamps["totals"]["net_income"].is_null());
        assert_eq!(lamps["totals"]["social_contributions"], "58");
        assert_eq!(lamps["totals"]["training"], Value::Null);
        assert_eq!(activity["versement_liberatoire"], "0");

        for path in [vat, urssaf] {
            app.create(&format!("{path}/settlement"), &json!({"payment":"2025-06-02"}))
                .await;
        }

        let year = overview(&app, "?year=2025").await;

        assert_eq!(year["monthly"][0]["indicators"], *totals);
        assert_eq!(year["yearly"][0]["period"], "2025-01-01");
        assert_eq!(year["yearly"][0]["indicators"], year["totals"]);
        assert_eq!(year["yearly"][0]["activities"][1]["turnover"], "200");
        assert_eq!(year["monthly"][1]["indicators"]["turnover"], "0");
        assert_eq!(year["monthly"][2]["indicators"]["urssaf"], "85");
        assert_eq!(year["monthly"][2]["indicators"]["vat"], "30");
        assert_eq!(year["totals"]["contribution_ratio"], totals["contribution_ratio"]);
        assert_eq!(year["actions"]["declarations"].as_array().unwrap().len(), 2);
        assert_eq!(year["totals"]["complete_months"], 1);
        assert_eq!(year["totals"]["complete_income"], "165.0");
        assert!(year["totals"]["net_income"].is_null());

        let mut correction = clocks["recent"][0].clone();
        correction["net"] = json!("110");
        correction["gross"] = json!("130");

        app.create(
            &format!("/api/receipts/{}/corrections", correction["id"]),
            &json!({"receipt":correction,"reason":"Transcription"}),
        )
        .await;

        let corrected = overview(&app, "?year=2025&month=4&activity=Clocks").await;

        assert_eq!(corrected["totals"]["turnover"], "110");
        assert_eq!(corrected["totals"]["declared"], "100");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn accounting_averages_quiet_months_without_inventing_a_base_or_a_refund(pool: PgPool) {
        let app = TestApp::new(pool);

        app.set_business_dates(json!({"business_start":"2025-11-02","vat_liability":{"from":"2025-12-01"}}))
            .await;
        app.create(
            "/api/receipts",
            &json!({
                "collection_date":"2025-11-30","customer":"Lodge","origin":"Store","nature":"Work",
                "payment_method":"Card","vat":"0","activity":"Design","net":"100","gross":"100"
            }),
        )
        .await;

        let november = prepare(&app, "2025-11-01").await;
        let december = prepare(&app, "2025-12-01").await;

        app.file_return(
            &format!("/api/declarations/{}", november[0]["id"]),
            &json!({
                "filing_date":"2025-12-05","amount":"25","figures":[{"field":"bnc_services","amount":"100"}],
                "urssaf_charges":[{"social_contributions":"20","training":"1","versement_liberatoire":"4"}]
            }),
        )
        .await;
        app.file_return(
            &format!("/api/declarations/{}", december[0]["id"]),
            &json!({
                "filing_date":"2026-01-05","amount":"-10","figures":[{"field":"27","amount":"10"}]
            }),
        )
        .await;
        app.file_return(
            &format!("/api/declarations/{}", december[1]["id"]),
            &json!({
                "filing_date":"2026-01-05","amount":"0","figures":[],
                "urssaf_charges":[{"social_contributions":"0","training":"0","versement_liberatoire":"0"}]
            }),
        )
        .await;

        let year = overview(&app, "?year=2025").await;

        assert_eq!(year["totals"]["net_income"], "75");
        assert_eq!(year["totals"]["monthly_average"], "37.5000000000000000");
        assert!(year["totals"]["contribution_ratio"].is_null());
        assert_eq!(
            year["monthly"][0]["indicators"]["contribution_ratio"],
            "0.20000000000000000000"
        );
        assert_eq!(year["monthly"][1]["indicators"]["net_income"], "0");
        assert_eq!(year["actions"]["declarations"].as_array().unwrap().len(), 3);

        app.create(
            "/api/invoices",
            &json!({
                "source":"Orbit","customer":"Lodge","activity":"Design","reference":"F1",
                "issue_date":"2025-10-03","due_date":"2025-11-30",
                "lines":[{"description":"Frame","net":"100","vat":"20"}],
                "net":"100","vat":"20","gross":"120"
            }),
        )
        .await;

        let october = overview(&app, "?year=2025&month=10").await;
        let extended = overview(&app, "?year=2025").await;

        assert_eq!(october["monthly"][0]["activities"][0]["activity"], "Design");
        assert_eq!(october["monthly"][0]["activities"][0]["turnover"], "0");
        assert_eq!(october["totals"]["outstanding"], "120");
        assert_eq!(october["totals"]["unfiled"], 0);
        assert!(october["totals"]["monthly_average"].is_null());
        assert_eq!(extended["monthly"][0]["indicators"], october["totals"]);
        assert_eq!(extended["totals"]["outstanding"], "120");
        assert_eq!(extended["totals"]["months"], 2);
        assert_eq!(extended["totals"]["unfiled"], 0);
        assert_eq!(extended["totals"]["net_income"], "75");
        assert_eq!(extended["totals"]["monthly_average"], "37.5000000000000000");

        app.set_business_dates(json!({"business_start":"2025-12-01","vat_liability":{"from":"2025-12-01"}}))
            .await;

        assert_eq!(overview(&app, "?year=2025").await["totals"], extended["totals"]);

        app.create(
            "/api/purchases",
            &json!({
                "supplier":"Lodge","activity":"Print","reference":"F-8","issue_date":"2025-10-12","payment_date":"2025-10-13",
                "category":"Supplies","payment_method":"Card","net":"10","vat":"2","other_taxes":"0","gross":"12",
                "professional_share":"1","vat_status":"retained","retained_vat":"2","vat_box":"20",
                "original_month":"2025-10-01","deduction_month":"2025-10-01"
            }),
        )
        .await;

        let spending = overview(&app, "?year=2025").await;

        assert_eq!(spending["monthly"][0]["activities"][1]["activity"], "Print");
        assert_eq!(spending["monthly"][0]["activities"][1]["turnover"], "0");
        // October predates VAT liability, so the entire payment counts as a cost.
        assert_eq!(spending["monthly"][0]["indicators"]["net_income"], "-12");
        assert_eq!(spending["totals"]["costs"], "12");
        assert_eq!(spending["totals"]["net_income"], "63");
        assert_eq!(spending["totals"]["monthly_average"], "31.5000000000000000");
        assert_eq!(spending["totals"]["complete_income"], "75");

        app.create(
            "/api/receipts",
            &json!({
                "collection_date":"2025-10-15","customer":"Lodge","origin":"Store","nature":"Work",
                "payment_method":"Card","vat":"0","activity":"Design","net":"20","gross":"20"
            }),
        )
        .await;

        let collected = overview(&app, "?year=2025").await;
        let october = overview(&app, "?year=2025&month=10").await;

        assert_eq!(collected["totals"]["turnover"], "120");
        assert_eq!(collected["totals"]["net_income"], "83");
        assert_eq!(collected["totals"]["complete_income"], "75");
        assert_eq!(october["totals"]["net_income"], "8");
        assert!(october["totals"]["complete_income"].is_null());
        assert!(october["totals"]["monthly_average"].is_null());
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn accounting_counts_only_unique_bank_suggestions_across_activities(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");

        import_month(&app).await;

        let receipt = json!({
            "collection_date":"2030-02-01","customer":"Lodge","activity":"Design","origin":"Store",
            "nature":"Sale","payment_method":"Transfer","net":"100","vat":"20","gross":"120"
        });

        app.create("/api/receipts", &receipt).await;
        assert_eq!(overview(&app, "?activity=Print").await["actions"]["suggestions"], 1);

        app.create("/api/receipts", &receipt).await;
        assert_eq!(overview(&app, "").await["actions"]["suggestions"], 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn accounting_keeps_pending_work_global_and_transfers_out_of_costs(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "16 KiB");
        let invoice = app
            .create(
                "/api/invoices",
                &json!({
                    "source":"Orbit","customer":"Lodge","activity":"Design","reference":"F1",
                    "issue_date":"2020-03-03","due_date":"2020-03-31",
                    "lines":[{"description":"Frame","net":"100","vat":"20"}],
                    "net":"100","vat":"20","gross":"120"
                }),
            )
            .await;

        import_month(&app).await;
        let overview_before = overview(&app, "").await;

        assert_eq!(overview_before["totals"]["outstanding"], "120");
        assert!(overview_before["totals"]["net_income"].is_null());
        assert_eq!(
            overview_before["totals"]["unfiled"],
            overview_before["totals"]["months"]
        );
        assert_eq!(overview_before["actions"]["overdue"], json!([invoice["id"]]));

        let movements = app.get("/api/bank-movements?search=vir-001").await.1;
        let uri = format!("/api/bank-movements/{}/classification", movements[1]["id"]);

        assert_eq!(
            app.json("PUT", &uri, &json!({"category":"reserve_transfer"})).await.0,
            StatusCode::OK
        );

        let filtered = overview(&app, "?year=2025&activity=Clocks").await;

        assert_eq!(filtered["totals"]["outstanding"], "0");
        assert_eq!(filtered["actions"]["overdue"], overview_before["actions"]["overdue"]);
        assert_eq!(
            filtered["actions"]["unclassified"],
            overview_before["actions"]["unclassified"].as_u64().unwrap() - 1
        );
        assert_eq!(overview(&app, "").await["totals"]["costs"], "0");

        for query in ["month=2", "year=2025&month=13", "year=0", "activity=%20"] {
            assert_eq!(
                app.get(&format!("/api/accounting?{query}")).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }
    }
}
