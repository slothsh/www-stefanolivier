use base64::{Engine, engine::general_purpose::STANDARD};
use indexmap::IndexMap;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Dates;
use qrcode::{EcLevel, QrCode, render::svg};
use serde_json::{Value, json};

use crate::models::{BlogPost, CvContent, FeaturedItem};

pub async fn homepage() -> laravel::Result<Page> {
    let items = visible_items(None).await?;
    let cv_download_url = cv_download_url().await?;
    let show_blog_link = BlogPost::query().exists().await?;
    let contact_card_qr_code = contact_card_qr_code()?;
    let cv_pdf_qr_code = cv_pdf_qr_code()?;

    Ok(inertia::render(
        "Homepage",
        props! {
            featuredItems => items.into_iter().map(|item| featured_item(&item, false)).collect::<Vec<_>>(),
            cvDownloadUrl => cv_download_url,
            contactCardQrCode => contact_card_qr_code,
            cvPdfQrCode => cv_pdf_qr_code,
            showBlogLink => show_blog_link,
        },
    ))
}

pub async fn blog_index() -> laravel::Result<Page> {
    let posts = BlogPost::query().order_by(BlogPost::posted_at.desc()).get().await?;
    let show_blog_link = !posts.is_empty();
    let mut grouped: IndexMap<String, Vec<Value>> = IndexMap::new();
    for post in posts {
        let group = post
            .posted_at
            .as_ref()
            .map(|date| date.format("%B %Y"))
            .unwrap_or_default();
        grouped.entry(group).or_default().push(json!({
            "title": post.title, "blurb": post.blurb, "slug": post.slug,
            "posted_at": post.posted_at, "tags": post.tags, "read_time": post.read_time,
            "author": post.author,
        }));
    }
    let cv_download_url = cv_download_url().await?;
    let cv_pdf_qr_code = if cv_download_url.is_some() {
        Some(cv_pdf_qr_code()?)
    } else {
        None
    };
    let contact_card_qr_code = contact_card_qr_code()?;
    Ok(inertia::render(
        "Blog",
        props! {
            posts => grouped,
            cvDownloadUrl => cv_download_url,
            contactCardQrCode => contact_card_qr_code,
            cvPdfQrCode => cv_pdf_qr_code,
            showBlogLink => show_blog_link,
        },
    ))
}

pub async fn blog_show(Params(slug): Params<String>) -> laravel::Result<Response> {
    let Some(post) = BlogPost::query().filter(BlogPost::slug.eq(slug)).first().await? else {
        return Ok(Redirect::to("/blog").into_response());
    };
    let cv_download_url = cv_download_url().await?;
    let cv_pdf_qr_code = if cv_download_url.is_some() {
        Some(cv_pdf_qr_code()?)
    } else {
        None
    };
    let contact_card_qr_code = contact_card_qr_code()?;
    Ok(inertia::render(
        "SingleBlogPost",
        props! {
            post => json!({"title": post.title, "content": post.content, "structured_content": post.structured_content,
                "tags": post.tags, "posted_at": post.posted_at, "read_time": post.read_time, "author": post.author}),
            cvDownloadUrl => cv_download_url,
            contactCardQrCode => contact_card_qr_code,
            cvPdfQrCode => cv_pdf_qr_code,
            showBlogLink => true,
        },
    )
    .into_response())
}

#[laravel::query]
pub struct FeaturedFilters {
    source_type: Option<String>,
}

pub async fn featured_index(Query(filters): Query<FeaturedFilters>) -> laravel::Result<Json<Vec<Value>>> {
    Ok(Json(
        visible_items(filters.source_type)
            .await?
            .iter()
            .map(|item| featured_item(item, true))
            .collect(),
    ))
}

async fn visible_items(source_type: Option<String>) -> laravel::Result<Vec<FeaturedItem>> {
    let mut query = FeaturedItem::query()
        .filter(FeaturedItem::is_visible.eq(true))
        .order_by(FeaturedItem::sort_order);
    if let Some(source_type) = source_type {
        query = query.filter(FeaturedItem::source_type.eq(source_type));
    }
    query.get().await
}

fn featured_item(item: &FeaturedItem, include_cover: bool) -> Value {
    let mut result = json!({
        "id": item.id, "sourceType": item.source_type, "title": item.title,
        "description": item.description, "imageUrl": item.image_url,
        "linkUrl": item.link_url, "linkText": item.link_text, "metadata": item.metadata,
    });
    if include_cover {
        result["coverImageContentA"] = json!(item.cover_image_content);
    }
    result
}

async fn cv_download_url() -> laravel::Result<Option<String>> {
    let cvs = CvContent::query().get().await?;
    Ok(cvs
        .iter()
        .any(|cv| {
            cv.tags
                .as_deref()
                .unwrap_or_default()
                .split(',')
                .any(|tag| tag == "latest")
        })
        .then(|| "/cv/latest/download".to_string()))
}

fn contact_card_qr_code() -> laravel::Result<String> {
    qr_code(
        "BEGIN:VCARD\r\nVERSION:3.0\r\nN:Olivier;Stefan;;;\r\nFN:Stefan Olivier\r\nTEL;TYPE=WORK,VOICE:+27761855537\r\nEMAIL:hello@stefanolivier.com\r\nURL:https://stefanolivier.com/\r\nURL:https://linkedin.com/in/stefan-olivier-628261145\r\nURL:https://github.com/slothsh\r\nEND:VCARD",
    )
}

fn cv_pdf_qr_code() -> laravel::Result<String> {
    qr_code(&format!(
        "{}/cv/latest/download",
        laravel::config().app.url.trim_end_matches('/')
    ))
}

fn qr_code(content: &str) -> laravel::Result<String> {
    let svg = QrCode::with_error_correction_level(content.as_bytes(), EcLevel::H)?
        .render::<svg::Color>()
        .min_dimensions(256, 256)
        .build();
    Ok(format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg)))
}
