// SPDX-License-Identifier: GPL-3.0-only

use futures::{AsyncReadExt, FutureExt, channel::oneshot, future::BoxFuture};
use gpui::http_client::{self, AsyncBody, HttpClient, Url};
use std::sync::Arc;
use std::time::Duration;
use tokio::runtime::Runtime;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

pub struct BaryonGpuiHttpClient {
    client: reqwest::Client,
    runtime: Arc<Runtime>,
    user_agent: http_client::http::HeaderValue,
}

impl BaryonGpuiHttpClient {
    pub fn new(runtime: Arc<Runtime>) -> Result<Self, reqwest::Error> {
        let user_agent = http_client::http::HeaderValue::from_static("baryon");
        let client = reqwest::Client::builder()
            .user_agent("baryon")
            .connect_timeout(Duration::from_secs(9))
            .build()?;
        Ok(Self {
            client,
            runtime,
            user_agent,
        })
    }
}

impl HttpClient for BaryonGpuiHttpClient {
    fn user_agent(&self) -> Option<&http_client::http::HeaderValue> {
        Some(&self.user_agent)
    }

    fn send(
        &self,
        request: http_client::Request<AsyncBody>,
    ) -> BoxFuture<'static, http_client::Result<http_client::Response<AsyncBody>>> {
        let client = self.client.clone();
        let runtime = self.runtime.clone();

        async move {
            let (sender, receiver) = oneshot::channel();
            runtime.spawn(async move {
                let result = send_reqwest_request(client, request).await;
                let _ = sender.send(result);
            });
            receiver
                .await
                .map_err(|err| http_client::anyhow!("GPUI HTTP task was cancelled: {err}"))?
        }
        .boxed()
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }
}

async fn send_reqwest_request(
    client: reqwest::Client,
    request: http_client::Request<AsyncBody>,
) -> http_client::Result<http_client::Response<AsyncBody>> {
    let (parts, mut body) = request.into_parts();
    let mut body_bytes = Vec::new();
    body.read_to_end(&mut body_bytes).await?;

    let method = reqwest::Method::from_bytes(parts.method.as_str().as_bytes())?;
    let mut builder = client.request(method, parts.uri.to_string());
    for (name, value) in &parts.headers {
        builder = builder.header(name.as_str(), value.as_bytes());
    }
    if !body_bytes.is_empty() {
        builder = builder.body(body_bytes);
    }

    let response = builder.send().await?;
    let response_url = response.url().clone();
    let original_status = response.status();
    let response_headers = response.headers().clone();
    let body = response.bytes().await?.to_vec();
    let status = normalize_google_favicon_status(&response_url, original_status, &body);
    if status != original_status {
        tracing::debug!(
            url = %response_url,
            "accepting Google favicon fallback image returned with HTTP 404"
        );
    }

    let mut response_builder = http_client::Response::builder().status(status.as_u16());
    for (name, value) in &response_headers {
        if let Ok(value) = http_client::http::HeaderValue::from_bytes(value.as_bytes()) {
            response_builder = response_builder.header(name.as_str(), value);
        }
    }
    Ok(response_builder.body(AsyncBody::from(body))?)
}

fn normalize_google_favicon_status(
    url: &reqwest::Url,
    status: reqwest::StatusCode,
    body: &[u8],
) -> reqwest::StatusCode {
    let is_google_favicon = url.scheme() == "https"
        && url.host_str() == Some("t0.gstatic.com")
        && url.path() == "/faviconV2";

    if status == reqwest::StatusCode::NOT_FOUND
        && is_google_favicon
        && body.starts_with(PNG_SIGNATURE)
    {
        reqwest::StatusCode::OK
    } else {
        status
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_body() -> Vec<u8> {
        let mut body = PNG_SIGNATURE.to_vec();
        body.extend_from_slice(b"test image payload");
        body
    }

    #[test]
    fn client_exposes_baryon_user_agent() {
        let runtime = Arc::new(Runtime::new().expect("runtime should build"));
        let client = BaryonGpuiHttpClient::new(runtime).expect("client should build");
        assert_eq!(client.user_agent().unwrap().to_str().unwrap(), "baryon");
        assert!(client.proxy().is_none());
    }

    #[test]
    fn accepts_png_fallback_from_google_favicon_endpoint() {
        let url = reqwest::Url::parse(
            "https://t0.gstatic.com/faviconV2?client=SOCIAL&url=https://bybit.com&size=256",
        )
        .unwrap();

        assert_eq!(
            normalize_google_favicon_status(&url, reqwest::StatusCode::NOT_FOUND, &png_body(),),
            reqwest::StatusCode::OK
        );
    }

    #[test]
    fn preserves_real_favicon_errors() {
        let google_url = reqwest::Url::parse(
            "https://t0.gstatic.com/faviconV2?client=SOCIAL&url=https://bybit.com&size=256",
        )
        .unwrap();
        let unrelated_url = reqwest::Url::parse("https://example.com/faviconV2").unwrap();

        assert_eq!(
            normalize_google_favicon_status(
                &google_url,
                reqwest::StatusCode::NOT_FOUND,
                b"not an image",
            ),
            reqwest::StatusCode::NOT_FOUND
        );
        assert_eq!(
            normalize_google_favicon_status(
                &unrelated_url,
                reqwest::StatusCode::NOT_FOUND,
                &png_body(),
            ),
            reqwest::StatusCode::NOT_FOUND
        );
        assert_eq!(
            normalize_google_favicon_status(
                &google_url,
                reqwest::StatusCode::INTERNAL_SERVER_ERROR,
                &png_body(),
            ),
            reqwest::StatusCode::INTERNAL_SERVER_ERROR
        );
    }
}
