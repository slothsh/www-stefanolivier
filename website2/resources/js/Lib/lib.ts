import './bio';
import { route as routeFn } from 'ziggy-js';

const routeConfig = {
    url: typeof window === 'undefined' ? 'http://localhost' : window.location.origin,
    port: null,
    defaults: {},
    routes: {
        'home.index': { uri: '/', methods: ['GET', 'HEAD'] },
        'featured-items.index': { uri: 'api/featured-items', methods: ['GET', 'HEAD'] },
        'contact.store': { uri: 'contact', methods: ['POST'] },
        'blog.index': { uri: 'blog', methods: ['GET', 'HEAD'] },
        'blog.show': { uri: 'blog/{slug}', methods: ['GET', 'HEAD'], parameters: ['slug'] },
        'cv.latest.download': { uri: 'cv/latest/download', methods: ['GET', 'HEAD'] },
        'coverImage.download': {
            uri: 'cover-image/{featuredItem}/{width}/{height}/download',
            methods: ['GET', 'HEAD'],
            parameters: ['featuredItem', 'width', 'height'],
        },
        'cover-letter.download': {
            uri: 'cover-letter/{id}/download',
            methods: ['GET', 'HEAD'],
            parameters: ['id'],
        },
    },
};

declare global {
    var route: typeof routeFn;
    var Ziggy: typeof routeConfig;
}

globalThis.Ziggy = routeConfig;
globalThis.route = routeFn;
