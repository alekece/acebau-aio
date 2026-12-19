# Staging

Each commit of `main` that passes CI runs on the staging server, at `https://<ACEBAU_STAGING_HOST>`. CD publishes
its images and moves their `:staging` tags; Dockhand, on the server, notices and updates the stack. GitHub never
connects to the server.

Dockhand deploys a change to `deploy/compose.yml` at its next sync, possibly a few minutes before CD publishes the
images of the same commit; the next image check brings them.

Staging starts empty: the API deletes its database and creates it again at each start, so at each deploy.

## Set up the server once

1. After the first CD run, open each package of the repository on GitHub, `acebau-api` and `acebau-web`, and set
   its visibility to public under *Package settings*, so the server pulls without credentials.
2. Create the volumes, which outlive the stack:

   ```sh
   docker volume create acebau-staging-database
   docker volume create acebau-staging-caddy
   ```

3. Write the API's settings to `/etc/acebau/config.toml`, readable by any user. They hold no secret; an empty
   file keeps every default, and `config.example.toml` lists the settings under `[command.serve]`.
4. In Dockhand, add a Git stack from this repository, branch `main`, compose file `deploy/compose.yml`, with
   auto-sync on. Give it these variables, the first two as secrets, such as from Doppler:

   | Variable | Value |
   | --- | --- |
   | `POSTGRES_PASSWORD` | The database password, a long random string. |
   | `ACEBAU_DATABASE_URL` | `postgres://acebau:<password, URL-encoded>@database:5432/acebau` |
   | `ACEBAU_STAGING_HOST` | The name or IP address you open in the browser, such as `192.168.1.20`. |
   | `ACEBAU_BIND_ADDRESS` | The server's LAN address to listen on, usually the same IP address. |
   | `ACEBAU_CONFIG_FILE` | Optional: the settings file, `/etc/acebau/config.toml` by default. |

5. Turn on auto-update for the stack's containers, checking every 5 minutes, so each new `:staging` image is
   deployed.

## Trust the staging certificate

Caddy signs the certificate with its own authority, kept in the `acebau-staging-caddy` volume. Copy its root
certificate from the server once the stack runs, then trust it on each computer that opens staging:

```sh
docker cp acebau-staging-proxy-1:/data/caddy/pki/authorities/local/root.crt acebau-staging.crt
```

- macOS: `sudo security add-trusted-cert -d -r trustRoot -k /Library/Keychains/System.keychain acebau-staging.crt`
- Windows, in an administrator prompt: `certutil -addstore -f ROOT acebau-staging.crt`

Firefox keeps its own list: import the file under *Settings › Privacy & Security › Certificates*.

This authority can sign a certificate for any site, so whoever controls the server or its Caddy volume could
impersonate any site to these computers: keep both private.
