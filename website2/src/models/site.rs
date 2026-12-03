use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::time::{Dates, Timestamp, ToSpan};
use serde_json::{Value, json};

#[model]
pub struct BlogPost {
    pub id: i64,
    pub title: String,
    pub blurb: String,
    pub slug: String,
    pub content: String,
    pub structured_content: Option<Value>,
    pub tags: Option<Value>,
    pub read_time: Option<String>,
    pub live: bool,
    pub posted_at: Option<Timestamp>,
    pub author: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[factory(BlogPost)]
pub struct BlogPostFactory;

impl BlogPostFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<BlogPost> {
        let title = limit(fake.sentence(), 32);
        let blurb = limit(fake.paragraphs(3), 512);
        let slug = fake.unique().slug();
        let content = limit(fake.paragraphs(10), 2048);
        let section_count = fake.number(6..=11);
        let sections: Vec<Value> = (0..section_count).map(|_| section(fake)).collect();
        let mut available_tags = vec!["tag1", "tag2", "tag3", "tag4", "tag5"];
        let tag_count = fake.number(1..=5);
        let tags: Vec<&str> = (0..tag_count)
            .map(|_| {
                let index = fake.number(0..=(available_tags.len() - 1) as u32) as usize;
                available_tags.remove(index)
            })
            .collect();
        let read_time = fake.number(60..=120).to_string();
        let now = laravel::now();
        let posted_at = fake.between(now.minus(365.days()).timestamp(), now.plus(365.days()).timestamp());
        let author = fake.name();

        create!(BlogPost {
            title,
            blurb,
            slug,
            content,
            structured_content: json!(sections),
            tags: json!(tags),
            read_time,
            live: true,
            posted_at,
            author,
        })
    }
}

fn section(fake: &mut Faker) -> Value {
    let title = limit(fake.sentence(), 32);
    let heading = limit(fake.sentence(), 32);
    let count = fake.number(5..=9);
    let mut children = vec![json!({"kind": "heading", "content": heading})];
    children.extend((0..count).map(|_| random_child(fake)));
    children.push(json!({"kind": "divider"}));
    json!({"kind": "section", "content": title, "children": children})
}

fn random_child(fake: &mut Faker) -> Value {
    match fake.number(0..=3) {
        0 => json!({"kind": "paragraph", "content": limit(fake.paragraphs(2), 256)}),
        1 => {
            let count = fake.number(1..=8);
            let lines: Vec<String> = (0..count)
                .map(|_| format!("// {}", limit(fake.sentence(), 64)))
                .collect();
            json!({"kind": "code", "content": lines.join("\n"), "language": "typescript"})
        }
        2 => {
            let height = fake.number(250..=500);
            json!({"kind": "image", "source": format!("https://picsum.photos/{height}/{height}"),
                "height": height, "caption": limit(fake.sentence(), 16)})
        }
        _ => {
            let icon = ["question", "warning", "hint", "error", "info"][fake.number(0u8..=4) as usize];
            let count = fake.number(2..=4);
            let children: Vec<Value> = (0..count)
                .map(|_| json!({"kind": "paragraph", "content": limit(fake.paragraph(), 128)}))
                .collect();
            json!({"kind": "callout", "content": limit(fake.sentence(), 32), "icon": icon, "children": children})
        }
    }
}

fn limit(text: String, length: usize) -> String {
    text.chars().take(length).collect()
}

#[model]
pub struct FeaturedItem {
    pub id: i64,
    pub source_type: String,
    pub source_id: Option<String>,
    pub title: String,
    pub description: String,
    pub image_url: Option<String>,
    pub cover_image_content: Option<String>,
    pub link_url: String,
    pub link_text: String,
    pub metadata: Option<Value>,
    pub sort_order: i32,
    pub is_visible: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model(table = "cv_content")]
pub struct CvContent {
    pub id: i64,
    pub content: Value,
    pub tags: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

#[model(table = "cover_letter_content")]
pub struct CoverLetterContent {
    pub id: i64,
    pub content: Value,
    pub tags: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
