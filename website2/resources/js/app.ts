import './bootstrap';
import './Lib/lib';
import '../css/app.css';
import { createInertiaApp, router } from '@inertiajs/svelte';
import { mount } from 'svelte';
import ContourBackground from './Components/ContourBackground.svelte';

void createInertiaApp({
    serverHead: true,
    progress: {
        color: '#F53003',
    },
});

if (typeof document !== 'undefined') {
    const contourBackground = document.getElementById('contour-bg');
    if (contourBackground) {
        mount(ContourBackground, { target: contourBackground });
    }
}

if (import.meta.env.DEV && typeof document !== 'undefined') {
    document.addEventListener('laravel:restarted', (event) => {
        event.preventDefault();
        router.reload();
    });
}
