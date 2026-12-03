use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Contact {
    #[env("MAIL_ME_ADDRESS", default = "hello@stefanolivier.com")]
    pub address: String,
}
