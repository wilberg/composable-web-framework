mod body;
mod extract;
mod handler;
mod request;
mod response;
mod server;

use std::{fmt::Display, time::Duration};

use handler::Handler;
use http::StatusCode;
use request::Request;
use response::Response;
use serde::Serialize;
use server::Server;
use tokio::{net::TcpListener, time::sleep};

use crate::{body::Json, response::IntoResponse};

#[tokio::main]
async fn main() {
    let listener = {
        let mut port = 8080;

        loop {
            let address = format!("0.0.0.0:{port}");
            match TcpListener::bind(&address).await {
                Ok(listener) => break listener,
                Err(_) => {
                    sleep(Duration::from_secs(1)).await;
                    port += 1;
                }
            }
        }
    };

    if let Ok(address) = listener.local_addr() {
        println!("Listening on {}", address);
    }

    Server::new()
        .handler(auth_handler)
        .handler(http_handler)
        .listen(listener)
        .await;
}

#[derive(Serialize)]
pub struct Payload {
    message: String,
}

impl Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            HttpError::NotFound(message) => write!(f, "Not Found: {message}"),
            HttpError::Unauthorized(message) => write!(f, "Unauthorized: {message}"),
        }
    }
}

pub enum HttpError {
    NotFound(String),
    Unauthorized(String),
}

impl HttpError {
    pub fn status(&self) -> StatusCode {
        match self {
            HttpError::NotFound(_) => StatusCode::NOT_FOUND,
            HttpError::Unauthorized(_) => StatusCode::UNAUTHORIZED,
        }
    }
}

impl Into<Response> for HttpError {
    fn into(self) -> Response {
        let mut response = Json(Payload {
            message: self.to_string(),
        })
        .into_response();

        *response.status_mut() = self.status();

        response
    }
}

fn auth_handler(request: Request) -> Result<Request, HttpError> {
    Err(HttpError::Unauthorized(format!("Access is not permitted")))
}

fn http_handler(request: Request) -> Result<Response, HttpError> {
    Ok(Json(Payload {
        message: "Hello, world!".to_string(),
    })
    .into_response())
}
