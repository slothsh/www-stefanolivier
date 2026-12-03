use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    if !tx.schema().has_table("blog_posts").await? {
        tx.schema().create("blog_posts", |table| {
            table.id();
            table.string("title").length(128);
            table.string("blurb").length(512);
            table.string("slug").length(128);
            table.text("content");
            table.json("structured_content").nullable();
            table.json("tags").nullable();
            table.text("read_time").nullable();
            table.boolean("live").default(false);
            table.timestamp("posted_at").nullable();
            table.string("author").length(128).nullable();
            table.timestamps();
        }).await?;
    }
    if !tx.schema().has_table("featured_items").await? {
        tx.schema().create("featured_items", |table| {
            table.id();
            table.string("source_type").length(32);
            table.string("source_id").length(128).nullable();
            table.string("title").length(128);
            table.string("description").length(512);
            table.string("image_url").length(512).nullable();
            table.text("cover_image_content").nullable();
            table.string("link_url").length(512);
            table.string("link_text").length(64).default("View Project");
            table.json("metadata").nullable();
            table.integer("sort_order").default(0);
            table.boolean("is_visible").default(true);
            table.timestamps();
            table.index(["source_type", "source_id"]);
            table.index("sort_order");
        }).await?;
    }
    for table_name in ["cv_content", "cover_letter_content"] {
        if !tx.schema().has_table(table_name).await? {
            tx.schema().create(table_name, |table| {
                table.id();
                table.json("content");
                table.string("tags").nullable();
                table.timestamps();
            }).await?;
        }
    }
    if !tx.schema().has_table("logs_emails").await? {
        tx.schema().create("logs_emails", |table| {
            table.id();
            table.string("name");
            table.string("email");
            table.text("message");
            table.timestamps();
        }).await?;
    }
    Ok(())
}
