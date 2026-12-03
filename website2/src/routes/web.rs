use laravel::prelude::*;

use crate::http::handlers::{contact, site};

pub fn routes(route: &mut Router) {
    route.get("/", site::homepage);
    route.get("/api/featured-items", site::featured_index);
    route.post("/contact", contact::store);
    route.get("/blog", site::blog_index);
    route.get("/blog/{slug}", site::blog_show);

    route.fallback(async || laravel::abort(404));
}
