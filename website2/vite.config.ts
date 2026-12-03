import inertia from '@inertiajs/vite';
import { svelte } from '@sveltejs/vite-plugin-svelte';
import tailwindcss from '@tailwindcss/vite';
import laravel from 'laravel-vite-plugin';
import { fileURLToPath, URL } from 'node:url';
import { defineConfig, lazyPlugins } from 'vite-plus';

export default defineConfig({
    lint: {
        ignorePatterns: ['public/**', 'bootstrap/ssr/**', 'storage/**', 'target/**', 'resources/js/Lib/conrect.ts'],
        options: { denyWarnings: true, typeAware: true, typeCheck: true },
    },
    fmt: {
        printWidth: 120,
        tabWidth: 4,
        singleQuote: true,
        ignorePatterns: ['**/*.md', 'resources/views/**', 'resources/js/Lib/conrect.ts'],
    },
    plugins: lazyPlugins(() => [
        laravel({
            input: ['resources/js/app.ts', 'resources/js/appPdf.ts', 'resources/js/appImage.ts'],
            refresh: ['resources/views/**'],
            detectTls: false,
        }),
        inertia(),
        svelte(),
        tailwindcss(),
    ]),
    resolve: {
        alias: {
            '@': fileURLToPath(new URL('./resources/js', import.meta.url)),
            '@conrect': fileURLToPath(new URL('./resources/js/Lib/conrect.ts', import.meta.url)),
        },
    },
    ssr: {
        noExternal: ['svelte-fa', 'svelte-sonner'],
    },
    server: {
        host: '127.0.0.1',
        watch: { ignored: ['**/storage/**', '**/target/**'] },
    },
});
