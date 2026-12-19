mod chess;
mod database;
mod web_server;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();
    web_server::run().await;
}
