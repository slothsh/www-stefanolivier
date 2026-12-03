use std::collections::HashSet;

use app::models::BlogPost;
use app::seeders;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn blog_seeder_creates_renderable_sample_posts(app: Application) -> laravel::Result<()> {
    app.freeze_time();
    app.seed(seeders::blog).await;

    let posts = BlogPost::all().await?;
    assert_eq!(posts.len(), 50);
    let mut slugs = HashSet::new();
    let now = laravel::now();

    for post in &posts {
        assert!(post.live);
        assert!(slugs.insert(&post.slug));
        assert!(!post.title.is_empty());
        assert!(post.title.chars().count() <= 32);
        assert!(post.blurb.chars().count() <= 512);
        assert!(post.author.as_ref().is_some_and(|author| !author.is_empty()));
        assert!(
            post.read_time
                .as_ref()
                .and_then(|time| time.parse::<u32>().ok())
                .is_some_and(|time| (60..=120).contains(&time))
        );
        let posted_at = post.posted_at.expect("seeded post has a date");
        assert!(posted_at >= now.minus(365.days()).timestamp());
        assert!(posted_at <= now.plus(365.days()).timestamp());

        let tags = post
            .tags
            .as_ref()
            .and_then(|tags| tags.as_array())
            .expect("tags are an array");
        assert!((1..=5).contains(&tags.len()));
        let unique_tags: HashSet<&str> = tags.iter().map(|tag| tag.as_str().expect("tag is a string")).collect();
        assert_eq!(unique_tags.len(), tags.len());
        assert!(
            unique_tags
                .iter()
                .all(|tag| ["tag1", "tag2", "tag3", "tag4", "tag5"].contains(tag))
        );

        let sections = post
            .structured_content
            .as_ref()
            .and_then(|content| content.as_array())
            .expect("sections are an array");
        assert!((6..=11).contains(&sections.len()));
        for section in sections {
            assert_eq!(section["kind"], "section");
            let children = section["children"].as_array().expect("section has children");
            assert!((7..=11).contains(&children.len()));
            assert_eq!(children.first().unwrap()["kind"], "heading");
            assert_eq!(children.last().unwrap()["kind"], "divider");
            for child in &children[1..children.len() - 1] {
                assert!(["paragraph", "code", "image", "callout"].contains(&child["kind"].as_str().unwrap()));
            }
        }
    }

    app.get("/blog")
        .await
        .assert_ok()
        .assert_inertia()
        .component("Blog")
        .has("posts");
    app.get(format!("/blog/{}", posts[0].slug))
        .await
        .assert_ok()
        .assert_inertia()
        .component("SingleBlogPost")
        .equals("post.title", &posts[0].title);
    Ok(())
}

#[laravel::test]
async fn default_seeder_includes_blog_posts(app: Application) {
    app.seed(seeders::database).await;
    app.assert_database_count("blog_posts", 50).await;
    app.assert_database_has("users", json!({"email": "test@example.com"}))
        .await;
}
