use laravel::foundation::ApplicationBuilder;
use laravel::head::Head;
use laravel::{Application, inertia, model};

use crate::http::middleware::{HandleInertiaRequests, example_middleware};
use crate::models::User;
use crate::routes;
use crate::support::mail::{Smtp, SmtpTransport};

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(laravel::db::migrations!("database/migrations"))
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_routing(|routing, _| {
            routing
                .web(routes::web::routes)
                .api(routes::api::routes)
                .channels(routes::channels::routes)
                .health("/up");
        })
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["10.0.0.0/8"]);
            middleware.web(|web| {
                web.append(inertia::middleware(HandleInertiaRequests))
                    .append(example_middleware);
            });
        })
        .with_services(|app| {
            app.mail().extend("smtp", |_app, mailer| async move {
                let settings = mailer.settings::<Smtp>()?.clone();
                settings.validate()?;

                SmtpTransport::new(&settings)
            });
        })
        .with_head(|head, _| {
            head.defaults(
                Head::new()
                    .title_template("%s | Stefan Olivier")
                    .description("Software Engineer based in Cape Town, South Africa")
            );
        })
}

pub fn create() -> Application {
    configure().create()
}
