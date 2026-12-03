wit_bindgen::generate!({
    path: "wit",
    inline: r#"
        package example:s3;

        world plugin {
            include rustpress:plugin/imports@1.1.0;
            export rustpress:plugin/store-media@1.1.0;
        }
    "#,
    world: "example:s3/plugin",
    generate_all,
});

mod sign;

use crate::exports::rustpress::plugin::store_media::{Guest, MediaUpload};
use crate::rustpress::plugin::settings;
use sign::{Addressing, Bucket};
use std::time::{SystemTime, UNIX_EPOCH};

/// The server asks for an address that is valid for one hour
const EXPIRES_SECONDS: u32 = 3600;

/// Files never change, because every upload gets a new name
const CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

struct S3;

/// The plugin only creates a signed address. The browser or the server sends the
/// file there, and the secret key never leaves the plugin.
impl Guest for S3 {
    fn handle(upload: &MediaUpload) -> Result<(), String> {
        // The server checks that required settings have a value
        let setting = |name: &str| settings::get(name).unwrap_or_default();
        let bucket = Bucket {
            endpoint: setting("endpoint"),
            region: setting("region"),
            name: setting("bucket"),
            access_key: setting("access_key"),
            secret_key: setting("secret_key"),
            addressing: match setting("addressing").as_str() {
                "subdomain" => Addressing::Subdomain,
                _ => Addressing::Path,
            },
        };
        let key = match setting("folder").trim_matches('/') {
            "" => upload.name(),
            folder => format!("{folder}/{}", upload.name()),
        };

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| "The clock of the server is wrong")?;
        let headers = [
            ("cache-control", CACHE_CONTROL.to_string()),
            ("content-length", upload.size().to_string()),
            ("content-type", upload.content_type()),
        ];
        upload.set_url(&bucket.presign("PUT", &key, &headers, now.as_secs(), EXPIRES_SECONDS)?);
        upload.set_header("Cache-Control", CACHE_CONTROL);

        let public = setting("public_url");
        upload.set_public_url(&format!(
            "{}/{}",
            public.trim_end_matches('/'),
            sign::encode(&key, true)
        ));
        Ok(())
    }
}

export!(S3);
