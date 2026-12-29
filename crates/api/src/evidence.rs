//! Current purchase proofs and a record of missing files.

use std::{
    collections::HashMap,
    io::{Error, Result as IoResult, Write, copy},
};

use acebau_database::{
    Connection, Database, IsolationLevel, Record,
    models::{File, FileId, Purchase, PurchaseFilter},
};
use acebau_storage::Storage;
use axum::{
    body::{Body, Bytes},
    response::Response,
};
use futures_util::{StreamExt, stream::once};
use serde::Serialize;
use serde_json::to_writer_pretty;
use tokio::{io::duplex, runtime::Handle, task::spawn_blocking};
use tokio_util::io::{ReaderStream, SyncIoBridge};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::{
    export::ExportSlot,
    file::{FileLibrary, FileRepr, StorageExt},
    language::Language,
    response::ErrorResponse,
};

#[derive(Serialize)]
struct Manifest {
    missing: usize,
    purchases: Vec<Proof>,
}

#[derive(Serialize)]
struct Proof {
    purchase_id: i64,
    reference: Option<String>,
    file: Option<String>,
}

/// The purchases in a selection and the details of their current proofs.
pub struct Evidence {
    purchases: Vec<Record<Purchase>>,
    files: HashMap<FileId, File>,
}

impl Evidence {
    /// Reads purchases and their proofs together. Fails if the selection cannot be read.
    pub async fn from_database(mut database: Database, filter: PurchaseFilter) -> Result<Self, ErrorResponse> {
        let mut transaction = database.begin_with(IsolationLevel::RepeatableRead).await?;
        let purchases = transaction.repository::<Purchase>().find(filter).await?;

        let ids = purchases
            .iter()
            .filter_map(|p| p.evidence_ids.first().copied())
            .collect::<Vec<_>>();

        let records = transaction.repository::<File>().fetch_many(&ids).await?;

        transaction.commit().await?;

        let files = records.into_iter().map(|record| (record.id, record.data)).collect();

        Ok(Self { purchases, files })
    }

    /// Downloads a ZIP with current proofs and a manifest listing and counting missing files.
    /// Inaccessible storage prevents the download from starting or interrupts an active binary download.
    pub async fn download(
        self,
        file_library: FileLibrary,
        repr: FileRepr,
        language: Language,
        slot: ExportSlot,
    ) -> Result<Response, ErrorResponse> {
        let download = file_library.download(repr);
        let archive = self.stream_archive(file_library.into_storage(), slot).await?;
        let filename = language.text("evidence.zip", "justificatifs.zip");

        download.file(filename, "application/zip", archive).await
    }

    async fn stream_archive(self, storage: Storage, slot: ExportSlot) -> Result<Body, ErrorResponse> {
        if !self.files.is_empty() {
            storage.check_access().await?;
        }

        let (reader, writer) = duplex(64 * 1024);

        let task = spawn_blocking(move || {
            let _slot = slot;

            self.write_archive(&storage, SyncIoBridge::new(writer))
        });

        let completion = once(async move {
            task.await.map_err(Error::other)??;

            Ok(Bytes::new())
        });

        Ok(Body::from_stream(ReaderStream::new(reader).chain(completion)))
    }

    fn write_archive(self, storage: &Storage, writer: impl Write) -> IoResult<()> {
        let runtime = Handle::current();
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        let mut archive = ZipWriter::new_stream(writer);
        let mut purchases = Vec::new();

        for purchase in self.purchases {
            let mut proof = Proof {
                purchase_id: purchase.id.0,
                reference: purchase.payment.reference.as_ref().map(ToString::to_string),
                file: None,
            };

            if let Some(id) = purchase.evidence_ids.first()
                && let Some(file) = self.files.get(id)
                && let Some(content) = runtime
                    .block_on(storage.content(file))
                    .map_err(|_| Error::other("evidence unavailable"))?
            {
                let extension = file
                    .extension
                    .as_deref()
                    .filter(|ext| matches!(*ext, "pdf" | "jpg" | "jpeg" | "png"))
                    .unwrap_or("bin");

                let name = format!("{}-{}.{extension}", purchase.id.0, id.0);
                let mut source = runtime.block_on(content.into_std());

                archive.start_file(&name, options)?;
                copy(&mut source, &mut archive)?;
                proof.file = Some(name);
            }

            purchases.push(proof);
        }

        if !self.files.is_empty() {
            runtime
                .block_on(storage.check_access())
                .map_err(|_| Error::other("storage unavailable"))?;
        }

        let manifest = Manifest {
            missing: purchases.iter().filter(|p| p.file.is_none()).count(),
            purchases,
        };

        archive.start_file("manifest.json", options)?;
        to_writer_pretty(&mut archive, &manifest)?;
        archive.finish()?;

        Ok(())
    }
}
