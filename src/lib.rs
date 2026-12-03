wit_bindgen::generate!({
    path: "wit",
    inline: r#"
        package example:s3;

        world plugin {
            include rustpress:plugin/imports@1.2.0;
            export rustpress:plugin/store-media@1.2.0;
            export rustpress:plugin/delete-media@1.2.0;
        }
    "#,
    world: "example:s3/plugin",
    generate_all,
});

mod sign;

use crate::exports::rustpress::plugin::{delete_media, store_media};
use crate::rustpress::plugin::media::{MediaDeletion, MediaUpload};
use crate::rustpress::plugin::settings;
use sign::{Addressing, Bucket};
use std::time::{SystemTime, UNIX_EPOCH};

/// The server asks for an address that is valid for one hour
const UPLOAD_SECONDS: u32 = 3600;

/// The server sends the request immediately
const DELETE_SECONDS: u32 = 300;

/// Files never change, because every upload gets a new name
const CACHE_CONTROL: &str = "public, max-age=31536000, immutable";

struct S3;

/// The server checks that required settings have a value
fn setting(name: &str) -> String {
    settings::get(name).unwrap_or_default()
}

fn bucket() -> Bucket {
    Bucket {
        endpoint: setting("endpoint"),
        region: setting("region"),
        name: setting("bucket"),
        access_key: setting("access_key"),
        secret_key: setting("secret_key"),
        addressing: match setting("addressing").as_str() {
            "subdomain" => Addressing::Subdomain,
            _ => Addressing::Path,
        },
    }
}

/// Name of a file in the bucket
fn key(name: &str) -> String {
    match setting("folder").trim_matches('/') {
        "" => name.to_string(),
        folder => format!("{folder}/{name}"),
    }
}

fn now() -> Result<u64, String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "The clock of the server is wrong")?;
    Ok(now.as_secs())
}

// The plugin only creates signed addresses. The browser or the server sends the
// requests, and the secret key never leaves the plugin.

impl store_media::Guest for S3 {
    fn handle(upload: &MediaUpload) -> Result<(), String> {
        let key = key(&upload.name());
        let headers = [
            ("cache-control", CACHE_CONTROL.to_string()),
            ("content-length", upload.size().to_string()),
            ("content-type", upload.content_type()),
        ];
        upload.set_url(&bucket().presign("PUT", &key, &headers, now()?, UPLOAD_SECONDS)?);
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

impl delete_media::Guest for S3 {
    fn handle(deletion: &MediaDeletion) -> Result<(), String> {
        let key = key(&deletion.name());
        deletion.set_url(&bucket().presign("DELETE", &key, &[], now()?, DELETE_SECONDS)?);
        Ok(())
    }
}

export!(S3);
