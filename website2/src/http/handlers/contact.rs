use laravel::db::{self, values};
use laravel::inertia;
use laravel::mail::{self, Message};
use laravel::prelude::*;

use crate::config::contact::Contact;

#[laravel::input]
#[validate(anyone)]
pub struct ContactInput {
    #[validate(required, max_length(255))]
    name: String,
    #[validate(required, email, max_length(255))]
    email: String,
    #[validate(required, max_length(5000))]
    message: String,
}

pub async fn store(Valid(input): Valid<ContactInput>) -> laravel::Result<Redirect> {
    let now = laravel::now().timestamp();
    db::table("logs_emails")
        .insert(values! {
            name: &input.name, email: &input.email, message: &input.message,
            created_at: now, updated_at: now,
        })
        .await?;

    let recipient = laravel::config().section::<Contact>().address.clone();
    let message = Message::new()
        .subject(format!("Contact request from {}", input.name))
        .text(format!(
            "Name: {}\nEmail: {}\n\n{}",
            input.name, input.email, input.message
        ));
    mail::to(recipient).send(message).await?;
    inertia::flash("success", "Your message has been sent successfully.")?;
    Ok(Redirect::back())
}
