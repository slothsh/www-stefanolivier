<script lang="ts">
    interface Props {
        error: {
            status: number;
            message: string;
        };
    }

    let { error }: Props = $props();
</script>

<main class="flex min-h-screen items-center justify-center gap-4 px-6">
    <span class="border-r border-gray-300 pr-4 text-lg font-medium">{error.status}</span>
    <p class="text-sm text-gray-500">{error.message}</p>
</main>
