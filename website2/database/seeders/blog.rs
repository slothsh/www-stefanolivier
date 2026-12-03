use laravel::db::seeder;

use crate::models::BlogPost;

#[seeder(without_events)]
pub async fn blog() -> laravel::Result<()> {
    BlogPost::factory().count(50).create().await?;
    Ok(())
}
