<script lang="ts">
    interface Props {
        laravelVersion: string;
    }

    let { laravelVersion }: Props = $props();
</script>

<svelte:head>
    <title>Welcome</title>
</svelte:head>

<main class="flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center">
    <h1 class="text-3xl font-semibold">Laravel for Rust</h1>
    <p class="text-sm text-gray-500">Version {laravelVersion}</p>
    <a class="text-sm underline" href="https://laravel.com/rust/docs">Documentation</a>
</main>
