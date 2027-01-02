//! Every route of the API, one module per resource.

mod accounting;
mod bank;
mod bank_movements;
mod books;
pub mod declarations;
pub mod environments;
pub mod filaments;
pub mod files;
pub mod health;
pub mod invoices;
pub mod machine_models;
pub mod machines;
pub mod materials;
pub mod offers;
mod payouts;
pub mod printed_pieces;
pub mod products;
pub mod purchases;
pub mod receipts;
pub mod referentials;
pub mod sales;
pub mod settings;
pub mod stock;
pub mod suppliers;

use std::time::Duration;

use axum::{Router, extract::DefaultBodyLimit, middleware, routing::get};
use tower_http::trace::TraceLayer;
use utoipa::{OpenApi, openapi::OpenApi as OpenApiDocument};
use utoipa_axum::{router::OpenApiRouter, routes};

use crate::{
    api::{ApiDoc, ApiState},
    buffered_body::BufferBodyLayer,
    cross_origin::CrossOriginGuard,
    json::Json,
    response::ErrorResponse,
    retry::{Backoff, RetryPolicy},
};

/// Every route of the API and its OpenAPI description.
pub struct Routes(OpenApiRouter<ApiState>);

impl Default for Routes {
    fn default() -> Self {
        Self(
            OpenApiRouter::with_openapi(ApiDoc::openapi())
                .routes(routes!(health::health))
                .routes(routes!(accounting::get_accounting))
                .routes(routes!(bank::list_bank_accounts))
                .routes(routes!(payouts::preview_payouts))
                .routes(routes!(payouts::confirm_payout, payouts::detach_payout))
                .routes(routes!(bank::bank_cashflow))
                .routes(routes!(bank_movements::list_bank_movements))
                .routes(routes!(bank_movements::list_bank_candidates))
                .routes(routes!(bank_movements::bank_matches))
                .routes(routes!(
                    bank_movements::bank_transfers,
                    bank_movements::classify_bank_transfer
                ))
                .routes(routes!(
                    bank_movements::classify_bank_movement,
                    bank_movements::reclassify_bank_movement
                ))
                .routes(routes!(bank_movements::create_bank_purchase))
                .routes(routes!(bank_movements::collect_bank_invoice))
                .routes(routes!(
                    declarations::list_declarations,
                    declarations::prepare_declarations
                ))
                .routes(routes!(declarations::get_declaration))
                .routes(routes!(declarations::get_declaration_ca3))
                .routes(routes!(declarations::get_declaration_sales))
                .routes(routes!(
                    declarations::get_declaration_purchases,
                    declarations::select_declaration_purchases
                ))
                .routes(routes!(declarations::file_declaration))
                .routes(routes!(declarations::settle_declaration))
                .routes(routes!(invoices::list_invoices, invoices::register_invoice))
                .routes(routes!(
                    invoices::get_invoice,
                    invoices::revise_invoice,
                    invoices::cancel_invoice
                ))
                .routes(routes!(invoices::invoice_amounts))
                .routes(routes!(invoices::cancel_payment))
                .routes(routes!(invoices::credit_invoice))
                .routes(routes!(invoices::eligible_receipts))
                .routes(routes!(invoices::pay_invoice))
                .routes(routes!(purchases::list_purchases, purchases::create_purchase))
                .routes(routes!(books::export_receipts))
                .routes(routes!(books::export_purchases))
                .routes(routes!(books::export_evidence, books::export_selected_evidence))
                .routes(routes!(purchases::get_purchase, purchases::delete_purchase))
                .routes(routes!(purchases::purchase_amounts))
                .routes(routes!(purchases::purchase_history))
                .routes(routes!(purchases::correct_purchase))
                .routes(routes!(receipts::list_receipts, receipts::create_receipt))
                .routes(routes!(receipts::get_receipt))
                .routes(routes!(sales::receipt_sale, sales::revise_receipt_sale))
                .routes(routes!(sales::invoice_sale, sales::revise_invoice_sale))
                .routes(routes!(receipts::receipt_history))
                .routes(routes!(receipts::correct_receipt))
                .routes(routes!(
                    environments::list_environments,
                    environments::create_environment
                ))
                .routes(routes!(
                    environments::get_environment,
                    environments::update_environment,
                    environments::delete_environment
                ))
                .routes(routes!(environments::get_environment_deletion_impact))
                .routes(routes!(filaments::list_filaments, filaments::create_filament))
                .routes(routes!(filaments::list_filament_brands))
                .routes(routes!(filaments::list_filament_colours))
                .routes(routes!(
                    filaments::get_filament,
                    filaments::update_filament,
                    filaments::delete_filament
                ))
                .routes(routes!(filaments::get_filament_deletion_impact))
                .routes(routes!(filaments::list_filament_offers, filaments::add_filament_offer))
                .routes(routes!(
                    filaments::update_filament_offer,
                    filaments::delete_filament_offer
                ))
                .routes(routes!(
                    machine_models::list_machine_models,
                    machine_models::create_machine_model
                ))
                .routes(routes!(
                    machine_models::get_machine_model,
                    machine_models::update_machine_model,
                    machine_models::delete_machine_model
                ))
                .routes(routes!(machine_models::get_machine_model_deletion_impact))
                .routes(routes!(machine_models::list_machine_model_print_profiles))
                .routes(routes!(machines::list_machines, machines::create_machine))
                .routes(routes!(
                    machines::get_machine,
                    machines::update_machine,
                    machines::delete_machine
                ))
                .routes(routes!(materials::list_materials, materials::create_material))
                .routes(routes!(
                    materials::get_material,
                    materials::update_material,
                    materials::delete_material
                ))
                .routes(routes!(materials::get_material_deletion_impact))
                .routes(routes!(materials::list_material_offers, materials::add_material_offer))
                .routes(routes!(
                    materials::update_material_offer,
                    materials::delete_material_offer
                ))
                .routes(routes!(products::list_products, products::create_product))
                .routes(routes!(
                    products::get_product,
                    products::update_product,
                    products::delete_product
                ))
                .routes(routes!(products::get_product_deletion_impact))
                .routes(routes!(
                    products::list_product_versions,
                    products::create_product_version
                ))
                .routes(routes!(
                    products::get_product_version,
                    products::update_product_version,
                    products::delete_product_version
                ))
                .routes(routes!(products::get_product_version_deletion_impact))
                .routes(routes!(products::get_product_version_figures))
                .routes(routes!(products::preview_recipe_cost))
                .routes(routes!(products::preview_suggested_price))
                .routes(routes!(products::list_current_product_version_figures))
                .routes(routes!(
                    products::list_product_version_files,
                    products::add_product_version_file
                ))
                .routes(routes!(
                    products::update_product_version_file,
                    products::delete_product_version_file
                ))
                .routes(routes!(
                    products::list_product_version_options,
                    products::add_product_version_option
                ))
                .routes(routes!(
                    products::update_product_version_option,
                    products::delete_product_version_option
                ))
                .routes(routes!(products::list_product_variants, products::add_product_variant))
                .routes(routes!(
                    products::get_product_variant,
                    products::update_product_variant,
                    products::delete_product_variant
                ))
                .routes(routes!(products::preview_product_variant_sku))
                .routes(routes!(products::copy_product_variant))
                .routes(routes!(products::regenerate_product_variant_sku))
                .routes(routes!(products::get_product_variant_cost))
                .routes(routes!(products::get_product_variant_figures))
                .routes(routes!(products::list_recipe_lines, products::add_recipe_line))
                .routes(routes!(products::update_recipe_line, products::delete_recipe_line))
                .routes(routes!(
                    printed_pieces::list_printed_pieces,
                    printed_pieces::create_printed_piece
                ))
                .routes(routes!(
                    printed_pieces::get_printed_piece,
                    printed_pieces::update_printed_piece,
                    printed_pieces::delete_printed_piece
                ))
                .routes(routes!(printed_pieces::get_printed_piece_deletion_impact))
                .routes(routes!(
                    printed_pieces::list_printed_piece_versions,
                    printed_pieces::add_printed_piece_version
                ))
                .routes(routes!(
                    printed_pieces::update_printed_piece_version,
                    printed_pieces::delete_printed_piece_version
                ))
                .routes(routes!(printed_pieces::get_printed_piece_version_deletion_impact))
                .routes(routes!(
                    printed_pieces::list_print_profiles,
                    printed_pieces::add_print_profile
                ))
                .routes(routes!(
                    printed_pieces::update_print_profile,
                    printed_pieces::delete_print_profile
                ))
                .routes(routes!(
                    referentials::list_referentials,
                    referentials::create_referential
                ))
                .routes(routes!(
                    referentials::get_referential,
                    referentials::update_referential,
                    referentials::delete_referential
                ))
                .routes(routes!(referentials::get_referential_deletion_impact))
                .routes(routes!(referentials::list_entries, referentials::create_entry))
                .routes(routes!(
                    referentials::get_entry,
                    referentials::update_entry,
                    referentials::delete_entry
                ))
                .routes(routes!(referentials::get_entry_deletion_impact))
                .routes(routes!(settings::get_settings, settings::update_settings))
                .routes(routes!(
                    settings::get_business_settings,
                    settings::update_business_settings
                ))
                .routes(routes!(stock::list_stock))
                .routes(routes!(stock::get_stock_overview))
                .routes(routes!(
                    stock::defects::list_stock_defects,
                    stock::defects::report_stock_defect
                ))
                .routes(routes!(
                    stock::defects::update_stock_defect,
                    stock::defects::remove_stock_defect
                ))
                .routes(routes!(stock::defects::sell_defective_unit))
                .routes(routes!(stock::list_stock_movements, stock::record_stock_movements))
                .routes(routes!(stock::preview_stock_movements))
                .routes(routes!(stock::get_stock, stock::update_stock_bin))
                .routes(routes!(stock::count_stock))
                .routes(routes!(stock::get_stock_trend))
                .routes(routes!(suppliers::list_suppliers, suppliers::create_supplier))
                .routes(routes!(
                    suppliers::get_supplier,
                    suppliers::update_supplier,
                    suppliers::delete_supplier
                ))
                .routes(routes!(suppliers::get_supplier_deletion_impact))
                .routes(routes!(suppliers::list_supplier_offers))
                .routes(routes!(files::list_files))
                .routes(routes!(files::list_file_uses))
                .routes(routes!(files::get_file, files::patch_file, files::delete_file))
                .routes(routes!(files::download_file))
                .merge(
                    OpenApiRouter::new()
                        .routes(routes!(bank::preview_statement))
                        .routes(routes!(bank::confirm_statement))
                        .routes(routes!(files::upload_file))
                        .routes(routes!(declarations::upload_proof))
                        .routes(routes!(declarations::preview_filing))
                        .routes(routes!(invoices::preview_invoice))
                        .routes(routes!(invoices::confirm_invoice))
                        .routes(routes!(invoices::upload_original))
                        .routes(routes!(purchases::upload_evidence))
                        .routes(routes!(purchases::confirm_purchase))
                        // The form limits its own body, after the largest file the API receives.
                        .layer(DefaultBodyLimit::disable()),
                ),
        )
    }
}

impl Routes {
    /// The OpenAPI document describing every route.
    pub fn openapi(self) -> OpenApiDocument {
        self.0.into_openapi()
    }

    /// The router serving every route over `state`, the OpenAPI document and the shared error answers included. It
    /// attempts a request up to three times when a concurrent change forces a rollback.
    pub(crate) fn into_router(self, state: ApiState) -> Router {
        let (router, openapi) = self.0.split_for_parts();

        router
            .route("/api/openapi.json", get(|| async { Json(openapi) }))
            .method_not_allowed_fallback(|| async { ErrorResponse::method_not_allowed() })
            .fallback(|| async { ErrorResponse::not_found() })
            .layer(
                RetryPolicy::new(3, Backoff::exponential(Duration::from_millis(20))).layer(BufferBodyLayer::default()),
            )
            .layer(middleware::from_extractor::<CrossOriginGuard>())
            .layer(TraceLayer::new_for_http())
            .with_state(state)
    }
}

#[cfg(test)]
mod tests {
    use std::{fs, path::PathBuf};

    use axum::{
        body::Body,
        http::{Request, StatusCode, header},
    };
    use serde_json::Value;

    use super::*;
    use crate::testing::TestApp;

    #[tokio::test]
    async fn routing_errors_use_the_shared_error_body() {
        let app = TestApp::without_database();

        for uri in ["/api", "/api/", "/api/unknown", "/machines"] {
            let (status, body) = app.get(uri).await;

            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
            assert_eq!(body["code"], "not_found", "{uri}");
        }

        let request = Request::post("/api/health").body(Body::empty()).unwrap();
        let (status, headers, body) = app.send_json(request).await;

        assert_eq!(status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(body["code"], "method_not_allowed");
        assert!(headers.contains_key(header::ALLOW));
    }

    #[tokio::test]
    async fn openapi_document_is_served() {
        let app = TestApp::without_database();

        let (status, body) = app.get("/api/openapi.json").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(body, serde_json::to_value(Routes::default().openapi()).unwrap());
    }

    #[test]
    fn every_schema_the_openapi_document_refers_to_is_described() {
        let document = serde_json::to_value(Routes::default().openapi()).unwrap();
        let mut values = vec![&document];
        let mut missing = Vec::new();

        while let Some(value) = values.pop() {
            match value {
                Value::Object(object) => {
                    if let Some(Value::String(reference)) = object.get("$ref") {
                        let name = reference.trim_start_matches("#/components/schemas/");

                        if document["components"]["schemas"].get(name).is_none() {
                            missing.push(reference.clone());
                        }
                    }

                    values.extend(object.values());
                }
                Value::Array(items) => values.extend(items),
                _ => {}
            }
        }

        assert!(missing.is_empty(), "undescribed schemas: {missing:?}");
    }

    #[test]
    fn openapi_document_is_up_to_date() {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../web/src/lib/api/openapi.json");
        let committed = fs::read_to_string(&path).unwrap_or_default();
        let current = Routes::default().openapi().to_pretty_json().unwrap() + "\n";

        assert!(
            committed == current,
            "{} is outdated: run `pnpm --dir web openapi`",
            path.display()
        );
    }
}
