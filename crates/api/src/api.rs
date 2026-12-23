use std::net::SocketAddr;

use acebau_database::{
    Connection, Database,
    models::{FileField, Settings},
};
use axum::{Router, extract::FromRef};
use tokio::{
    net::TcpListener,
    signal::{
        self,
        unix::{SignalKind, signal},
    },
};
use url::Url;
use utoipa::OpenApi;

use crate::{
    ApiConfig, Error,
    export::ExportSlots,
    file::FileLibrary,
    routes::{Routes, declarations::Proof},
};

/// The title and description of the OpenAPI document.
#[derive(OpenApi)]
#[openapi(
    info(title = "Acebau API", description = "Back office of the Acebau design brand."),
    components(schemas(FileField, Proof))
)]
pub(crate) struct ApiDoc;

/// Resources shared by requests to one API.
#[derive(Clone, FromRef)]
pub(crate) struct ApiState {
    pub(crate) database: Database,
    pub(crate) file_library: FileLibrary,
    pub(crate) exports: ExportSlots,
}

/// An API ready to serve requests.
pub struct Api {
    listener: TcpListener,
    router: Router,
}

impl Api {
    /// Prepares everything the API needs and starts listening.
    pub async fn init(config: ApiConfig) -> Result<Self, Error> {
        let database_url = Url::parse(&config.database_url).map_err(Error::DatabaseUrl)?;
        let mut database = Database::connect_with(&database_url, config.database.into()).await?;

        let file_library = FileLibrary::open(database.clone(), &config.files)?;
        let exports = ExportSlots::new(config.max_book_exports, config.max_evidence_exports);
        let address = SocketAddr::new(config.host, config.port);

        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;

        if let Some(settings) = config.settings() {
            database.singleton::<Settings>().insert_if_new(&settings).await?;
        }

        Ok(Self::new(
            listener,
            ApiState {
                database,
                file_library,
                exports,
            },
        ))
    }

    /// An API serving `state` on `listener`.
    fn new(listener: TcpListener, state: ApiState) -> Self {
        Self {
            listener,
            router: Routes::default().into_router(state),
        }
    }

    /// Serves requests until the process is asked to stop, then lets running requests finish.
    pub async fn run(self) -> Result<(), Error> {
        let mut terminate = signal(SignalKind::terminate()).map_err(Error::Signal)?;

        let shutdown = async move {
            tokio::select! {
                _ = signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
        };

        if let Ok(address) = self.listener.local_addr() {
            tracing::info!(%address, "listening");
        }

        axum::serve(self.listener, self.router)
            .with_graceful_shutdown(shutdown)
            .await
            .map_err(Error::Serve)
    }
}

#[cfg(test)]
mod tests {
    use std::{error::Error, num::NonZeroU16};

    use acebau_database::types::NonNegative;

    use super::*;
    use crate::{DatabaseConfig, FilesConfig};

    #[tokio::test]
    async fn invalid_database_url_errors_never_show_the_url() {
        let config = ApiConfig {
            host: [127, 0, 0, 1].into(),
            port: 0,
            database_url: "postgres://acebau:secret-password@localhost:notaport/acebau".to_owned(),
            database: DatabaseConfig::default(),
            files: FilesConfig {
                storage_dir: "storage".into(),
                max_file_size: NonNegative::new("1 B".parse().unwrap()).unwrap(),
            },
            max_book_exports: NonZeroU16::MIN,
            max_evidence_exports: NonZeroU16::MIN,
            overhead_rate: None,
            lifetime_warning: None,
        };

        let Err(error) = Api::init(config).await else {
            panic!("an invalid database URL must be rejected");
        };

        let mut messages = vec![error.to_string()];
        let mut source = error.source();

        while let Some(cause) = source {
            messages.push(cause.to_string());
            source = cause.source();
        }

        assert!(
            messages.iter().all(|message| !message.contains("secret-password")),
            "{messages:?}"
        );
    }
}
