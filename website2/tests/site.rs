use laravel::db::{self, values};
use laravel::testing::prelude::*;

#[laravel::test]
async fn featured_items_are_visible_ordered_and_filterable(app: Application) -> laravel::Result<()> {
    let now = laravel::now().timestamp();
    for (title, source, visible, order) in [
        ("Second", "blog", true, 2),
        ("First", "github", true, 1),
        ("Hidden", "blog", false, 0),
    ] {
        db::table("featured_items")
            .insert(values! {
                title: title, source_type: source, description: "Description", link_url: "https://example.com",
                is_visible: visible, sort_order: order, created_at: now, updated_at: now,
            })
            .await?;
    }
    app.get("/api/featured-items")
        .await
        .assert_ok()
        .assert_json_count(2)
        .assert_json_path("0.title", "First");
    app.get("/api/featured-items?source_type=blog")
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.title", "Second");
    Ok(())
}

#[laravel::test]
async fn contact_input_is_validated(app: Application) {
    app.post("/contact")
        .from("/")
        .form([("name", ""), ("email", "invalid"), ("message", "")])
        .await
        .assert_redirect_back_with_errors(&["name", "email", "message"]);
}

#[laravel::test]
async fn missing_blog_posts_redirect_to_index(app: Application) {
    app.get("/blog/missing").await.assert_redirect_to("/blog");
}
