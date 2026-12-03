---
name: inertia-frontend
description: Builds Inertia 3, Svelte 5, TypeScript, and Tailwind frontends in a Laravel for Rust application. Use when editing resources/js/, resources/css/, resources/views/, or wiring Inertia responses and shared props.
---

# Inertia Frontend (Svelte + TypeScript + Vite Plus)

Consult the installed Laravel for Rust `inertia.md` (located via `.agents/skills/writing-laravel-rust-apps/scripts/docs-path.sh`) for server-side rendering, shared props, flash data, error pages, and testing. Use the [Inertia 3 docs](https://inertiajs.com/docs/v3) for client-side APIs, selecting the Svelte examples. The server-side examples there may use Laravel PHP rather than Rust.

## Layout

- `resources/js/app.ts` starts `@inertiajs/svelte`. The Inertia Vite plugin handles page resolution, mounting, and SSR hydration.
- `resources/js/pages/` contains page components. `inertia::render("Posts/Index", ...)` resolves to `resources/js/pages/Posts/Index.svelte`.
- `resources/js/pages/Error.svelte` handles Inertia error responses.
- `resources/views/app.html` is the root HTML template.
- `resources/css/app.css` is the Tailwind CSS v4 entry point.
- `src/http/middleware/handle_inertia_requests.rs` controls shared props and the error page.

Put reusable components in `resources/js/components/`, layouts in `resources/js/layouts/`, and shared types in `resources/js/types/`. The `@/` alias maps to `resources/js/`.

## Conventions

- Render pages from `web` routes with `inertia::render(...)`. Keep `HandleInertiaRequests` registered on the `web` middleware group in `src/app.rs`.
- Type each page's `$props()` to match the Rust `props!` payload. Only send the data the page needs, and handle missing deferred props.
- Use `Link`, `Form`, and `useForm` from `@inertiajs/svelte` for Inertia navigation and submissions. Redirect after mutations so Inertia can follow the redirect and display validation errors.
- Use `inertia::flash` for one-time messages and `usePage().flash` to read them. Type-check the value before rendering it.
- Use `<svelte:head>` for page metadata. Keep the first server and client renders consistent, and use `onMount` for browser-only work.
- Define Tailwind theme tokens with `@theme` in `resources/css/app.css`.

## Verification

```sh
bun install --frozen-lockfile
bun run types:check
bun run check
bun run build:ssr
```
