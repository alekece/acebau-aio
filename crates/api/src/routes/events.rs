//! The changes to the records lists show, sent as server-sent events as they commit.

use std::{borrow::Cow, convert::Infallible, future::Future};

use acebau_database::{
    Connection, Database, Error as DatabaseError, Expanded, Record,
    models::{
        Environment, EnvironmentId, Filament, FilamentId, File, FileId, MachineId, MachineModel, MachineModelId,
        Material, MaterialId, Offer, OfferId, PrintProfile, PrintProfileId, PrintedPiece, PrintedPieceId,
        PrintedPieceVersion, PrintedPieceVersionId, Product, ProductId, ProductVariant, ProductVariantId,
        ProductVersion, ProductVersionFile, ProductVersionId, ProductVersionOption, ProductVersionOptionId,
        Referential, ReferentialEntry, ReferentialEntryId, ReferentialId, Supplier, SupplierId,
    },
    watch::{self, ChangedRecord, RecordChange, Watcher},
};
use axum::{
    extract::State,
    response::sse::{Event, Sse},
};
use futures_util::{Stream, TryFutureExt, stream};
use serde::Serialize;
use time::OffsetDateTime;
use tokio::sync::broadcast;
use utoipa::{
    PartialSchema, ToSchema,
    openapi::{ObjectBuilder, OneOfBuilder, Ref, RefOr, Schema, Type},
};

use crate::routes::{
    filaments::FilamentResponse,
    machines::MachineResponse,
    materials::MaterialResponse,
    offers::OfferResponse,
    printed_pieces::PrintedPieceResponse,
    referentials::{ReferentialEntryResponse, ReferentialResponse},
};

type EnvironmentChange = Change<Record<Environment>, EnvironmentId>;
type MachineModelChange = Change<Record<MachineModel>, MachineModelId>;
type MachineChange = Change<MachineResponse, MachineId>;
type ReferentialChange = Change<ReferentialResponse, ReferentialId>;
type ReferentialEntryChange = Change<ReferentialEntryResponse, ReferentialEntryId>;
type SupplierChange = Change<Record<Supplier>, SupplierId>;
type MaterialChange = Change<MaterialResponse, MaterialId>;
type FilamentChange = Change<FilamentResponse, FilamentId>;
type OfferChange = Change<OfferResponse, OfferId>;
type FileChange = Change<Record<File>, FileId>;
type PrintedPieceChange = Change<PrintedPieceResponse, PrintedPieceId>;
type PrintedPieceVersionChange = Change<Record<PrintedPieceVersion>, PrintedPieceVersionId>;
type PrintProfileChange = Change<Record<PrintProfile>, PrintProfileId>;
type ProductChange = Change<Record<Product>, ProductId>;
type ProductVersionChange = Change<Record<ProductVersion>, ProductVersionId>;
type ProductVersionFileChange = Change<Record<ProductVersionFile>, FileId>;
type ProductVersionOptionChange = Change<Record<ProductVersionOption>, ProductVersionOptionId>;
type ProductVariantChange = Change<Record<ProductVariant>, ProductVariantId>;

/// How many events a stream may fall behind before it ends.
const BACKLOG: usize = 256;

/// A change to a record a list shows, as an event of the stream sends it.
#[derive(Debug, Clone, Serialize, ToSchema)]
pub struct ChangeEvent {
    #[serde(flatten)]
    pub record: RecordEvent,
    /// When the transaction that made the change began, as an RFC 3339 date and time.
    #[serde(serialize_with = "time::serde::rfc3339::serialize")]
    pub changed_at: OffsetDateTime,
}

/// The kind of the changed record, and the change. Each record is as the routes of its kind answer it.
#[derive(Debug, Clone, Serialize, ToSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordEvent {
    Environment(EnvironmentChange),
    MachineModel(MachineModelChange),
    Machine(MachineChange),
    Referential(ReferentialChange),
    ReferentialEntry(ReferentialEntryChange),
    Supplier(SupplierChange),
    Material(MaterialChange),
    Filament(FilamentChange),
    /// An offer of a material or of a filament, as a material's offers are listed.
    Offer(OfferChange),
    File(FileChange),
    PrintedPiece(PrintedPieceChange),
    PrintedPieceVersion(PrintedPieceVersionChange),
    PrintProfile(PrintProfileChange),
    Product(ProductChange),
    ProductVersion(ProductVersionChange),
    /// A file in a product version's list, identified by the file.
    ProductVersionFile(ProductVersionFileChange),
    /// An option of a product version; a change to its values changes it.
    ProductVersionOption(ProductVersionOptionChange),
    /// A variant of a product version; a change to its values changes it.
    ProductVariant(ProductVariantChange),
}

/// What happened to a record of type `R` identified by an `I`: the record as it is when the event is sent, or the
/// identifier of a deleted one. Its OpenAPI schema is named after the record's, followed by `Change`.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
pub enum Change<R, I> {
    /// The record was added.
    Inserted { record: R },
    /// The record was changed.
    Updated { record: R },
    /// The record was deleted.
    Deleted { id: I },
}

/// The change events, each read once and sent to every stream.
#[derive(Debug, Clone)]
pub struct Events {
    sender: broadcast::Sender<Broadcast>,
}

/// What every stream receives.
#[derive(Debug, Clone)]
enum Broadcast {
    /// An event to send.
    Event(Event),
    /// Ends the stream.
    End,
}

impl ChangeEvent {
    /// The event of `change`, with the changed record read from `database`, or `None` when the record was deleted
    /// since. Fails when the record cannot be read.
    async fn read(database: &mut Database, change: RecordChange) -> Result<Option<Self>, DatabaseError> {
        let RecordChange {
            record,
            change,
            changed_at,
        } = change;

        let record = match record {
            ChangedRecord::Environment(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::Environment),
            ChangedRecord::MachineModel(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::MachineModel),
            ChangedRecord::Machine(id) => Change::read(change, id, MachineResponse::read(database, id))
                .await?
                .map(RecordEvent::Machine),
            ChangedRecord::Referential(id) => Change::read(
                change,
                id,
                database
                    .repository::<Expanded<Referential>>()
                    .fetch_by_id(id)
                    .map_ok(ReferentialResponse::from),
            )
            .await?
            .map(RecordEvent::Referential),
            ChangedRecord::ReferentialEntry(id) => Change::read(
                change,
                id,
                database
                    .repository::<Expanded<ReferentialEntry>>()
                    .fetch_by_id(id)
                    .map_ok(ReferentialEntryResponse::from),
            )
            .await?
            .map(RecordEvent::ReferentialEntry),
            ChangedRecord::Supplier(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::Supplier),
            ChangedRecord::Material(id) => Change::read(
                change,
                id,
                database
                    .repository::<Expanded<Material>>()
                    .fetch_by_id(id)
                    .map_ok(MaterialResponse::from),
            )
            .await?
            .map(RecordEvent::Material),
            ChangedRecord::Filament(id) => Change::read(
                change,
                id,
                database
                    .repository::<Expanded<Filament>>()
                    .fetch_by_id(id)
                    .map_ok(FilamentResponse::from),
            )
            .await?
            .map(RecordEvent::Filament),
            ChangedRecord::Offer(id) => Change::read(
                change,
                id,
                database
                    .repository::<Offer>()
                    .fetch_by_id(id)
                    .map_ok(OfferResponse::from),
            )
            .await?
            .map(RecordEvent::Offer),
            ChangedRecord::File(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::File),
            ChangedRecord::PrintedPiece(id) => Change::read(
                change,
                id,
                database
                    .repository::<Expanded<PrintedPiece>>()
                    .fetch_by_id(id)
                    .map_ok(PrintedPieceResponse::from),
            )
            .await?
            .map(RecordEvent::PrintedPiece),
            ChangedRecord::PrintedPieceVersion(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::PrintedPieceVersion),
            ChangedRecord::PrintProfile(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::PrintProfile),
            ChangedRecord::Product(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::Product),
            ChangedRecord::ProductVersion(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::ProductVersion),
            ChangedRecord::ProductVersionFile(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::ProductVersionFile),
            ChangedRecord::ProductVersionOption(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::ProductVersionOption),
            ChangedRecord::ProductVariant(id) => Change::read(change, id, database.repository().fetch_by_id(id))
                .await?
                .map(RecordEvent::ProductVariant),
        };

        Ok(record.map(|record| Self { record, changed_at }))
    }
}

impl<R, I> Change<R, I> {
    /// `change` to the record `id`, with the record `read` answers unless it was deleted, or `None` when it was
    /// deleted since. Fails when the record cannot be read.
    async fn read(
        change: watch::Change,
        id: I,
        read: impl Future<Output = Result<R, DatabaseError>>,
    ) -> Result<Option<Self>, DatabaseError> {
        if change == watch::Change::Deleted {
            return Ok(Some(Self::Deleted { id }));
        }

        let record = match read.await {
            Ok(record) => record,
            Err(DatabaseError::NotFound) => return Ok(None),
            Err(error) => return Err(error),
        };

        if change == watch::Change::Inserted {
            Ok(Some(Self::Inserted { record }))
        } else {
            Ok(Some(Self::Updated { record }))
        }
    }
}

impl<R: ToSchema, I: ToSchema> PartialSchema for Change<R, I> {
    fn schema() -> RefOr<Schema> {
        let variant = |change: &str, description: &str, field: &str, schema: Cow<'static, str>| {
            ObjectBuilder::new()
                .property(
                    "change",
                    ObjectBuilder::new()
                        .schema_type(Type::String)
                        .enum_values(Some([change])),
                )
                .required("change")
                .property(field, Ref::from_schema_name(schema))
                .required(field)
                .description(Some(description))
        };

        OneOfBuilder::new()
            .item(variant("inserted", "The record was added.", "record", R::name()))
            .item(variant("updated", "The record was changed.", "record", R::name()))
            .item(variant("deleted", "The record was deleted.", "id", I::name()))
            .into()
    }
}

impl<R: ToSchema, I: ToSchema> ToSchema for Change<R, I> {
    fn name() -> Cow<'static, str> {
        format!("{}Change", R::name()).into()
    }

    fn schemas(schemas: &mut Vec<(String, RefOr<Schema>)>) {
        schemas.push((R::name().into(), R::schema()));
        R::schemas(schemas);
        schemas.push((I::name().into(), I::schema()));
        I::schemas(schemas);
    }
}

impl Events {
    /// Starts sending the changes committed to `database` from now on, as long as a clone of these events is kept.
    /// Fails when the database cannot be watched.
    pub async fn watch(database: Database) -> Result<Self, DatabaseError> {
        let watcher = database.watch().await?;
        let events = Self::unwatched();

        tokio::spawn(Self::forward(watcher, database, events.sender.downgrade()));

        Ok(events)
    }

    /// Events that send nothing until they end.
    pub fn unwatched() -> Self {
        Self {
            sender: broadcast::channel(BACKLOG).0,
        }
    }

    /// Ends every stream.
    pub fn end(&self) {
        // Without streams, there is nothing to end.
        let _ = self.sender.send(Broadcast::End);
    }

    /// The events sent from now on, until they end.
    fn subscribe(&self) -> impl Stream<Item = Result<Event, Infallible>> + use<> {
        stream::unfold(self.sender.subscribe(), |mut receiver| async move {
            match receiver.recv().await {
                Ok(Broadcast::Event(event)) => Some((Ok(event), receiver)),
                // A stream that fell behind ends too, as one that missed changes.
                Ok(Broadcast::End) | Err(_) => None,
            }
        })
    }

    /// Sends to `sender`'s streams the event of each change `watcher` receives, read from `database`, until `sender`
    /// is dropped. When changes may have been missed, ends every stream instead.
    async fn forward(mut watcher: Watcher, mut database: Database, sender: broadcast::WeakSender<Broadcast>) {
        loop {
            let broadcast = match watcher.next().await {
                Ok(Some(change)) => match Broadcast::read(&mut database, change).await {
                    Some(broadcast) => broadcast,
                    None => continue,
                },
                Ok(None) => {
                    tracing::warn!("the record changes connection was lost and replaced");

                    Broadcast::End
                }
                Err(error) => {
                    tracing::error!(%error, "cannot receive the record changes");

                    Broadcast::End
                }
            };

            let Some(sender) = sender.upgrade() else {
                return;
            };

            // Without streams, there is nothing to send.
            let _ = sender.send(broadcast);
        }
    }
}

impl Broadcast {
    /// What streams receive for `change`: its event, with the changed record read from `database`, nothing when the
    /// record was deleted since, or their end when the event cannot be made.
    async fn read(database: &mut Database, change: RecordChange) -> Option<Self> {
        let event = match ChangeEvent::read(database, change).await {
            Ok(event) => event?,
            Err(error) => {
                tracing::error!(%error, "cannot read a changed record");

                return Some(Self::End);
            }
        };

        match Event::default().json_data(event) {
            Ok(event) => Some(Self::Event(event)),
            Err(error) => {
                tracing::error!(%error, "cannot write a change event");

                Some(Self::End)
            }
        }
    }
}

/// Streams the changes to the records lists show as they commit.
///
/// Each event's data is a change event, sent for every change committed from the moment the stream opens, in the
/// order they commit. An added or changed record comes as it is when the event is sent, and none comes for a record
/// deleted by then. Only the changed record gets an event: figures other records
/// calculate from it, such as a count or a best price, change without one. The stream ends when changes may have
/// been missed, such as when it falls behind or the API loses its database connection, and when the API stops: a
/// client then opens a new stream and reads its lists again.
#[utoipa::path(
    get,
    path = "/api/events",
    tag = "events",
    responses(
        (status = OK, description = "The stream of change events", content_type = "text/event-stream", body = ChangeEvent),
    ),
)]
pub async fn stream_events(State(events): State<Events>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    Sse::new(events.subscribe())
}

#[cfg(test)]
mod tests {
    use axum::{
        body::Body,
        http::{StatusCode, header},
    };
    use http_body_util::BodyExt;
    use serde_json::{Value, json};
    use sqlx::PgPool;

    use crate::testing::TestApp;

    /// The data of the next event `stream` sends, without its change time, or `None` once the stream ends.
    async fn next_event(stream: &mut Body) -> Option<Value> {
        let mut text = String::new();

        while !text.ends_with("\n\n") {
            let frame = stream.frame().await?.unwrap();

            text.push_str(std::str::from_utf8(frame.data_ref().unwrap()).unwrap());
        }

        let mut event: Value = serde_json::from_str(text.trim_end().strip_prefix("data: ").unwrap()).unwrap();
        let changed_at = event.as_object_mut().unwrap().remove("changed_at").unwrap();

        assert!(
            time::OffsetDateTime::parse(
                changed_at.as_str().unwrap(),
                &time::format_description::well_known::Rfc3339
            )
            .is_ok()
        );

        Some(event)
    }

    /// A valid environment body named `name`.
    fn environment(name: &str) -> Value {
        json!({ "name": name, "electricity_price": "0.2", "usage": "0.35", "labour_rate": "20" })
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn an_environment_added_renamed_and_deleted_reaches_a_stream_in_that_order(pool: PgPool) {
        let app = TestApp::watching(pool).await;
        let (status, headers, mut stream) = app.stream("/api/events").await;

        assert_eq!(status, StatusCode::OK);
        assert_eq!(headers[header::CONTENT_TYPE], "text/event-stream");

        let (_, created) = app.json("POST", "/api/environments", &environment("Workshop")).await;

        assert_eq!(
            next_event(&mut stream).await,
            Some(json!({ "kind": "environment", "change": "inserted", "record": created }))
        );

        let uri = format!("/api/environments/{}", created["id"]);
        let (_, renamed) = app.json("PATCH", &uri, &json!({ "name": "Studio" })).await;

        assert_eq!(
            next_event(&mut stream).await,
            Some(json!({ "kind": "environment", "change": "updated", "record": renamed }))
        );

        app.delete(&uri).await;

        assert_eq!(
            next_event(&mut stream).await,
            Some(json!({ "kind": "environment", "change": "deleted", "id": created["id"] }))
        );
    }

    #[sqlx::test(migrator = "acebau_database::MIGRATOR")]
    async fn a_stream_ends_when_the_database_connection_is_lost_and_a_new_one_receives_what_follows(pool: PgPool) {
        let app = TestApp::watching(pool.clone()).await;
        let (_, _, mut lost) = app.stream("/api/events").await;

        sqlx::query(
            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
             WHERE datname = current_database() AND query LIKE 'LISTEN %'",
        )
        .execute(&pool)
        .await
        .unwrap();

        assert_eq!(next_event(&mut lost).await, None, "changes may have been missed");

        let (_, _, mut stream) = app.stream("/api/events").await;
        let (_, created) = app.json("POST", "/api/environments", &environment("Workshop")).await;

        assert_eq!(
            next_event(&mut stream).await,
            Some(json!({ "kind": "environment", "change": "inserted", "record": created }))
        );
    }
}
