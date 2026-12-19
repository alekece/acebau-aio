# Staging

Each commit of `main` that passes CI runs on the staging server, at `https://<ACEBAU_STAGING_HOST>`. CD publishes
its images and moves their `:staging` tags; Dockhand, on the server, pulls them and updates the stack.

Dockhand deploys a change to `deploy/compose.yml` at its next sync, which can come a few minutes before CD publishes
the images of the same commit.

The `reset` service empties the database, deleting every table and record, each time the stack is deployed, before
the API starts. A deploy that leaves the running API in place empties the database under it: the API then fails
its requests until `api` restarts.

## Set up the server once

1. After the first CD run, open each package of the repository on GitHub, `acebau-api` and `acebau-web`, and set
   its visibility to public under *Package settings*.
2. Create the volumes, which outlive the stack:

   ```sh
   docker volume create acebau-staging-database
   docker volume create acebau-staging-caddy
   ```

3. Write the API's settings to `/etc/acebau/config.toml`, readable by every user, without any secret. An empty
   file keeps every default; `config.example.toml` lists the settings, under `[command.serve]`.
4. In Dockhand, add a Git stack from this repository, branch `main`, compose file `deploy/compose.yml`, with
   auto-sync on. Give it these variables, the first two as secrets:

   | Variable | Value |
   | --- | --- |
   | `POSTGRES_PASSWORD` | The database password, a long random string. |
   | `ACEBAU_DATABASE_URL` | `postgres://acebau:<password, URL-encoded>@database:5432/acebau` |
   | `ACEBAU_STAGING_HOST` | The host name or IP address browsers open. |
   | `ACEBAU_BIND_ADDRESS` | The server's LAN address to listen on. |
   | `ACEBAU_CONFIG_FILE` | Optional: the settings file, `/etc/acebau/config.toml` by default. |

5. Turn on the stack's auto-update, checking every 5 minutes: it deploys each new `:staging` image.

## Trust the staging certificate

Caddy signs the certificate with its own authority, kept in the `acebau-staging-caddy` volume. Copy its root
certificate from the server once the stack runs, then trust it on each computer that opens staging:

```sh
docker cp acebau-staging-proxy-1:/data/caddy/pki/authorities/local/root.crt acebau-staging.crt
```

- macOS: `sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain acebau-staging.crt`
- Windows, in an administrator prompt: `certutil -addstore -f ROOT acebau-staging.crt`

Firefox keeps its own list: import the file under *Settings › Privacy & Security › Certificates*.

The authority can sign a certificate for any site: whoever controls the server or the Caddy volume can impersonate
any site to the computers that trust it.
