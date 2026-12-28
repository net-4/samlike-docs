mod book;
mod docs;
mod files;
mod highlight;
mod layout;
mod routes;

use std::error::Error;
use std::sync::Arc;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let docs = Arc::new(docs::Docs::load()?);
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());

    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("samlike docs → http://{addr}");
    axum::serve(listener, routes::router(docs, files::resolve_repo_root())).await?;
    Ok(())
}
