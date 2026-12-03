# S3 Storage

A [RustPress](https://github.com/goagain/rustpress) plugin that stores images and other uploads in Amazon S3 or a compatible service, such as Cloudflare R2, SeaweedFS or Garage. Visitors read them from your CDN or from the bucket.

Your entries always contain `/uploads/<name>`, which redirects to the file. You can therefore move files or change the CDN without editing entries.

## Set up the bucket

1. Create a bucket whose files everyone can read, directly or through a CDN. The public address must use HTTPS.
2. Create an access key that can only write and delete its files. On AWS, this policy is enough:

   ```json
   {
     "Version": "2012-10-17",
     "Statement": [
       { "Effect": "Allow", "Action": ["s3:PutObject", "s3:DeleteObject"], "Resource": "arn:aws:s3:::my-bucket/uploads/*" }
     ]
   }
   ```

3. Let the browser send files to the bucket from your site. These are the CORS rules for S3 and R2:

   ```json
   [
     {
       "AllowedOrigins": ["https://example.com"],
       "AllowedMethods": ["PUT"],
       "AllowedHeaders": ["content-type", "cache-control"],
       "MaxAgeSeconds": 3600
     }
   ]
   ```

   Without them, files up to 50 MB still work, because they are sent through your server. Larger files are refused.

## Set up the plugin

1. Install it under **Admin > Marketplace**. Enable it under **Admin > Plugins**, then open its **Settings**.
2. Fill in the endpoint, the bucket, the key and the public address. With Amazon S3, the region is the one of the bucket. R2 uses `auto`.
3. Under **Admin > Media**, choose **Test the connection**. This stores a small image as `rustpress-test.png` and reads it from the public address.
4. Choose **Move files to the external storage** for the files that you uploaded before. Copies stay on your server.

| Service | Endpoint | Public address |
|---|---|---|
| Amazon S3 | `https://s3.us-east-1.amazonaws.com` | `https://my-bucket.s3.us-east-1.amazonaws.com`, or CloudFront |
| Cloudflare R2 | `https://<account>.r2.cloudflarestorage.com` | The custom domain of the bucket |
| Your own server | `https://s3.example.com` | `https://s3.example.com/my-bucket` |

If the service is behind a proxy such as Cloudflare, its limit for the size of a request also applies to uploads.

## Change the CDN

Change the public address in the settings, then choose **Use the new public address** under **Admin > Media**. A file keeps its old address if it cannot be read from the new one.

Files that are already stored stay reachable when the plugin is disabled. New files are then stored on your server.

## Delete files

Delete files under **Admin > Media**. This removes the file from the bucket and the copy on your server. Clear the cache of your CDN if a deleted file must disappear immediately.

If the key must not delete files, leave out `s3:DeleteObject`. The admin panel then shows that the storage refused.

## What the plugin can do

It only creates signed addresses. Those for uploads are valid for one hour, and those for deleting a file for five minutes. It has no network access and never sees the files. The server accepts only addresses on the servers in the settings, and uses a file only after it was found at its public address. The secret key cannot be read again after you saved it.

## Build

```bash
cargo install --git https://github.com/goagain/rustpress cargo-rustpress
rustup target add wasm32-wasip2
cargo rustpress plugin pack --release
```

Then upload `s3.rpk` under **Admin > Plugins**. The plugin needs RustPress with plugin API 1.2.
