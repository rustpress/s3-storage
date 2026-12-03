//! Signed addresses for S3 (AWS Signature Version 4 with query parameters)
//! <https://docs.aws.amazon.com/AmazonS3/latest/API/sigv4-query-string-auth.html>

use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};

pub enum Addressing {
    /// `https://endpoint/bucket/key`
    Path,
    /// `https://bucket.endpoint/key`
    Subdomain,
}

pub struct Bucket {
    /// Address of the service, which can contain a path
    pub endpoint: String,
    pub region: String,
    pub name: String,
    pub access_key: String,
    pub secret_key: String,
    pub addressing: Addressing,
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn hmac(key: &[u8], text: &str) -> Vec<u8> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC accepts keys of any length");
    mac.update(text.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

/// Percent-encode everything except unreserved characters, as the signature requires
pub fn encode(text: &str, keep_slashes: bool) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                encoded.push(byte as char)
            }
            b'/' if keep_slashes => encoded.push('/'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// Format seconds since 1970 as `20130524T000000Z`
fn timestamp(seconds: u64) -> String {
    // Days to a date: https://howardhinnant.github.io/date_algorithms.html#civil_from_days
    let days = seconds / 86400 + 719_468;
    let era = days / 146_097;
    let day_of_era = days % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (seconds / 3600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}{month:02}{day:02}T{hour:02}{minute:02}{second:02}Z")
}

impl Bucket {
    /// Create an address that allows one kind of request for a limited time. The
    /// request must contain the headers, which are sorted and in lowercase.
    pub fn presign(
        &self,
        method: &str,
        key: &str,
        headers: &[(&str, String)],
        now: u64,
        expires: u32,
    ) -> Result<String, String> {
        let (scheme, rest) = self
            .endpoint
            .split_once("://")
            .ok_or("The S3 endpoint is not an address")?;
        let (host, base) = rest.split_once('/').unwrap_or((rest, ""));
        let default_port = if scheme == "https" { ":443" } else { ":80" };
        let host = host
            .strip_suffix(default_port)
            .unwrap_or(host)
            .to_lowercase();
        let mut path = String::from("/");
        let base = base.trim_matches('/');
        if !base.is_empty() {
            path += &format!("{base}/");
        }
        let host = match self.addressing {
            Addressing::Path => {
                path += &format!("{}/", encode(&self.name, false));
                host
            }
            Addressing::Subdomain => format!("{}.{host}", self.name),
        };
        path += &encode(key, true);

        let mut all: Vec<(&str, &str)> = vec![("host", &host)];
        all.extend(headers.iter().map(|(name, value)| (*name, value.trim())));
        all.sort();
        let canonical_headers: String = all
            .iter()
            .map(|(name, value)| format!("{name}:{value}\n"))
            .collect();
        let names: Vec<&str> = all.iter().map(|(name, _)| *name).collect();
        let signed_headers = names.join(";");

        let time = timestamp(now);
        let date = &time[..8];
        let scope = format!("{date}/{}/s3/aws4_request", self.region);
        // Already in the order that the signature requires
        let query = format!(
            "X-Amz-Algorithm=AWS4-HMAC-SHA256&X-Amz-Credential={}&X-Amz-Date={time}\
             &X-Amz-Expires={expires}&X-Amz-SignedHeaders={}",
            encode(&format!("{}/{scope}", self.access_key), false),
            encode(&signed_headers, false),
        );
        let request = format!(
            "{method}\n{path}\n{query}\n{canonical_headers}\n{signed_headers}\nUNSIGNED-PAYLOAD"
        );
        let text = format!(
            "AWS4-HMAC-SHA256\n{time}\n{scope}\n{}",
            hex(&Sha256::digest(request))
        );
        let mut signing_key = format!("AWS4{}", self.secret_key).into_bytes();
        for part in [date, &self.region, "s3", "aws4_request"] {
            signing_key = hmac(&signing_key, part);
        }
        let signature = hex(&hmac(&signing_key, &text));
        Ok(format!(
            "{scheme}://{host}{path}?{query}&X-Amz-Signature={signature}"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bucket(endpoint: &str, addressing: Addressing) -> Bucket {
        Bucket {
            endpoint: endpoint.to_string(),
            region: "us-east-1".to_string(),
            name: "examplebucket".to_string(),
            access_key: "AKIAIOSFODNN7EXAMPLE".to_string(),
            secret_key: "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY".to_string(),
            addressing,
        }
    }

    #[test]
    fn example_from_the_aws_documentation() {
        let url = bucket("https://s3.amazonaws.com", Addressing::Subdomain)
            .presign("GET", "test.txt", &[], 1_369_353_600, 86400)
            .unwrap();
        assert_eq!(
            url,
            "https://examplebucket.s3.amazonaws.com/test.txt?X-Amz-Algorithm=AWS4-HMAC-SHA256\
             &X-Amz-Credential=AKIAIOSFODNN7EXAMPLE%2F20130524%2Fus-east-1%2Fs3%2Faws4_request\
             &X-Amz-Date=20130524T000000Z&X-Amz-Expires=86400&X-Amz-SignedHeaders=host\
             &X-Amz-Signature=aeeed9bbccd4d02ee5c0109b86d86835f995330da4c265957d157751f604d404"
        );
    }

    #[test]
    fn addresses() {
        let start = |endpoint: &str, addressing| {
            let url = bucket(endpoint, addressing).presign("PUT", "a/b c.png", &[], 0, 1);
            url.unwrap().split('?').next().unwrap().to_string()
        };
        assert_eq!(
            start("http://nas.lan:9000/", Addressing::Path),
            "http://nas.lan:9000/examplebucket/a/b%20c.png"
        );
        assert_eq!(
            start("https://x.example:443/storage/v1/s3", Addressing::Path),
            "https://x.example/storage/v1/s3/examplebucket/a/b%20c.png"
        );
        assert_eq!(
            start("https://oss.example", Addressing::Subdomain),
            "https://examplebucket.oss.example/a/b%20c.png"
        );
    }

    #[test]
    fn timestamps() {
        assert_eq!(timestamp(0), "19700101T000000Z");
        assert_eq!(timestamp(951_782_400), "20000229T000000Z");
        assert_eq!(timestamp(1_798_761_599), "20261231T235959Z");
    }
}
