use std::net::SocketAddr;

use acebau_database::{Connection, Database, models::Settings};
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
    files::Files,
    routes::{Routes, events::Events},
};

/// The title and description of the OpenAPI document.
#[derive(OpenApi)]
#[openapi(info(title = "Acebau API", description = "Back office of the Acebau design brand."))]
pub(crate) struct ApiDoc;

/// What the routes share: the database, the files and the change events.
#[derive(Clone, FromRef)]
pub(crate) struct ApiState {
    pub(crate) database: Database,
    pub(crate) files: Files,
    pub(crate) events: Events,
}

/// An API ready to serve requests.
pub struct Api {
    listener: TcpListener,
    router: Router,
    events: Events,
}

impl Api {
    /// Prepares everything the API needs and starts listening.
    pub async fn init(config: ApiConfig) -> Result<Self, Error> {
        let database_url = Url::parse(&config.database_url).map_err(Error::DatabaseUrl)?;
        let mut database = Database::connect_with(&database_url, config.database.into()).await?;

        let files = Files::open(database.clone(), &config.files)?.with_orphan_cleanup();
        let address = SocketAddr::new(config.host, config.port);

        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;

        if let Some(settings) = config.settings() {
            database.singleton::<Settings>().insert_if_new(&settings).await?;
        }

        let events = Events::watch(database.clone()).await?;

        Ok(Self::new(
            listener,
            ApiState {
                database,
                files,
                events,
            },
        ))
    }

    /// An API serving `state` on `listener`.
    fn new(listener: TcpListener, state: ApiState) -> Self {
        Self {
            listener,
            events: state.events.clone(),
            router: Routes::default().into_router(state),
        }
    }

    /// Serves requests until the process is asked to stop, then ends the event streams and lets running requests
    /// finish.
    pub async fn run(self) -> Result<(), Error> {
        let mut terminate = signal(SignalKind::terminate()).map_err(Error::Signal)?;
        let events = self.events;

        let shutdown = async move {
            tokio::select! {
                _ = signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }

            events.end();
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
                max_file_size: "1 B".parse().unwrap(),
                orphan_retention: "1 h".parse().unwrap(),
            },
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
