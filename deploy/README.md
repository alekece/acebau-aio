# Staging stack

`compose.yml` runs the app from its `:staging` images, served over HTTPS with a certificate from Caddy's own
authority.

## Environment variables

| Variable | What it is |
| --- | --- |
| `POSTGRES_PASSWORD` | The database password. Secret. |
| `ACEBAU_DATABASE_URL` | `postgres://acebau:<password, URL-encoded>@database:5432/acebau`. Secret. |
| `ACEBAU_STAGING_HOST` | The host name or IP address the certificate is issued for. |
| `ACEBAU_BIND_ADDRESS` | The address HTTPS listens on, port 443. |
| `ACEBAU_CONFIG_FILE` | Optional: the path of the settings file, `/etc/acebau/config.toml` by default. |
| `ACEBAU_DATABASE_VOLUME` | Optional: the database volume, `acebau-staging-database` by default. |
| `ACEBAU_CADDY_VOLUME` | Optional: Caddy's volume, holding its certificate authority, `acebau-staging-caddy` by default. |

## Volumes

Both volumes are external: they must exist before the stack starts, and removing the stack keeps them.

```sh
docker volume create acebau-staging-database
docker volume create acebau-staging-caddy
```

## Settings file

The API reads its settings from the file at `ACEBAU_CONFIG_FILE`, mounted read-only; it must exist and be readable
by every user. An empty file keeps every default; `config.example.toml` lists the settings, under
`[command.serve]`.
