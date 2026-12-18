#[tokio::main]
async fn main() {
    if let Err(error) = vxp_server::run_from_env().await {
        eprintln!("VXP server: {error}");
        std::process::exit(1);
    }
}
