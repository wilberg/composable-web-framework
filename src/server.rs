use std::{convert::Infallible, net::SocketAddr, pin::Pin, sync::Arc};

use client_ip::rightmost_x_forwarded_for;
use hyper::service::Service;
use hyper_util::{
    rt::{TokioExecutor, TokioIo},
    server::{conn::auto::Builder, graceful::GracefulShutdown},
};
use tokio::{net::TcpListener, signal, spawn};
use tracing::{error, info};

use crate::{
    extract::ClientIp,
    handler::{Chain, Handler, Single},
    request::Request,
    response::Response,
};

pub struct Server<H> {
    handler: H,
}

impl Server<()> {
    pub fn new() -> Self {
        Self { handler: () }
    }

    pub fn handler<H>(self, handler: H) -> Server<Single<H, Response>>
    where
        H: Handler<Request>,
    {
        Server {
            handler: Single::new(handler),
        }
    }
}

impl<H, E> Server<Single<H, E>> {
    pub fn handler<I, N>(self, handler: N) -> Server<Chain<(H, N), E>>
    where
        H: Handler<I>,
        N: Handler<H::Output>,
    {
        Server {
            handler: self.handler.then(handler),
        }
    }
}

impl<H, E> Server<Chain<H, E>> {
    pub fn handler<I, N>(self, handler: N) -> Server<Chain<(H, N), E>>
    where
        H: Handler<I>,
        N: Handler<H::Output>,
    {
        Server {
            handler: self.handler.then(handler),
        }
    }
}

impl<H> Server<H> {
    pub async fn listen(&self, listener: TcpListener)
    where
        H: Handler<Request, Output = Response> + Clone + Sync + Send + 'static,
        H::Error: Into<Response>,
    {
        let graceful = GracefulShutdown::new();
        let http = Builder::new(TokioExecutor::new());
        let handler = Arc::new(self.handler.clone());

        loop {
            tokio::select! {
                _ = signal::ctrl_c() => {
                    break;
                }
                Ok((stream, client)) = listener.accept() => {
                    let io = TokioIo::new(stream);
                    let connection = graceful.watch(http
                        .serve_connection_with_upgrades(io, HandlerService(handler.clone(), client))
                        .into_owned());

                    spawn(async move {
                        if let Err(err) = connection.await {
                            error!("Connection error: {:?}", err);
                        }
                    });
                }
            }
        }

        info!("Waiting for connections to complete...");
        graceful.shutdown().await;
        info!("All connections closed. Shutting down.");
    }
}

#[derive(Clone)]
pub struct HandlerService<H>(Arc<H>, SocketAddr)
where
    H: Handler<Request, Output = Response>,
    H::Error: Into<Response>;

impl<H> Service<Request> for HandlerService<H>
where
    H: Handler<Request, Output = Response> + Send + Sync + 'static,
    H::Error: Into<Response>,
{
    type Response = Response;
    type Error = Infallible;
    type Future =
        Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send + 'static>>;

    fn call(&self, mut req: Request) -> Self::Future {
        let ip = rightmost_x_forwarded_for(req.headers())
            .ok()
            .map(|addr| addr.to_string())
            .unwrap_or_else(|| self.1.to_string());

        req.extensions_mut().insert(ClientIp::from(ip));

        let response = match self.0.handle(req) {
            Ok(response) => Ok(response),
            Err(error) => Ok(error.into()),
        };

        Box::pin(async move { response })
    }
}
