use laravel::mail::{self, Message};
use laravel::testing::prelude::*;

#[laravel::test]
async fn homepage_sends_the_expected_inertia_props(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Homepage")
        .has("featuredItems")
        .has("contactCardQrCode");
}

#[laravel::test]
async fn valid_contact_is_sent_to_the_site_owner(app: Application) {
    let mail = mail::fake();
    app.post("/contact")
        .from("/")
        .form([("name", "Alex"), ("email", "alex@example.com"), ("message", "Hello")])
        .await
        .assert_redirect_back();
    mail.assert_sent_where::<Message>(|sent| {
        sent.has_to("hello@stefanolivier.com") && sent.subject() == "Contact request from Alex"
    });
}
