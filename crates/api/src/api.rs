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

use crate::{ApiConfig, Error, files::Files, routes::Routes};

/// The title and description of the OpenAPI document.
#[derive(OpenApi)]
#[openapi(
    info(title = "Acebau API", description = "Back office of the Acebau design brand."),
    components(schemas(FileField))
)]
pub(crate) struct ApiDoc;

/// What the routes share: the database and the files.
#[derive(Clone, FromRef)]
pub(crate) struct ApiState {
    pub(crate) database: Database,
    pub(crate) files: Files,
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

        if config.reset_database {
            tracing::warn!("resetting the database");
            Database::recreate(&database_url).await?;
        }

        let mut database = Database::connect_with(&database_url, config.database.into()).await?;

        let files = Files::open(database.clone(), &config.files)?;
        let address = SocketAddr::new(config.host, config.port);

        let listener = TcpListener::bind(address)
            .await
            .map_err(|source| Error::Bind { address, source })?;

        if let Some(settings) = config.settings() {
            database.singleton::<Settings>().insert_if_new(&settings).await?;
        }

        Ok(Self::new(listener, ApiState { database, files }))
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
    use std::{error::Error, path::Path};

    use acebau_database::types::NonNegative;
    use sqlx::{Postgres, migrate::MigrateDatabase};
    use tempfile::TempDir;

    use super::*;
    use crate::{DatabaseConfig, FilesConfig};

    /// The configuration of an API on any free port, with the database at `database_url` and no setting set.
    fn config(database_url: &str, storage_dir: &Path) -> ApiConfig {
        ApiConfig {
            host: [127, 0, 0, 1].into(),
            port: 0,
            database_url: database_url.to_owned(),
            reset_database: false,
            database: DatabaseConfig::default(),
            files: FilesConfig {
                storage_dir: storage_dir.into(),
                max_file_size: "1 B".parse().unwrap(),
            },
            overhead_rate: None,
            lifetime_warning: None,
        }
    }

    #[tokio::test]
    async fn invalid_database_url_errors_never_show_the_url() {
        let config = config(
            "postgres://acebau:secret-password@localhost:notaport/acebau",
            Path::new("storage"),
        );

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

    #[tokio::test]
    async fn the_database_is_reset_at_start_only_when_the_configuration_asks() {
        let mut database_url = Url::parse(&std::env::var("DATABASE_URL").unwrap()).unwrap();
        database_url.set_path("acebau_reset_database_test");

        let storage = TempDir::new().unwrap();
        let config = config(database_url.as_str(), storage.path());

        let overhead_rate = || async {
            let mut database = Database::connect(&database_url).await.unwrap();

            database.singleton::<Settings>().fetch().await.unwrap().overhead_rate
        };

        Database::recreate(&database_url).await.unwrap();

        Api::init(ApiConfig {
            overhead_rate: Some(NonNegative::new("0.5".parse().unwrap()).unwrap()),
            ..config.clone()
        })
        .await
        .unwrap();

        Api::init(config.clone()).await.unwrap();

        assert_eq!(overhead_rate().await.to_string(), "0.5");

        Api::init(ApiConfig {
            reset_database: true,
            ..config
        })
        .await
        .unwrap();

        assert_eq!(overhead_rate().await, Settings::default().overhead_rate);

        Postgres::force_drop_database(database_url.as_str()).await.unwrap();
    }
}
