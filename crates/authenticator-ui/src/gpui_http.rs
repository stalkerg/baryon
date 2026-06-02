// SPDX-License-Identifier: GPL-3.0-only

use futures::{AsyncReadExt, FutureExt, future::BoxFuture};
use gpui::http_client::{self, AsyncBody, HttpClient, Url};
use std::any::type_name;
use std::time::Duration;

pub struct BaryonGpuiHttpClient {
    client: reqwest::Client,
    user_agent: http_client::http::HeaderValue,
}

impl BaryonGpuiHttpClient {
    pub fn new() -> Result<Self, reqwest::Error> {
        let user_agent = http_client::http::HeaderValue::from_static("baryon");
        let client = reqwest::Client::builder()
            .user_agent("baryon")
            .connect_timeout(Duration::from_secs(9))
            .build()?;
        Ok(Self { client, user_agent })
    }
}

impl HttpClient for BaryonGpuiHttpClient {
    fn type_name(&self) -> &'static str {
        type_name::<Self>()
    }

    fn user_agent(&self) -> Option<&http_client::http::HeaderValue> {
        Some(&self.user_agent)
    }

    fn send(
        &self,
        request: http_client::Request<AsyncBody>,
    ) -> BoxFuture<'static, http_client::Result<http_client::Response<AsyncBody>>> {
        let client = self.client.clone();

        async move {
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
            let mut response_builder =
                http_client::Response::builder().status(response.status().as_u16());
            for (name, value) in response.headers() {
                if let Ok(value) = http_client::http::HeaderValue::from_bytes(value.as_bytes()) {
                    response_builder = response_builder.header(name.as_str(), value);
                }
            }
            let body = response.bytes().await?.to_vec();
            Ok(response_builder.body(AsyncBody::from(body))?)
        }
        .boxed()
    }

    fn proxy(&self) -> Option<&Url> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_exposes_baryon_user_agent() {
        let client = BaryonGpuiHttpClient::new().expect("client should build");
        assert_eq!(client.user_agent().unwrap().to_str().unwrap(), "baryon");
        assert!(client.proxy().is_none());
    }
}
