<p align="center"><a href="https://laravel.com" target="_blank"><img src="https://raw.githubusercontent.com/laravel/art/master/logo-lockup/5%20SVG/2%20CMYK/1%20Full%20Color/laravel-logolockup-cmyk-red.svg" width="400" alt="Laravel Logo"></a></p>

## About Laravel

Laravel for Rust is a full-stack web framework built for ambitious applications. We believe building software should be a productive, rewarding experience from day one. Laravel gives you everything you need out of the box by handling the foundational pieces of modern web development, such as:

- [Simple, fast routing engine](https://laravel.com/rust/docs/routing).
- A Svelte 5 and TypeScript frontend with [Inertia 3](https://inertiajs.com/docs/v3/getting-started).
- Expressive [request validation](https://laravel.com/rust/docs/validation).
- Multiple back-ends for [session](https://laravel.com/rust/docs/session) and [cache](https://laravel.com/rust/docs/cache) storage.
- Expressive, intuitive [database ORM](https://laravel.com/rust/docs/models).
- Database agnostic [schema migrations](https://laravel.com/rust/docs/migrations).
- [Robust background job processing](https://laravel.com/rust/docs/queues).
- [Concurrent task management](https://laravel.com/rust/docs/tasks).
- [Durable, fault-tolerant workflows](https://laravel.com/rust/docs/workflows).
- [Real-time event broadcasting](https://laravel.com/rust/docs/broadcasting).

Laravel is accessible, powerful, and provides tools required for large, robust applications.

## Frontend development

From this directory, run `bun install --frozen-lockfile` and `bun run dev` to start the Rust server, queue worker, and Vite. Inertia resolves page names from `resources/js/pages/` (for example, `Welcome` resolves to `Welcome.svelte`).

Run `bun run types:check` and `bun run check` to verify frontend changes. Use `bun run build` for client assets. For SSR, set `INERTIA_SSR=true`, run `bun run build:ssr`, and start `bun run ssr` alongside the Rust server. The SSR server uses Node.js.

## Blog sample data

After running `laravel migrate`, use `laravel db:seed blog` to add 50 randomly generated sample blog posts. The default `laravel db:seed` also runs the blog seeder and creates the starter test user. Running the blog seeder again adds another 50 posts; it does not import real posts from the PHP application.

## Mail

Contact email goes through the existing authenticated SMTP relay with the application's own `smtp` mailer, a custom transport built on lettre 0.11 (Tokio, Rustls) behind the standard Laravel mail API: no call site changes, `MAIL_MAILER=smtp` selects it and `MAIL_MAILER=log` (the local default) stays available without any SMTP credentials.

| Variable | Meaning |
| --- | --- |
| `MAIL_HOST` | The relay's hostname. Required once `MAIL_MAILER=smtp` sends. |
| `MAIL_PORT` | The relay's port. Defaults to the encryption's standard port: 465, 587, or 25. |
| `MAIL_ENCRYPTION` | `smtps` (default) for implicit TLS on 465, `tls` for required STARTTLS on 587, or `none` for a plaintext relay. `none` is rejected with credentials, so it only serves an unauthenticated local test relay. |
| `MAIL_USERNAME`, `MAIL_PASSWORD` | Relay credentials, which must be set together. |
| `MAIL_TIMEOUT` | Seconds one SMTP command may take, from 1 to 60, defaulting to 10. An invalid value or an unknown `MAIL_ENCRYPTION` fails at startup; a missing host or mismatched credentials fails on the mailer's first send with the variable named, never the password. |

The transport reuses Laravel's rendered MIME unchanged, sends it with an envelope built from the sender and the To, Cc, and Bcc addresses (so Bcc stays out of the delivered headers), and leaves TLS hostname and certificate verification on: a relay with a bad certificate is rejected rather than bypassed, and required STARTTLS never downgrades to plaintext.

Production uses implicit TLS: `MAIL_HOST=smtp.stefanolivier.com`, `MAIL_PORT=465`, `MAIL_ENCRYPTION=smtps`, with `MAIL_PASSWORD` injected from the staging job's Vault path by `.env.production.tpl`. Provision the same relay credential there as used by the PHP deployment. Never put relay credentials in `.env` files or images.

**Validated behavior.** The automated suite (`cargo test --test smtp`) proves delivery against a throwaway local relay: the Laravel MIME (subject, recipients, custom headers, attachments), the explicit envelope including Bcc privacy, AUTH LOGIN, queued delivery resolving the registered transport, temporary (451) and permanent (550) relay errors, an unreachable relay, implicit-TLS and STARTTLS refusal against a plaintext relay, the configuration failures above, and that `mail::fake()` still intercepts sends.

**Deployment-only checks.** Only the real relay can verify its certificate chain, its authentication scheme, and actual inbox delivery. Smoke-test on staging before production: deploy with the production-style template but staging Vault credentials, set `MAIL_ME_ADDRESS` and `MAIL_FROM_ADDRESS` to an operator-controlled mailbox, submit the contact form once, confirm exactly one message arrives with intact headers, and check the logs for `mail.send` errors. Never run this against production credentials or send live mail.

**Queued retries and duplicates.** A queued email rides the framework's shared delivery job: three attempts, 10 seconds and then a minute apart, after which it lands in `failed_jobs`. Laravel 0.1.4 retries every SMTP failure, including a permanent 5xx rejection, because the transport propagates the relay's answer without classifying it. SMTP offers no idempotency key: if the relay accepts a message and the connection drops before the client sees the success, the retry can deliver the same email twice. `send` reports failures to the caller, and `send_background` never retries at all.

## Production environment

`website2/.env.production.tpl` is rendered by `infrastructure/website2/staging.nomad.hcl` as a Nomad runtime environment template (`env = true`, `error_on_missing_key = true`). The staging workload identity cannot read the PHP job's private Vault paths. Before deployment, provision copies of the existing credentials under `kv/data/default/website-stefanolivier-staging/app` (`key`), `kv/data/default/website-stefanolivier-staging/email` (`password`), and `kv/data/default/website-stefanolivier-staging/certs/postgres` (`ca`, `cert`, `key`). Preserve the original values and restrict access according to the staging workload policy. Nomad’s environment parser decodes the JSON-quoted secret values, preserving special characters in the SMTP password. Do not source the rendered file as shell code or bake it into an image.

Give the task access to the `database` service in Consul and the staging Vault secret paths. Nomad's HTTP health check requests the homepage. Check Consul catalog registration, health, ACLs, namespace, and datacenter if the service lookup is unavailable. Render the PostgreSQL CA, client certificate, and private key from `kv/data/default/website-stefanolivier-staging/certs/postgres` to `/secrets/certs/postgres-ca.crt`, `/secrets/certs/postgres.crt`, and `/secrets/certs/postgres.key`, using restrictive permissions. Gotenberg credentials and the Discord webhook are intentionally not injected until the Rust app uses those integrations.

`Dockerfile.rust`, `.github/workflows/build-rust-staging.yml`, and `infrastructure/website2/staging.nomad.hcl` build and deploy the separate `website-stefanolivier-staging` image and Consul service. The workflow uses the existing registry and Nomad GitHub secrets. The staging origin is `https://staging.stefanolivier.com`; configure ingress to route that hostname to the staging Consul service before deploying. Relevant pushes to `main` deploy staging automatically. Nomad retrieves the existing Vault secrets and Consul database endpoint at runtime; the GitHub runner does not render secrets into the image.

The staging app shares the production PostgreSQL data, but uses file sessions with a separate cookie name, a per-process memory cache, and the synchronous queue. This avoids consuming PHP queue jobs or assuming its SQLite cache/queue tables exist in PostgreSQL. Sessions and cache are lost on restart, are not shared between instances, and queue work is not durable. The production template is currently configured for this staging deployment. A shared session store and a separate durable queue are needed before scaling or making this configuration production.

The build and job **do not run migrations or seeders**. Before deployment, verify the existing production schema against the Rust models using a restored database copy; particularly check PostgreSQL JSON and timestamps, missing columns, and permissions. Rust migrations can collide with existing PHP tables, and this app still writes contact submissions to the shared `logs_emails` table and sends real email. Back up production, avoid applying Rust migrations directly until a reviewed compatibility plan exists, and use a controlled recipient for a staging mail smoke test. Configure trusted reverse proxies for the actual load balancer. CV, cover-letter, and cover-image download controllers remain unported.

## Learning Laravel

Laravel for Rust has extensive and thorough [documentation](https://laravel.com/rust/docs), making it a breeze to get started with the framework. If you're new to Laravel for Rust, start with the [installation guide](https://laravel.com/rust/docs/installation).

## Code of Conduct

In order to ensure that the Laravel community is welcoming to all, please review and abide by the [Code of Conduct](https://laravel.com/docs/contributions#code-of-conduct).

## Security Vulnerabilities

If you discover a security vulnerability within Laravel, please send an e-mail to Taylor Otwell via [taylor@laravel.com](mailto:taylor@laravel.com). All security vulnerabilities will be promptly addressed.

## License

Laravel for Rust is open-sourced software licensed under the [MIT license](https://opensource.org/licenses/MIT).
