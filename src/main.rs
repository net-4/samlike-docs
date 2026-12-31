mod admin;
mod blog;
mod book;
mod docs;
mod files;
mod git;
mod highlight;
mod layout;
mod routes;

use blog::Blog;
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

/// Longest that starting up may wait for the blog's posts.
const BLOG_WAIT: Duration = Duration::from_secs(10);
const BLOG_RETRY: Duration = Duration::from_secs(30);

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    let docs = docs::Docs::load()?;
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let host = std::env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());

    let blog = Arc::new(Blog::from_env());
    load_posts(&blog).await;
    let login = admin::Login::from_env();
    if login.is_none() {
        println!(
            "blog editor is off: it needs an ADMIN_PASSWORD of at least {} characters",
            admin::MIN_PASSWORD_LENGTH
        );
    }
    let state = Arc::new(routes::ServerState {
        docs,
        repo_root: files::resolve_repo_root(),
        blog,
        login,
    });

    let addr = format!("{host}:{port}");
    let listener = tokio::net::TcpListener::bind(&addr).await?;
    println!("samlike docs → http://{addr}");
    axum::serve(listener, routes::router(state)).await?;
    Ok(())
}

/// Loads the blog's posts. If that fails or takes too long, the site starts
/// without them and keeps trying in the background.
async fn load_posts(blog: &Arc<Blog>) {
    let first = blog.clone();
    let first = tokio::task::spawn_blocking(move || sync(&first));
    if let Ok(Ok(true)) = tokio::time::timeout(BLOG_WAIT, first).await {
        return;
    }
    let blog = blog.clone();
    std::thread::spawn(move || loop {
        std::thread::sleep(BLOG_RETRY);
        if sync(&blog) {
            break;
        }
    });
}

fn sync(blog: &Blog) -> bool {
    match blog.sync() {
        Ok(()) => true,
        Err(error) => {
            eprintln!("blog: {error}");
            false
        }
    }
}
