mod brain;
mod keywords;
mod personality;
mod slack;
mod words;

use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::RwLock;

fn env_or(key: &str, default: &str) -> String {
    std::env::var(key).unwrap_or_else(|_| default.to_string())
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let data_dir = PathBuf::from(env_or("MEGAHAL_TRAIN", "./data"));
    let brain_path = PathBuf::from(env_or("MEGAHAL_BRAIN", "./megahal.brn"));
    let order: u8 = env_or("MEGAHAL_ORDER", "5").parse().unwrap_or(5);
    let save_interval: u64 = env_or("MEGAHAL_SAVE_INTERVAL", "300")
        .parse()
        .unwrap_or(300);

    let app_token = std::env::var("SLACK_APP_TOKEN").unwrap_or_default();
    let bot_token = std::env::var("SLACK_BOT_TOKEN").unwrap_or_default();

    // Initialize brain
    tracing::info!("Initializing MegaHAL (order={})...", order);
    let model = personality::initialize(&data_dir, &brain_path, order);
    let model = Arc::new(RwLock::new(model));

    if app_token.is_empty() || bot_token.is_empty() {
        tracing::warn!("SLACK_APP_TOKEN and/or SLACK_BOT_TOKEN not set. Running in CLI mode.");
        run_cli(model).await;
        return;
    }

    // Periodic brain save task
    let save_model = Arc::clone(&model);
    let save_path = brain_path.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(save_interval));
        loop {
            interval.tick().await;
            let m = save_model.read().await;
            if let Err(e) = personality::save_brain(&*m, &save_path) {
                tracing::error!("Auto-save failed: {}", e);
            }
        }
    });

    // Handle SIGTERM/SIGINT for graceful shutdown
    let shutdown_model = Arc::clone(&model);
    let shutdown_path = brain_path.clone();
    tokio::spawn(async move {
        tokio::signal::ctrl_c().await.ok();
        tracing::info!("Shutting down, saving brain...");
        let m = shutdown_model.read().await;
        let _ = personality::save_brain(&*m, &shutdown_path);
        std::process::exit(0);
    });

    // Start Slack bot
    let mut bot = slack::SlackBot::new(app_token, bot_token, Arc::clone(&model));
    if let Err(e) = bot.run().await {
        tracing::error!("Slack bot error: {}", e);
    }
}

/// Interactive CLI mode for testing without Slack.
async fn run_cli(model: Arc<RwLock<brain::Model>>) {
    use std::io::{self, BufRead, Write};

    let aux = keywords::aux_words();

    // Generate a greeting
    {
        let mut m = model.write().await;
        let greeting_words: Vec<String> = keywords::GREETINGS
            .iter()
            .map(|s| s.to_string())
            .collect();
        let kw = keywords::make_keywords(&m, &greeting_words);
        let reply = m.generate_reply(&greeting_words, &kw, &aux);
        let reply = words::capitalize(&reply);
        println!("MegaHAL: {}", reply);
    }

    let stdin = io::stdin();
    loop {
        print!("You: ");
        io::stdout().flush().ok();

        let mut line = String::new();
        if stdin.lock().read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        if line.eq_ignore_ascii_case("#quit") {
            break;
        }

        let upper = words::upper(line);
        let word_list = words::make_words(&upper);

        let mut m = model.write().await;
        let kw = keywords::make_keywords(&m, &word_list);
        let reply = m.generate_reply(&word_list, &kw, &aux);
        let reply = words::capitalize(&reply);
        println!("MegaHAL: {}", reply);

        // Learn after replying
        m.learn(&word_list);
    }

    // Save brain on exit
    let brain_path = PathBuf::from(env_or("MEGAHAL_BRAIN", "./megahal.brn"));
    let m = model.read().await;
    let _ = personality::save_brain(&*m, &brain_path);
}
