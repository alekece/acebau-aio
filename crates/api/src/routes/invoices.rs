//! Issued invoices and the amounts still due.

use acebau_database::{
    Connection, Database, Record,
    models::{
        CreditNote, DocumentPurpose, File, FinancialDocument, Invoice, InvoiceAmounts, InvoiceAmountsInput,
        InvoiceCollection, InvoiceId, InvoicePayment, IssuedInvoice, ProductId, Receipt, ReceiptId,
    },
    views::ProductCandidate,
};
use acebau_financial::{invoice::Invoice as PrintedInvoice, pdf::Pdf};
use axum::{
    extract::{FromRef, FromRequest, Request, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use tokio::task::spawn_blocking;
use utoipa::ToSchema;

use crate::{
    file::{FileLibrary, FileUpload},
    json::{Json, JsonFile},
    multipart::FileForm,
    path::Path,
    response::ErrorResponse,
};

type InvoiceRecord = Record<Invoice>;
type ReceiptRecord = Record<Receipt>;
type FileRecord = Record<File>;

/// An invoice upload within the size limits for uploads and previews.
pub(super) struct InvoicePdf(Vec<u8>);

/// A manually entered invoice and its optional full payment.
#[derive(Deserialize, ToSchema)]
pub struct InvoiceRegistration {
    #[serde(flatten)]
    invoice: IssuedInvoice,
    collection: Option<InvoiceCollection>,
}

/// A reviewed sales invoice and its PDF, JPEG or PNG original.
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct InvoiceConfirmation {
    invoice: IssuedInvoice,
    file: JsonFile,
    collection: Option<InvoiceCollection>,
}

impl<S: Send + Sync> FromRequest<S> for InvoiceConfirmation
where
    FileLibrary: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        JsonFile::read(request, FileLibrary::from_ref(state).file_limit()).await
    }
}

/// Printed invoice details or a prompt to enter an unreadable or unsupported invoice by hand.
#[derive(Serialize, ToSchema)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum InvoicePreview {
    Parsed {
        invoice: Box<PrintedInvoice>,
        /// Whether the printed amounts add up.
        totals_agree: bool,
        /// One product ID per printed line, in order. A null means the line needs manual review.
        product_suggestions: Vec<Option<ProductId>>,
    },
    ManualEntry,
}

impl InvoicePdf {
    async fn preview(self, database: &mut Database) -> Result<InvoicePreview, ErrorResponse> {
        let invoice = spawn_blocking(move || {
            Pdf::load_with_options(&self.0, PrintedInvoice::pdf_options())
                .ok()
                .as_ref()
                .and_then(PrintedInvoice::from_pdf)
        })
        .await
        .map_err(|_| ErrorResponse::unavailable())?;

        let Some(invoice) = invoice else {
            return Ok(InvoicePreview::ManualEntry);
        };

        let products = database.view::<ProductCandidate>().fetch_all().await?;

        Ok(InvoicePreview::Parsed {
            totals_agree: invoice.totals_agree(),
            product_suggestions: invoice
                .lines
                .iter()
                .map(|line| ProductCandidate::suggest(&products, line))
                .collect(),
            invoice: Box::new(invoice),
        })
    }
}

impl<S: Send + Sync> FromRequest<S> for InvoicePdf
where
    FileLibrary: FromRef<S>,
{
    type Rejection = ErrorResponse;

    async fn from_request(request: Request, state: &S) -> Result<Self, ErrorResponse> {
        let limit = FileLibrary::from_ref(state)
            .limited_to(PrintedInvoice::pdf_options().max_file_size)
            .file_limit();

        let body: JsonFile = JsonFile::read(request, limit).await?;
        let (_, bytes) = body.into_bytes()?;

        if bytes.len() > limit {
            return Err(ErrorResponse::file_too_large());
        }

        Ok(Self(bytes))
    }
}

/// Calculates an invoice's gross amount and checks any lines against its totals.
#[utoipa::path(
    post, path = "/api/invoices/amounts", tag = "invoices",
    request_body = InvoiceAmountsInput,
    responses(
        (status = OK, description = "Invoice amounts", body = InvoiceAmounts),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid invoice amounts", body = ErrorResponse),
    ),
)]
pub async fn invoice_amounts(
    Json(breakdown): Json<InvoiceAmountsInput>,
) -> Result<Json<InvoiceAmounts>, ErrorResponse> {
    Ok(Json(breakdown.amounts()?))
}

/// Lists invoices in due date order.
#[utoipa::path(
    get, path = "/api/invoices", tag = "invoices",
    responses(
        (status = OK, description = "The invoices", body = Vec<InvoiceRecord>),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn list_invoices(State(mut database): State<Database>) -> Result<Json<Vec<InvoiceRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().fetch_all().await?))
}

/// Records an externally issued invoice.
#[utoipa::path(
    post, path = "/api/invoices", tag = "invoices",
    request_body = InvoiceRegistration,
    responses(
        (status = CREATED, description = "The invoice", body = InvoiceRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed or inconsistent invoice, or duplicate source and reference", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn register_invoice(
    State(mut database): State<Database>,
    Json(body): Json<InvoiceRegistration>,
) -> Result<(StatusCode, Json<InvoiceRecord>), ErrorResponse> {
    Ok((
        StatusCode::CREATED,
        Json(
            database
                .repository::<Invoice>()
                .register(&body.invoice, body.collection)
                .await?,
        ),
    ))
}

/// Previews a supported invoice PDF without saving the file or recording an invoice or payment.
#[utoipa::path(
    post, path = "/api/invoices/preview", tag = "invoices",
    request_body = JsonFile,
    responses(
        (status = OK, description = "Printed invoice details for review, or manual entry for an unreadable or unsupported document", body = InvoicePreview),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid file name, JSON or base64 content", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the preview size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The preview could not be completed", body = ErrorResponse),
    ),
)]
pub(super) async fn preview_invoice(
    State(mut database): State<Database>,
    file: InvoicePdf,
) -> Result<Json<InvoicePreview>, ErrorResponse> {
    Ok(Json(file.preview(&mut database).await?))
}

/// Confirms a reviewed sales invoice with its original and optional full payment.
#[utoipa::path(
    post, path = "/api/invoices/confirm", tag = "invoices",
    request_body = InvoiceConfirmation,
    responses(
        (status = CREATED, description = "The invoice with its original", body = InvoiceRecord),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid invoice or original, duplicate source and reference, or file already kept as a sales invoice", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn confirm_invoice(
    State(mut library): State<FileLibrary>,
    body: InvoiceConfirmation,
) -> Result<(StatusCode, Json<InvoiceRecord>), ErrorResponse> {
    let file = library.receive(FileUpload::Json(body.file)).await?;
    let invoice = library.confirm_invoice(&body.invoice, body.collection, file).await?;

    Ok((StatusCode::CREATED, Json(invoice)))
}

/// Reads an invoice and its current balance.
#[utoipa::path(
    get, path = "/api/invoices/{invoice_id}", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    responses(
        (status = OK, description = "The invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn get_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().fetch_by_id(id).await?))
}

/// Corrects an invoice and the corresponding details in the receipts book.
#[utoipa::path(
    put, path = "/api/invoices/{invoice_id}", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body = IssuedInvoice,
    responses(
        (status = OK, description = "The corrected invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid invoice or conflict with payments or credits", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn revise_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    Json(issued): Json<IssuedInvoice>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().revise(id, &issued).await?))
}

/// Removes an invoice and all its payments from current totals.
#[utoipa::path(
    delete, path = "/api/invoices/{invoice_id}", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    responses(
        (status = NO_CONTENT, description = "The invoice was withdrawn"),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented cancellation", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn cancel_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
) -> Result<StatusCode, ErrorResponse> {
    database.repository::<Invoice>().cancel(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Removes one collection from the book and reopens its balance.
#[utoipa::path(
    delete, path = "/api/invoices/{invoice_id}/payments/{receipt_id}", tag = "invoices",
    params(
        ("invoice_id" = InvoiceId, Path, description = "The invoice identifier"),
        ("receipt_id" = ReceiptId, Path, description = "The collection identifier"),
    ),
    responses(
        (status = OK, description = "The invoice with its new balance", body = InvoiceRecord),
        (status = NOT_FOUND, description = "No such payment on this invoice", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented cancellation", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn cancel_payment(
    State(mut database): State<Database>,
    Path((id, receipt)): Path<(InvoiceId, ReceiptId)>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(
        database.repository::<Invoice>().cancel_payment(id, receipt).await?,
    ))
}

/// Reduces the balance without adding a receipt.
#[utoipa::path(
    post, path = "/api/invoices/{invoice_id}/credits", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body = CreditNote,
    responses(
        (status = OK, description = "The invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed, duplicate or inconsistent credit note", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn credit_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    Json(body): Json<CreditNote>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().credit(id, &body).await?))
}

/// Lists unallocated receipts that fit the invoice's remaining net and VAT, newest collections first.
#[utoipa::path(
    get, path = "/api/invoices/{invoice_id}/receipts/eligible", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    responses(
        (status = OK, description = "Receipts the invoice can accept", body = Vec<ReceiptRecord>),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed invoice identifier", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn eligible_receipts(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
) -> Result<Json<Vec<ReceiptRecord>>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().eligible_receipts(id).await?))
}

/// Applies one receipt. Repeat a new payment with the same key and values to retrieve the current invoice.
#[utoipa::path(
    post, path = "/api/invoices/{invoice_id}/payments", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body = InvoicePayment,
    responses(
        (status = OK, description = "The invoice", body = InvoiceRecord),
        (status = NOT_FOUND, description = "Unknown invoice or receipt", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Malformed or inconsistent payment, or key already used for a different payment", body = ErrorResponse),
        (status = CONFLICT, description = "Concurrent changes prevented the update", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn pay_invoice(
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    Json(body): Json<InvoicePayment>,
) -> Result<Json<InvoiceRecord>, ErrorResponse> {
    Ok(Json(database.repository::<Invoice>().pay(id, body).await?))
}

/// Retains an invoice original or replacement. Earlier versions remain downloadable.
#[utoipa::path(
    post, path = "/api/invoices/{invoice_id}/originals", tag = "invoices",
    params(("invoice_id" = InvoiceId, Path, description = "The invoice identifier")),
    request_body(content((FileForm = "multipart/form-data"), (JsonFile = "application/json"))),
    responses(
        (status = CREATED, description = "The new current file", body = FileRecord),
        (status = NOT_FOUND, description = "Unknown invoice", body = ErrorResponse),
        (status = UNPROCESSABLE_ENTITY, description = "Invalid upload or file other than PDF, JPEG or PNG", body = ErrorResponse),
        (status = PAYLOAD_TOO_LARGE, description = "The upload exceeds the size limit", body = ErrorResponse),
        (status = SERVICE_UNAVAILABLE, description = "The database or storage cannot be reached", body = ErrorResponse),
    ),
)]
pub async fn upload_original(
    State(file_library): State<FileLibrary>,
    State(mut database): State<Database>,
    Path(id): Path<InvoiceId>,
    upload: FileUpload,
) -> Result<(StatusCode, Json<FileRecord>), ErrorResponse> {
    let file = file_library.receive(upload).await?;

    let document = FinancialDocument {
        purpose: DocumentPurpose::SalesInvoice,
        record_id: id.0,
    };

    let original = file_library.create(&mut database, file, None, Some(document)).await?;

    Ok((StatusCode::CREATED, Json(original)))
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use acebau_database::types::FileName;
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::{json::JsonFile, testing::TestApp};

    const CONFIRM: &str = "/api/invoices/confirm";
    const PREVIEW: &str = "/api/invoices/preview";
    const INDY_ROWS: &str = r"140 Atelier Mauve|505 Boutique Étoile
60 Facture F-203105-42
60 Émise le 07/05/2031
60 Libellé|320 Quantité|420 Prix unitaire HT|560 TVA|675 Total HT
60 Vase|390 3|460 12,3456 €|555 20,00 %|675 37,04 €
60 Échéance de paiement|450 Total HT|675 37,04 €
60 31/05/2031|450 Remise globale|675 -2,04 €
450 Total HT final|675 35,00 €
450 TVA|675 7,00 €
450 Total TTC|675 42,00 €";

    const SHOPIFY_ROWS: &str = "250 Date d'émission
250 4 février 2032
250 Numéro de facture|610 Total de la facture
40 FACTURE
250 INV-FR-902|690 27,60 €
250 Date de fourniture
250 6 février 2032
40 Facturer à|250 Expédier à
40 Boutique Azur|250 Dépôt
40 8 rue du Lys
40 Description|360 Quantité|460 Prix unitaire|560 Taux de TVA|710 Montant
40 Vase|405 2|490 8,00 €|610 20 %|720 16,00 €
710 -1,00 €
40 Tasse|405 1|490 5,00 €|610 20 %|720 5,00 €
440 Sous-total|720 20,00 €
440 TVA|475 (20 %)|720 4,00 €
440 Expédition|720 3,00 €
440 Expédition TVA|540 (20 %)|720 0,60 €
440 Total|720 27,60 €";

    const ANKORSTORE_HEADER: &str = "400 Commande n°54 du 03/02/2032
400 N° de facture : FR2032XY-901
400 Date de facture : 04/02/2032
400 Date d'échéance : 04/03/2032
40 Facture émise au nom et pour le compte de :|400 Adresse de facturation :
40 Atelier Mauve|400 Boutique Azur
40 3 rue Bleue|400 8 rue du Lys";

    const ANKORSTORE_ITEMS: &str = "40 Description|340 Prix unitaire HT|440 Quantité|520 Total HT
40 Vase
40 Origine: France
40 SKU: VAS|360 8,00 €|480 2|530 16,00 €
40 TVA: 20%
40 HS Code: -
40 Tasse
40 Origine: France
40 SKU: TAS|360 4,00 €|480 1|530 4,00 €
40 TVA: 20%
40 HS Code: -";

    const ANKORSTORE_FOOTER: &str = "40 Facture éditée par Ankorstore, SAS";

    #[derive(PartialEq, Eq)]
    enum TextLayout {
        Horizontal,
        OffsetArray,
        OffsetString,
    }

    fn pdf(content: &str, creator: &str, fonts: usize) -> String {
        pdf_pages(&[content], creator, fonts)
    }

    fn pdf_pages(pages: &[&str], creator: &str, fonts: usize) -> String {
        let aliases = (1..=fonts).map(|id| format!("/F{id} 3 0 R ")).collect::<String>();

        let kids = (0..pages.len())
            .map(|i| format!("{} 0 R ", 5 + i * 2))
            .collect::<String>();

        let mut objects = vec![
            "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
            format!("<< /Type /Pages /Count {} /Kids [{kids}] >>", pages.len()),
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_owned(),
            format!("<< /Creator ({creator}) >>"),
        ];

        for content in pages {
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 842 595] \
                /Resources << /Font << {aliases} >> >> /Contents {} 0 R >>",
                objects.len() + 2
            ));
            objects.push(format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()));
        }

        let size = objects.len() + 1;
        let mut pdf = String::from("%PDF-1.7\n");
        let mut xref = format!("xref\n0 {size}\n0000000000 65535 f \n");

        for (index, object) in objects.into_iter().enumerate() {
            writeln!(xref, "{:010} 00000 n ", pdf.len()).unwrap();
            writeln!(pdf, "{} 0 obj\n{object}\nendobj", index + 1).unwrap();
        }

        let offset = pdf.len();

        write!(
            pdf,
            "{xref}trailer\n<< /Size {size} /Root 1 0 R /Info 4 0 R >>\nstartxref\n{offset}\n%%EOF\n"
        )
        .unwrap();

        pdf
    }

    fn indy_pdf(rows: &str) -> String {
        invoice_pdf(rows, "indy.fr", 1)
    }

    fn invoice_pdf(rows: &str, creator: &str, fonts: usize) -> String {
        pdf(&invoice_content(rows, TextLayout::Horizontal), creator, fonts)
    }

    fn invoice_content(rows: &str, layout: TextLayout) -> String {
        let mut content = String::new();

        for (index, row) in rows.lines().enumerate() {
            let y = if layout == TextLayout::Horizontal {
                40 + index * 30
            } else {
                800 - index * 20
            };

            for cell in row.split('|') {
                let (x, label) = cell.split_once(' ').unwrap();

                match layout {
                    TextLayout::Horizontal => write!(content, "BT /F1 9 Tf 1 0 0 -1 {x} {y} Tm <").unwrap(),
                    TextLayout::OffsetArray => write!(content, "BT /F1 9 Tf {x} {y} Td [<").unwrap(),
                    TextLayout::OffsetString => write!(content, "BT /F1 9 Tf ET BT {x} {y} Td <").unwrap(),
                }

                for glyph in label.chars() {
                    let code = if glyph == '€' { 0x80 } else { glyph as u8 };

                    write!(content, "{code:02X}").unwrap();
                }

                content.push_str(if layout == TextLayout::OffsetArray {
                    ">] TJ ET\n"
                } else {
                    "> Tj ET\n"
                });
            }
        }

        content
    }

    async fn preview(app: &TestApp, bytes: &[u8]) -> (StatusCode, Value) {
        let file = JsonFile::empty(FileName::new("invoice.pdf").unwrap()).with_bytes(bytes);

        app.json("POST", PREVIEW, &json!(file)).await
    }

    fn invoice() -> Value {
        json!({"source":"Orbit","customer":"Lodge","activity":"Design","reference":"F1",
            "issue_date":"2020-03-03","due_date":"2020-03-31",
            "lines":[{"description":"Frame","net":"70","vat":"14"},{"description":"Base","net":"30","vat":"6"}],
            "net":"100","vat":"20","gross":"120"})
    }

    fn confirmation(name: &str, bytes: &[u8]) -> Value {
        let file = JsonFile::empty(FileName::new(name).unwrap()).with_bytes(bytes);

        json!({"file": file, "invoice": invoice()})
    }

    fn receipt(date: &str, net: &str, vat: &str, gross: &str) -> Value {
        json!({"collection_date":date,"issue_date":null,"vat_date":null,
            "customer":"Lodge","activity":"Design","reference":null,"origin":"Store","nature":"Sale",
            "payment_method":"Card","net":net,"vat":vat,"gross":gross})
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn manual_invoice_collects_once_and_only_in_the_selected_months(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut issued = invoice();

        let (_, totals) = app
            .json(
                "POST",
                "/api/invoices/amounts",
                &json!({"net":"99.99","vat":"20.01","lines":issued["lines"]}),
            )
            .await;
        assert_eq!(totals, json!({"gross":"120","lines_agree":false}));

        issued["due_date"] = Value::Null;
        issued["lines"] = json!([]);
        issued["sales_channel"] = json!("Direct");
        issued["collection"] = json!({"collection_date": "2020-04-04", "payment_method": "Card"});

        let created = app.create("/api/invoices", &issued).await;
        assert_eq!(created["collected"], "120");
        assert_eq!(created["outstanding"], "0");
        assert_eq!(created["overdue"], false);
        assert_eq!(
            app.json("POST", "/api/invoices", &issued).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(
            app.get("/api/receipts?months=3,5").await.1["page"]["records"],
            json!([])
        );
        assert_eq!(
            app.get("/api/receipts?months=13").await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let book = app.get("/api/receipts?months=2,4").await.1;
        assert_eq!(book["totals"]["gross"], "120");
        assert_eq!(book["page"]["records"][0]["origin"], "Direct");
        assert_eq!(book["page"]["records"][0]["collection_date"], "2020-04-04");
        app.assert_workbook("/api/receipts/export?months=2,4", &[("E2", "F1")])
            .await;

        let path = format!("/api/invoices/{}", created["id"]);
        let mut changed = created["issued"].clone();
        changed["customer"] = json!("Lotus");
        changed["reference"] = json!("F2");
        assert_eq!(app.json("PUT", &path, &changed).await.0, StatusCode::OK);
        let corrected = app.get("/api/receipts").await.1;
        assert_eq!(corrected["page"]["records"][0]["customer"], "Lotus");
        assert_eq!(corrected["page"]["records"][0]["reference"], "F2");
        assert_eq!(corrected["totals"]["gross"], "120");
        changed["gross"] = json!("110");
        assert_eq!(
            app.json("PUT", &path, &changed).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/receipts").await.1, corrected);

        let entry = &created["receipt_ids"][0];
        let cancel = format!("{path}/payments/{entry}");
        assert_eq!(app.delete(&cancel).await.1["outstanding"], "120");
        assert_eq!(app.get("/api/receipts").await.1["page"]["records"], json!([]));
        assert_eq!(
            app.get(&format!("/api/receipts/{entry}/history"))
                .await
                .1
                .as_array()
                .unwrap()
                .len(),
            2
        );

        let pay =
            json!({"balance":{"key":"once","collection_date":"2020-04-08","payment_method":"Transfer","gross":"120"}});
        let uri = format!("{path}/payments");
        let (status, paid) = app.json("POST", &uri, &pay).await;
        assert_eq!(status, StatusCode::OK, "{paid}");
        assert_eq!(app.json("POST", &uri, &pay).await.1, paid);
        assert_eq!(app.get("/api/receipts").await.1["totals"]["gross"], "120");
        assert_eq!(app.delete(&path).await.0, StatusCode::NO_CONTENT);
        assert_eq!(app.get(&path).await.0, StatusCode::NOT_FOUND);
        assert_eq!(app.get("/api/receipts").await.1["page"]["records"], json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn eligible_receipts_fit_the_unpaid_net_and_vat(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut issued = invoice();

        issued["lines"] = json!([{"description":"Frame","net":"20","vat":"4"}]);
        issued["net"] = json!("20");
        issued["vat"] = json!("4");
        issued["gross"] = json!("24");

        let created = app.create("/api/invoices", &issued).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let eligible = format!("{uri}/receipts/eligible");
        let payments = format!("{uri}/payments");
        let half = receipt("2020-04-04", "10", "2", "12");
        let first = json!({"new":{"key":"P1","receipt":half}});

        assert_eq!(app.json("POST", &payments, &first).await.1["outstanding"], "12");

        for amounts in [
            receipt("2020-04-04", "20", "4", "24"),
            receipt("2020-04-04", "11", "1", "12"),
            receipt("2020-04-04", "9", "3", "12"),
        ] {
            let entry = app.create("/api/receipts", &amounts).await;
            let link = json!({"existing":{"receipt_id":entry["id"]}});

            assert_eq!(
                app.json("POST", &payments, &link).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let mut matching = half;

        matching["reference"] = issued["reference"].clone();
        matching["issue_date"] = issued["issue_date"].clone();

        let entry = app.create("/api/receipts", &matching).await;
        let link = json!({"existing":{"receipt_id":entry["id"]}});

        assert_eq!(app.get(&eligible).await, (StatusCode::OK, json!([entry])));
        assert_eq!(app.json("POST", &payments, &link).await.1["outstanding"], "0");
        assert_eq!(app.get(&eligible).await.1, json!([]));
        assert_eq!(
            app.get("/api/invoices/0/receipts/eligible").await.0,
            StatusCode::NOT_FOUND
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn eligible_receipts_respect_credit_notes_and_invoice_details(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let eligible = format!("{uri}/receipts/eligible");
        let full = receipt("2020-04-04", "100", "20", "120");
        let entry = app.create("/api/receipts", &full).await;

        for (field, value) in [
            ("customer", "Other"),
            ("activity", "Studio"),
            ("reference", "F2"),
            ("issue_date", "2020-03-04"),
        ] {
            let mut other = full.clone();

            other[field] = json!(value);
            app.create("/api/receipts", &other).await;
        }

        assert_eq!(app.get(&eligible).await.1, json!([entry]));

        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"0","vat":"1","gross":"1"});
        let (_, credited) = app.json("POST", &format!("{uri}/credits"), &note).await;

        assert_eq!(credited["outstanding"], "119");
        assert_eq!(app.get(&eligible).await.1, json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoices_count_only_collections_in_the_book(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let payments = format!("{uri}/payments");

        assert_eq!(created["issued"], invoice());
        assert_eq!(created["outstanding"], "120");
        assert_eq!(created["overdue"], true);
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);

        let first = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","16","4","20")}});
        let (status, partial) = app.json("POST", &payments, &first).await;

        assert_eq!(status, StatusCode::OK, "{partial}");
        assert_eq!(partial["outstanding"], "100");
        assert_eq!(app.json("POST", &payments, &first).await.1, partial);

        let same_day = json!({"new":{"key":"P2","receipt":receipt("2020-04-04","17","3","20")}});

        assert_eq!(app.json("POST", &payments, &same_day).await.1["outstanding"], "80");

        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"17","vat":"3","gross":"20"});
        let credits = format!("{uri}/credits");
        let (status, credited) = app.json("POST", &credits, &note).await;

        assert_eq!(status, StatusCode::OK, "{credited}");
        assert_eq!(credited["credit_notes"], json!([note]));
        assert_eq!(credited["outstanding"], "60");
        assert_eq!(
            app.json("POST", &credits, &note).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let changed = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","5","1","6")}});

        assert_eq!(
            app.json("POST", &payments, &changed).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let last = json!({"new":{"key":"P3","receipt":receipt("2020-05-01","50","10","60")}});
        let (_, paid) = app.json("POST", &payments, &last).await;

        assert_eq!(paid["outstanding"], "0");
        assert_eq!(paid["overdue"], false);
        assert_eq!(paid["issued"], invoice());
        assert_eq!(app.json("POST", &payments, &last).await.1, paid);
        assert_eq!(app.get("/api/invoices").await.1, json!([paid]));

        let (_, book) = app.get("/api/receipts").await;
        let receipts = &book["page"]["records"];

        assert_eq!(book["page"]["total"], 3);
        assert_eq!(book["totals"]["gross"], "100");
        assert_eq!(receipts[0]["reference"], "F1");
        assert_eq!(receipts[0]["issue_date"], "2020-03-03");
        assert_eq!(receipts[0]["collection_date"], "2020-05-01");
        assert_eq!(receipts[1]["collection_date"], "2020-04-04");
        assert_eq!(
            paid["receipt_ids"],
            json!([receipts[2]["id"], receipts[1]["id"], receipts[0]["id"]])
        );
        assert_eq!(
            paid["receipts"],
            json!([
                {"receipt_id": receipts[2]["id"], "collection_date": receipts[2]["collection_date"]},
                {"receipt_id": receipts[1]["id"], "collection_date": receipts[1]["collection_date"]},
                {"receipt_id": receipts[0]["id"], "collection_date": receipts[0]["collection_date"]},
            ])
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn linking_a_historical_invoice_preserves_the_receipt_and_checks_later_corrections(pool: PgPool) {
        let app = TestApp::new(pool);
        let original = receipt("2020-03-27", "100", "20", "120");
        let mut issued = invoice();

        issued["issue_date"] = json!("2020-03-05");
        issued["due_date"] = json!("2020-04-04");

        let entry = app.create("/api/receipts", &original).await;
        let book = app.get("/api/receipts").await;
        let created = app.create("/api/invoices", &issued).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let link = json!({"existing":{"receipt_id":entry["id"]}});
        let payments = format!("{uri}/payments");

        assert_eq!(created["receipts"], json!([]));
        assert_eq!(app.get("/api/invoices").await, (StatusCode::OK, json!([created])));

        let (status, paid) = app.json("POST", &payments, &link).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(paid["outstanding"], "0");
        assert_eq!(
            paid["receipts"],
            json!([{"receipt_id": entry["id"], "collection_date": "2020-03-27"}])
        );
        assert_eq!(app.get("/api/invoices").await, (StatusCode::OK, json!([paid])));
        assert_eq!(app.get(&uri).await, (StatusCode::OK, paid.clone()));
        assert_eq!(app.json("POST", &payments, &link).await.1, paid);
        assert_eq!(app.get("/api/receipts").await, book);
        assert_eq!(app.get("/api/receipts?search=f1").await, book);
        app.assert_workbook("/api/receipts/export?search=f1", &[("E2", "F1"), ("G2", "2020-03-05")])
            .await;

        let mut other = issued;

        other["reference"] = json!("F2");

        let second = app.create("/api/invoices", &other).await;
        let other_payments = format!("/api/invoices/{}/payments", second["id"]);

        assert_eq!(
            app.json("POST", &other_payments, &link).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let corrections = format!("/api/receipts/{}/corrections", entry["id"]);
        let mut wrong = original.clone();

        wrong["customer"] = json!("Orbit");

        let invalid = json!({"reason":"Customer","receipt":wrong});

        assert_eq!(
            app.json("POST", &corrections, &invalid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/receipts").await, book);

        let correction = json!({"reason":"Deposit","receipt":receipt("2020-03-28","50","10","60")});

        let corrected = app.create(&corrections, &correction).await;
        let (status, updated) = app.get(&uri).await;
        let history_uri = format!("/api/receipts/{}/history", entry["id"]);
        let (history_status, history) = app.get(&history_uri).await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(updated["outstanding"], "60");
        assert_eq!(updated["receipt_ids"], paid["receipt_ids"]);
        assert_eq!(
            updated["receipts"],
            json!([{"receipt_id": entry["id"], "collection_date": corrected["collection_date"]}])
        );
        assert_eq!(corrected["collection_date"], "2020-03-28");
        assert_eq!(
            app.get("/api/invoices").await,
            (StatusCode::OK, json!([updated, second]))
        );
        assert_eq!(history_status, StatusCode::OK);
        assert_eq!(history[0]["receipt"]["collection_date"], "2020-03-27");
        assert_eq!(history[1]["receipt"]["collection_date"], "2020-03-28");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoices_settled_by_credit_have_no_collections(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"100","vat":"20","gross":"120"});
        let (status, credited) = app.json("POST", &format!("{uri}/credits"), &note).await;

        assert_eq!(status, StatusCode::OK, "{credited}");
        assert_eq!(credited["outstanding"], "0");
        assert_eq!(credited["receipt_ids"], json!([]));
        assert_eq!(credited["receipts"], json!([]));
        assert_eq!(app.get("/api/invoices").await, (StatusCode::OK, json!([credited])));
        assert_eq!(app.get(&uri).await, (StatusCode::OK, credited));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn inconsistent_invoices_and_allocations_leave_no_book_entry(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut invalid = invoice();

        invalid["lines"][0]["net"] = json!("69");

        assert_eq!(
            app.json("POST", "/api/invoices", &invalid).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);

        assert_eq!(
            app.json("POST", "/api/invoices", &invoice()).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        for payment in [
            receipt("2020-04-04", "100", "21", "121"),
            receipt("2020-04-04", "101", "0", "101"),
        ] {
            let body = json!({"new":{"key":"P1","receipt":payment}});

            assert_eq!(
                app.json("POST", &format!("{uri}/payments"), &body).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"100","vat":"21","gross":"121"});

        assert_eq!(
            app.json("POST", &format!("{uri}/credits"), &note).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1, created);
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn concurrent_payments_cannot_overdraw_an_invoice(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}/payments", created["id"]);
        let first = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","60","12","72")}});
        let second = json!({"new":{"key":"P2","receipt":receipt("2020-04-05","60","12","72")}});
        let (a, b) = tokio::join!(app.json("POST", &uri, &first), app.json("POST", &uri, &second));
        let mut statuses = [a.0, b.0];

        statuses.sort();

        assert_eq!(statuses, [StatusCode::OK, StatusCode::UNPROCESSABLE_ENTITY]);
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn revising_an_invoice_relabels_its_collections_without_changing_their_amounts(pool: PgPool) {
        let app = TestApp::new(pool);
        let mut issued = invoice();

        issued["sales_channel"] = json!("Direct");

        let created = app.create("/api/invoices", &issued).await;
        let path = format!("/api/invoices/{}", created["id"]);
        let payments = format!("{path}/payments");
        let deposit = json!({"new":{"key":"P1","receipt":receipt("2020-04-04","50","10","60")}});
        let balance =
            json!({"balance":{"key":"P2","collection_date":"2020-04-08","payment_method":"Transfer","gross":"60"}});

        assert_eq!(app.json("POST", &payments, &deposit).await.1["outstanding"], "60");
        assert_eq!(app.json("POST", &payments, &balance).await.1["outstanding"], "0");

        let mut changed = app.get(&path).await.1["issued"].clone();

        changed["activity"] = json!("Studio");
        changed["sales_channel"] = Value::Null;

        let (status, revised) = app.json("PUT", &path, &changed).await;

        assert_eq!(status, StatusCode::OK, "{revised}");
        assert_eq!(revised["outstanding"], "0");

        let book = app.get("/api/receipts").await.1;
        let records = book["page"]["records"].as_array().unwrap();

        let labels: Vec<_> = records
            .iter()
            .map(|entry| {
                json!([
                    entry["collection_date"],
                    entry["nature"],
                    entry["activity"],
                    entry["origin"],
                    entry["gross"]
                ])
            })
            .collect();

        assert_eq!(
            labels,
            [
                json!(["2020-04-08", "Studio", "Studio", "Orbit", "60"]),
                json!(["2020-04-04", "Sale", "Studio", "Orbit", "60"]),
            ]
        );
        assert_eq!(book["totals"]["gross"], "120");

        changed["due_date"] = json!("2020-04-30");

        assert_eq!(app.json("PUT", &path, &changed).await.0, StatusCode::OK);

        for entry in records {
            let history = app.get(&format!("/api/receipts/{}/history", entry["id"])).await.1;

            assert_eq!(history.as_array().unwrap().len(), 2, "{history}");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn revisions_reject_source_changes_duplicate_references_and_invoice_dates_after_a_credit(pool: PgPool) {
        let app = TestApp::new(pool);
        let first = app.create("/api/invoices", &invoice()).await;
        let mut other = invoice();

        other["reference"] = json!("F2");

        let second = app.create("/api/invoices", &other).await;
        let path = format!("/api/invoices/{}", second["id"]);
        let note = json!({"reference":"C1","issue_date":"2020-04-06","net":"10","vat":"2","gross":"12"});

        assert_eq!(
            app.json("POST", &format!("{path}/credits"), &note).await.0,
            StatusCode::OK
        );

        let credited = app.get(&path).await.1;
        let mut moved = other.clone();

        moved["source"] = json!("Harbor");

        let mut duplicate = other.clone();

        duplicate["reference"] = first["issued"]["reference"].clone();

        let mut late = other.clone();

        late["issue_date"] = json!("2020-04-07");
        late["due_date"] = json!("2020-04-30");

        for revision in [moved, duplicate, late] {
            let (status, body) = app.json("PUT", &path, &revision).await;

            assert_eq!(
                (status, body),
                (StatusCode::UNPROCESSABLE_ENTITY, json!({"code":"invalid_input"})),
                "{revision}"
            );
        }

        assert_eq!(app.get(&path).await.1, credited);
        assert_eq!(
            app.json("PUT", "/api/invoices/0", &other).await,
            (StatusCode::NOT_FOUND, json!({"code":"not_found"}))
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn credit_notes_must_add_up_and_follow_the_invoice(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let credits = format!("/api/invoices/{}/credits", created["id"]);

        for note in [
            json!({"reference":"C1","issue_date":"2020-04-06","net":"10","vat":"2","gross":"11"}),
            json!({"reference":"C1","issue_date":"2020-03-02","net":"10","vat":"2","gross":"12"}),
        ] {
            assert_eq!(
                app.json("POST", &credits, &note).await,
                (StatusCode::UNPROCESSABLE_ENTITY, json!({"code":"invalid_input"})),
                "{note}"
            );
        }

        let note = json!({"reference":"C1","issue_date":"2020-03-03","net":"10","vat":"2","gross":"12"});

        assert_eq!(app.get(&format!("/api/invoices/{}", created["id"])).await.1, created);
        assert_eq!(app.json("POST", &credits, &note).await.1["outstanding"], "108");
        assert_eq!(
            app.json("POST", "/api/invoices/0/credits", &note).await,
            (StatusCode::NOT_FOUND, json!({"code":"not_found"}))
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_balance_payment_key_settles_only_its_own_payment(pool: PgPool) {
        let app = TestApp::new(pool);
        let first = app.create("/api/invoices", &invoice()).await;
        let mut other = invoice();

        other["reference"] = json!("F2");

        let second = app.create("/api/invoices", &other).await;
        let balance =
            json!({"balance":{"key":"K1","collection_date":"2020-04-08","payment_method":"Transfer","gross":"120"}});

        let (status, paid) = app
            .json("POST", &format!("/api/invoices/{}/payments", first["id"]), &balance)
            .await;

        assert_eq!(status, StatusCode::OK, "{paid}");

        let mut changed = balance.clone();

        changed["balance"]["payment_method"] = json!("Card");

        for (invoice, payment) in [(&first, &changed), (&second, &balance)] {
            assert_eq!(
                app.json("POST", &format!("/api/invoices/{}/payments", invoice["id"]), payment)
                    .await,
                (StatusCode::UNPROCESSABLE_ENTITY, json!({"code":"invalid_input"})),
                "{payment}"
            );
        }

        assert_eq!(app.get(&format!("/api/invoices/{}", first["id"])).await.1, paid);
        assert_eq!(app.get(&format!("/api/invoices/{}", second["id"])).await.1, second);
        assert_eq!(app.get("/api/receipts").await.1["totals"]["gross"], "120");
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn ankorstore_invoice_preview_reads_shipping_after_the_subtotal_and_terms_on_page_two(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "12 KiB");

        let rows = format!(
            "{ANKORSTORE_HEADER}\n{ANKORSTORE_ITEMS}
370 Montant total HT|530 20,00 €
370 Montant total TVA|530 4,00 €
370 Frais de livraison (HT)|530 3,00 €
370 TVA sur les frais de livraison|530 0,60 €
370 Montant total TTC|530 27,60 €"
        );

        let document = |rows: &str| {
            pdf_pages(
                &[
                    &invoice_content(rows, TextLayout::OffsetArray),
                    &invoice_content(ANKORSTORE_FOOTER, TextLayout::OffsetArray),
                ],
                "Print",
                1,
            )
        };

        let (status, body) = preview(&app, document(&rows).as_bytes()).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body,
            json!({"status":"parsed", "totals_agree":true, "product_suggestions":[null,null], "invoice":{
                "source":"Ankorstore", "reference":"FR2032XY-901", "customer":"Boutique Azur",
                "issued":"2032-02-04", "due":"2032-03-04",
                "lines":[
                    {"description":"Vase","sku":"VAS","quantity":"2","unit_price":"8.00","vat_rate":"0.20","total":"16.00"},
                    {"description":"Tasse","sku":"TAS","quantity":"1","unit_price":"4.00","vat_rate":"0.20","total":"4.00"}
                ],
                "subtotal":"20.00", "discount":null, "net":"23.00", "vat":"4.60", "total":"27.60",
                "breakdown":{"merchandise_vat":"4.00","shipping_net":"3.00","shipping_vat":"0.60"}
            }})
        );

        let changed = rows
            .replace("16,00", "15,99")
            .replace("04/02/2032", "31/02/2032")
            .replace("|400 Boutique Azur", "")
            .replace("FR2032XY-901", "FR?");

        let (_, body) = preview(&app, document(&changed).as_bytes()).await;

        assert_eq!(body["totals_agree"], false);
        assert_eq!(body["invoice"]["lines"][0]["total"], "15.99");

        for field in ["issued", "customer", "reference"] {
            assert_eq!(body["invoice"].get(field), Some(&Value::Null), "{field}");
        }

        for (names, customer) in [
            ("40 Atelier|90 Mauve", Value::Null),
            ("40 Atelier|90 Mauve|460 Boutique Azur", json!("Boutique Azur")),
            ("40 Atelier Mauve|400 Boutique|460 Azur", Value::Null),
        ] {
            let changed = rows.replace("40 Atelier Mauve|400 Boutique Azur", names);
            let (_, body) = preview(&app, document(&changed).as_bytes()).await;

            assert_eq!(body["invoice"].get("customer"), Some(&customer), "{names}");
        }

        for unsupported in [
            rows.replace("FR2032", "XX2032"),
            rows.replace("Facture émise au nom et pour le compte de :", "Facture fournisseur"),
            rows.replace("Total HT", "Montant"),
            rows.replace("TVA: 20%", "TVA: 101%"),
            rows.replace("0,60 €", "0,60 USD"),
            rows.replace("TVA sur les frais de livraison", "Autre"),
            format!("{rows}\n370 Remise|530 2,00 €"),
        ] {
            assert_eq!(
                preview(&app, document(&unsupported).as_bytes()).await,
                (StatusCode::OK, json!({"status":"manual_entry"}))
            );
        }

        assert_eq!(
            preview(
                &app,
                pdf(&invoice_content(&rows, TextLayout::OffsetArray), "Print", 1).as_bytes()
            )
            .await
            .1,
            json!({"status":"manual_entry"})
        );
        assert_eq!(app.get("/api/invoices").await, (StatusCode::OK, json!([])));
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
        assert_eq!(app.get("/api/files").await, (StatusCode::OK, json!([])));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn ankorstore_invoice_preview_counts_included_shipping_and_vat_once(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "12 KiB");

        let rows = format!(
            "{ANKORSTORE_HEADER}
340 Prix unitaire HT|440 Quantité|520 Total HT
40 Description
40 Vase|360 8,00 €|480 2|530 16,00 €
40 Origine: France
40 SKU: VAS
40 TVA: 20%
370 Frais de livraison (HT)|530 3,00 €
370 Montant total HT|530 19,00 €
370 Montant total TVA|530 3,80 €
370 Dont TVA à 20%|530 3,20 €
370 Dont TVA sur frais de livraison (20%)|530 0,60 €
370 Montant total TTC|530 22,80 €
{ANKORSTORE_FOOTER}"
        );

        let document = |rows: &str| pdf(&invoice_content(rows, TextLayout::OffsetString), "Print", 1);
        let (_, body) = preview(&app, document(&rows).as_bytes()).await;

        assert_eq!(body["totals_agree"], true, "{body}");
        assert_eq!(body["invoice"]["subtotal"], "19.00");
        assert_eq!(body["invoice"]["net"], "19.00");
        assert_eq!(body["invoice"]["vat"], "3.80");
        assert_eq!(
            body["invoice"]["breakdown"],
            json!({
                "merchandise_vat":"3.20","merchandise_vat_rate":"0.20",
                "included_shipping":{"net":"3.00","vat":"0.60","vat_rate":"0.20"}
            })
        );

        for value in ["3,00", "3,20", "0,60", "19,00", "3,80", "22,80"] {
            let changed = rows.replace(value, "0,01");

            assert_eq!(
                preview(&app, document(&changed).as_bytes()).await.1["totals_agree"],
                false,
                "{value}"
            );
        }

        for detail in ["", "370 Dont TVA à 20%|530 4,00 €\n"] {
            let products = format!(
                "{ANKORSTORE_HEADER}\n{ANKORSTORE_ITEMS}
370 Montant total HT|530 20,00 €
370 Montant total TVA|530 4,00 €
{detail}370 Montant total TTC|530 24,00 €
{ANKORSTORE_FOOTER}"
            );

            let (_, body) = preview(
                &app,
                pdf(&invoice_content(&products, TextLayout::OffsetArray), "Print", 1).as_bytes(),
            )
            .await;

            assert_eq!(body["totals_agree"], true, "{body}");
            assert_eq!(body["invoice"]["net"], "20.00");
        }
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn shopify_invoice_preview_checks_shipping_and_discounts_without_saving(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "8 KiB");
        let document = |rows: &str| invoice_pdf(rows, "Chrome", 12);
        let (status, body) = preview(&app, document(SHOPIFY_ROWS).as_bytes()).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body,
            json!({"status":"parsed", "totals_agree":true, "product_suggestions":[null,null], "invoice":{
                "source":"Shopify", "reference":"INV-FR-902", "customer":"Boutique Azur",
                "issued":"2032-02-04", "supplied":"2032-02-06", "due":null,
                "lines":[
                    {"description":"Vase","quantity":"2","unit_price":"8.00","vat_rate":"0.20","total":"16.00","discount":"-1.00"},
                    {"description":"Tasse","quantity":"1","unit_price":"5.00","vat_rate":"0.20","total":"5.00"}
                ],
                "subtotal":"20.00", "discount":null, "net":"23.00", "vat":"4.60", "total":"27.60",
                "breakdown":{"header_total":"27.60","merchandise_vat":"4.00","merchandise_vat_rate":"0.20",
                             "shipping_net":"3.00","shipping_vat":"0.60","shipping_vat_rate":"0.20"}
            }})
        );

        let free = SHOPIFY_ROWS
            .replace("3,00 €", "0,00 €")
            .replace("0,60 €", "0,00 €")
            .replace("27,60 €", "24,00 €")
            .replace("4 février", "31 février")
            .replace("40 Boutique Azur|", "")
            .replace("INV-FR-902", "INV-FR-?");

        let (_, body) = preview(&app, document(&free).as_bytes()).await;

        assert_eq!(body["totals_agree"], true);
        assert_eq!(body["invoice"]["net"], "20.00");
        assert_eq!(body["invoice"]["breakdown"]["shipping_vat"], "0.00");
        assert_eq!(body["invoice"]["supplied"], "2032-02-06");

        for field in ["issued", "customer", "reference", "due"] {
            assert_eq!(body["invoice"].get(field), Some(&Value::Null), "{field}");
        }

        for amount in ["16,00", "-1,00", "20,00", "4,00", "3,00", "0,60", "27,60"] {
            let changed = SHOPIFY_ROWS.replacen(amount, if amount.starts_with('-') { "-0,01" } else { "0,01" }, 1);
            let (_, body) = preview(&app, document(&changed).as_bytes()).await;

            assert_eq!(body["totals_agree"], false, "{amount}");
            assert_eq!(body["invoice"]["total"], "27.60");
        }

        for rows in [
            SHOPIFY_ROWS.replace("INV-FR-", "OTHER-"),
            SHOPIFY_ROWS.replace("Montant", "Prix"),
            SHOPIFY_ROWS.replace("Total de la facture", "Solde"),
            SHOPIFY_ROWS.replace("Expédition TVA", "Remise"),
            SHOPIFY_ROWS.replace("3,00 €", "3,00 USD"),
            SHOPIFY_ROWS.replace("-1,00", "1,00"),
            SHOPIFY_ROWS.replace("20 %", "101 %"),
            format!("{SHOPIFY_ROWS}\n440 Autre|720 1,00 €"),
        ] {
            assert_eq!(
                preview(&app, document(&rows).as_bytes()).await,
                (StatusCode::OK, json!({"status":"manual_entry"}))
            );
        }

        assert_eq!(app.get("/api/invoices").await, (StatusCode::OK, json!([])));
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
        assert_eq!(app.get("/api/files").await, (StatusCode::OK, json!([])));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoice_originals_remain_downloadable_after_replacement(pool: PgPool) {
        let app = TestApp::new(pool);
        let created = app.create("/api/invoices", &invoice()).await;
        let uri = format!("/api/invoices/{}", created["id"]);
        let originals = format!("{uri}/originals");

        assert_eq!(created["original_ids"], json!([]));
        assert_eq!(
            app.upload("POST", "/api/invoices/999/originals", "invoice.pdf", b"%PDF-1.7")
                .await
                .0,
            StatusCode::NOT_FOUND
        );

        let mut ids = Vec::new();

        for bytes in [b"%PDF-1.7 A", b"%PDF-1.7 B"] {
            let (status, file) = app.upload("POST", &originals, "invoice.pdf", bytes).await;

            assert_eq!(status, StatusCode::CREATED);
            ids.insert(0, file["id"].clone());
        }

        assert_eq!(
            app.upload("POST", &originals, "invalid.pdf", b"invalid").await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get(&uri).await.1["original_ids"], json!(ids));

        for (id, bytes) in ids.iter().zip([b"%PDF-1.7 B", b"%PDF-1.7 A"]) {
            let file = format!("/api/files/{id}");

            assert_eq!(app.delete(&file).await.0, StatusCode::CONFLICT);

            let request = Request::get(format!("{file}/content")).body(Body::empty()).unwrap();

            assert_eq!(app.send(request).await.2, bytes);
        }

        let mut body = confirmation("renamed.pdf", b"%PDF-1.7 A");

        body["invoice"]["reference"] = json!("F2");

        assert_eq!(
            app.json("POST", CONFIRM, &body).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/invoices").await.1.as_array().unwrap().len(), 1);
        assert_eq!(app.storage_dir().read_dir().unwrap().count(), 2);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoice_preview_keeps_printed_details_without_saving_anything(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "4 KiB");
        let storage_entries = app.storage_dir().read_dir().unwrap().count();
        let (status, body) = preview(&app, indy_pdf(INDY_ROWS).as_bytes()).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(
            body,
            json!({"status":"parsed", "totals_agree":true, "product_suggestions":[null], "invoice":{
                "source":"Indy", "reference":"F-203105-42", "customer":"Boutique Étoile",
                "issued":"2031-05-07", "due":"2031-05-31",
                "lines":[{"description":"Vase","quantity":"3","unit_price":"12.3456","vat_rate":"0.20","total":"37.04"}],
                "subtotal":"37.04","discount":"-2.04","net":"35.00","vat":"7.00","total":"42.00"
            }})
        );

        let rows = INDY_ROWS
            .replace("|505 Boutique Étoile", "")
            .replace("60 Facture F-203105-42\n", "")
            .replace("07/05/2031", "31/02/2031")
            .replace("31/05/2031", "30 jours")
            .replace("42,00 €", "41,99 €");

        let (status, body) = preview(&app, indy_pdf(&rows).as_bytes()).await;

        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["status"], "parsed");
        assert_eq!(body["totals_agree"], false);
        assert_eq!(body["invoice"]["total"], "41.99");

        for field in ["customer", "reference", "issued", "due"] {
            assert_eq!(body["invoice"].get(field), Some(&Value::Null), "{field}");
        }

        let scan = pdf(
            "q 100 0 0 100 0 0 cm BI /W 1 /H 1 /BPC 8 /CS /G ID A EI Q",
            "indy.fr",
            1,
        );
        let unknown = indy_pdf(&INDY_ROWS.replace("Libellé", "Produit"));

        let supplier = invoice_pdf(
            "40 Fournitures Lyre\n40 Facture fournisseur 241\n40 Total TTC 12,00 €",
            "Print",
            1,
        );

        for document in [
            scan.as_bytes(),
            unknown.as_bytes(),
            supplier.as_bytes(),
            b"%PDF-1.7 invalid",
        ] {
            assert_eq!(
                preview(&app, document).await,
                (StatusCode::OK, json!({"status":"manual_entry"}))
            );
        }

        assert_eq!(app.get("/api/invoices").await, (StatusCode::OK, json!([])));
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
        assert_eq!(app.get("/api/files").await, (StatusCode::OK, json!([])));
        assert_eq!(app.storage_dir().read_dir().unwrap().count(), storage_entries);
    }

    #[tokio::test]
    async fn invoice_preview_rejects_malformed_and_oversize_uploads() {
        let app = TestApp::without_database();

        let (status, body) = app
            .json("POST", PREVIEW, &json!({"name":"invoice.pdf","content":"?"}))
            .await;

        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
        assert_eq!(preview(&app, &[0; 1025]).await.0, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoice_preview_suggests_only_unique_full_product_names(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "12 KiB");
        let (_, [desk, _, _]) = app.create_variant("Desk").await;
        let indy = indy_pdf(&INDY_ROWS.replace("Vase", "Lamp Orbit Desk"));

        let shopify = invoice_pdf(
            &SHOPIFY_ROWS.replace("Tasse", "Lamp Orbit Desk").replace("Vase", "Desk"),
            "Chrome",
            12,
        );

        let (_, body) = preview(&app, indy.as_bytes()).await;

        assert_eq!(body["product_suggestions"], json!([desk["id"]]), "{body}");

        let (_, body) = preview(&app, shopify.as_bytes()).await;

        assert_eq!(body["product_suggestions"], json!([null, desk["id"]]), "{body}");

        app.create(
            "/api/products",
            &json!({"category":{"name":"Lamp Orbit"}, "collection":{"name":"Desk"}}),
        )
        .await;

        let (_, ambiguous) = preview(&app, shopify.as_bytes()).await;

        assert_eq!(ambiguous["product_suggestions"], json!([null, null]));
        assert_eq!(ambiguous["invoice"], body["invoice"]);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invoice_preview_requires_an_unambiguous_printed_sku(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "12 KiB");

        app.json(
            "PATCH",
            "/api/settings",
            &json!({"sku_pattern":"{collection}-{category}"}),
        )
        .await;

        let (_, [desk, _, variant]) = app.create_variant("Desk").await;
        let sku = variant["sku"].as_str().unwrap();
        let items = ANKORSTORE_ITEMS.replace("VAS", sku).replace("Tasse", "Lamp Orbit Desk");

        let rows = format!(
            "{ANKORSTORE_HEADER}\n{items}
370 Montant total HT|530 20,00 €
370 Montant total TVA|530 4,00 €
370 Montant total TTC|530 24,00 €
{ANKORSTORE_FOOTER}"
        );

        let document = |rows: &str| pdf(&invoice_content(rows, TextLayout::OffsetArray), "Print", 1);
        let (_, body) = preview(&app, document(&rows).as_bytes()).await;

        assert_eq!(body["product_suggestions"], json!([desk["id"], null]), "{body}");
        assert_eq!(body["invoice"]["lines"][0]["sku"], sku);
        assert_eq!(body["invoice"]["lines"][0]["description"], "Vase");

        app.create(
            "/api/products",
            &json!({"category":{"name":"Lamp"}, "collection":{"name":"Orbit"}, "name":"Floor"}),
        )
        .await;

        let conflict = rows.replace("Vase", "Lamp Orbit Floor");
        let (_, body) = preview(&app, document(&conflict).as_bytes()).await;

        assert_eq!(body["product_suggestions"], json!([null, null]));

        let (_, [_, _, other]) = app.create_variant("Wall").await;

        assert_eq!(other["sku"], sku);

        let (_, ambiguous) = preview(&app, document(&rows).as_bytes()).await;

        assert_eq!(ambiguous["product_suggestions"], json!([null, null]));
        assert_eq!(app.get("/api/invoices").await.1, json!([]));
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
        assert_eq!(app.get("/api/files").await.1, json!([]));
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn confirmation_retains_the_original_and_reviewed_amounts_without_payment(pool: PgPool) {
        let app = TestApp::with_file_limit(pool, "4 KiB");
        let pdf = indy_pdf(INDY_ROWS);
        let mut body = confirmation("invoice.pdf", pdf.as_bytes());

        body["invoice"] = json!({
            "source":"Indy", "reference":"F-203105-42", "customer":"Boutique Étoile", "activity":"Design",
            "issue_date":"2031-05-07", "due_date":"2031-05-31",
            "lines":[{"description":"Vase after discount","net":"35","vat":"7"}],
            "net":"35","vat":"7","gross":"42"
        });

        let created = app.create(CONFIRM, &body).await;
        let file = &created["original_ids"][0];

        let request = Request::get(format!("/api/files/{file}/content"))
            .body(Body::empty())
            .unwrap();

        assert_eq!(created["issued"], body["invoice"]);
        assert_eq!(created["outstanding"], "42");
        assert_eq!(created["receipt_ids"], json!([]));
        assert_eq!(app.get("/api/receipts").await.1["page"]["total"], 0);
        assert_eq!(app.send(request).await.2, pdf.as_bytes());
        assert_eq!(app.delete(&format!("/api/files/{file}")).await.0, StatusCode::CONFLICT);
        assert_eq!(
            app.json("POST", CONFIRM, &body).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );

        body["file"] = json!(JsonFile::empty(FileName::new("other.pdf").unwrap()).with_bytes(b"%PDF-1.7 other"));

        assert_eq!(
            app.json("POST", CONFIRM, &body).await.0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(app.get("/api/invoices").await.1, json!([created]));
        assert_eq!(app.get("/api/files").await.1.as_array().unwrap().len(), 1);
        assert_eq!(app.storage_dir().read_dir().unwrap().count(), 1);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn concurrent_confirmations_of_a_renamed_scan_keep_only_one_invoice(pool: PgPool) {
        let app = TestApp::new(pool);
        let scan = b"\xff\xd8\xff scan";
        let first = confirmation("scan.jpg", scan);

        assert_eq!(
            app.json("POST", PREVIEW, &first["file"]).await,
            (StatusCode::OK, json!({"status":"manual_entry"}))
        );

        let mut second = confirmation("copy.jpeg", scan);

        second["invoice"]["source"] = json!("Nova");
        second["invoice"]["reference"] = json!("F2");
        app.upload_file("unrelated.jpg", scan).await;

        let (a, b) = tokio::join!(app.json("POST", CONFIRM, &first), app.json("POST", CONFIRM, &second));
        let mut statuses = [a.0, b.0];

        statuses.sort();

        assert_eq!(statuses, [StatusCode::CREATED, StatusCode::UNPROCESSABLE_ENTITY]);

        let invoices = app.get("/api/invoices").await.1;

        assert_eq!(invoices.as_array().unwrap().len(), 1);
        assert_eq!(invoices[0]["outstanding"], "120");
        assert_eq!(app.get("/api/files").await.1.as_array().unwrap().len(), 2);
        assert_eq!(app.storage_dir().read_dir().unwrap().count(), 2);
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn invalid_confirmations_leave_neither_invoice_nor_file(pool: PgPool) {
        let app = TestApp::new(pool);
        let valid = confirmation("scan.png", b"\x89PNG\r\n\x1a\n scan");
        let mut inconsistent = valid.clone();

        inconsistent["invoice"]["gross"] = json!("119");

        for body in [
            inconsistent,
            confirmation("wrong.png", b"%PDF-1.7"),
            confirmation("scan.pdf", b"invalid"),
        ] {
            assert_eq!(
                app.json("POST", CONFIRM, &body).await.0,
                StatusCode::UNPROCESSABLE_ENTITY
            );
        }

        let oversized = confirmation("scan.png", &[0; 1025]);

        assert_eq!(
            app.json("POST", CONFIRM, &oversized).await.0,
            StatusCode::PAYLOAD_TOO_LARGE
        );
        assert_eq!(app.get("/api/invoices").await.1, json!([]));
        assert_eq!(app.get("/api/files").await.1, json!([]));
        assert_eq!(app.storage_dir().read_dir().unwrap().count(), 0);
        assert_eq!(app.create(CONFIRM, &valid).await["issued"], invoice());
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_failed_document_link_rolls_back_the_invoice_and_file(pool: PgPool) {
        let app = TestApp::new(pool.clone());
        let body = confirmation("invoice.pdf", b"%PDF-1.7");

        sqlx::query("ALTER TABLE financial_documents ADD CHECK (purpose <> 'sales_invoice')")
            .execute(&pool)
            .await
            .unwrap();

        assert_eq!(
            app.json("POST", CONFIRM, &body).await.0,
            StatusCode::SERVICE_UNAVAILABLE
        );
        assert_eq!(app.get("/api/invoices").await.1, json!([]));
        assert_eq!(app.get("/api/files").await.1, json!([]));
        assert_eq!(app.storage_dir().read_dir().unwrap().count(), 0);
    }
}
