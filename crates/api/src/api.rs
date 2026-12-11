use std::net::SocketAddr;

use acebau_database::Database;
use acebau_storage::Storage;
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

use crate::{ApiConfig, Error, config::MachineSettings, multipart::MultipartOptions, routes::Routes};

/// The title and description of the OpenAPI document.
#[derive(OpenApi)]
#[openapi(info(title = "Acebau API", description = "Back office of the Acebau design brand."))]
pub(crate) struct ApiDoc;

/// What the routes share: the database, the storage of file contents, how files are received and the settings of
/// the machines' figures.
#[derive(Clone, FromRef)]
pub(crate) struct ApiState {
    pub(crate) database: Database,
    pub(crate) storage: Storage,
    pub(crate) multipart: MultipartOptions,
    pub(crate) settings: MachineSettings,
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
        let database = Database::connect_with(&database_url, config.database.into()).await?;

        let storage = Storage::open(&config.storage_directory)?;
        let multipart = config.multipart_options();
        let settings = config.machine_settings();
        let address = SocketAddr::new(config.host, config.port);

        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;

        Ok(Self::new(
            listener,
            ApiState {
                database,
                storage,
                multipart,
                settings,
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
    use std::error::Error;

    use acebau_database::models::{LifetimeWarning, OverheadFactor};
    use acebau_unit::DataSize;

    use super::*;
    use crate::DatabaseConfig;

    #[tokio::test]
    async fn invalid_database_url_errors_never_show_the_url() {
        let config = ApiConfig {
            host: [127, 0, 0, 1].into(),
            port: 0,
            database_url: "postgres://acebau:secret-password@localhost:notaport/acebau".to_owned(),
            database: DatabaseConfig::default(),
            storage_directory: "storage".into(),
            max_file_size: DataSize::from_bytes(1),
            overhead_factor: OverheadFactor::default(),
            lifetime_warning: LifetimeWarning::default(),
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
