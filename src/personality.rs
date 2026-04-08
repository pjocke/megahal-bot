use std::fs;
use std::io::{BufWriter, BufReader};
use std::path::Path;

use crate::brain::Model;
use crate::words;

/// Train a model from a text file (one sentence per line, lines starting with # are skipped).
pub fn train_from_file(model: &mut Model, path: &Path) {
    let content = match fs::read_to_string(path) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("Unable to read training file {:?}: {}", path, e);
            return;
        }
    };

    let lines: Vec<&str> = content.lines().collect();
    let total = lines.len();
    tracing::info!("Training from {} ({} lines)", path.display(), total);

    for (i, line) in lines.iter().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let upper = words::upper(line);
        let word_list = words::make_words(&upper);
        if !word_list.is_empty() {
            model.learn(&word_list);
        }
        if (i + 1) % 1000 == 0 {
            tracing::info!("  {}/{} lines", i + 1, total);
        }
    }
    tracing::info!("Training complete. Dictionary size: {} words", model.dictionary.entries.len());
}

/// Save the model's brain to a binary file.
pub fn save_brain(model: &Model, path: &Path) -> std::io::Result<()> {
    let file = fs::File::create(path)?;
    let mut writer = BufWriter::new(file);
    model.save(&mut writer)?;
    tracing::info!("Brain saved to {}", path.display());
    Ok(())
}

/// Load a brain from a binary file.
pub fn load_brain(path: &Path) -> std::io::Result<Model> {
    let file = fs::File::open(path)?;
    let mut reader = BufReader::new(file);
    let model = Model::load(&mut reader)?;
    tracing::info!(
        "Brain loaded from {} (dictionary: {} words)",
        path.display(),
        model.dictionary.entries.len()
    );
    Ok(model)
}

/// Initialize the model: try to load a brain file, fall back to training from .trn file.
/// Set MEGAHAL_FORCE_TRAIN=1 to ignore existing brain and retrain.
pub fn initialize(data_dir: &Path, brain_path: &Path, order: u8) -> Model {
    let force_train = std::env::var("MEGAHAL_FORCE_TRAIN").unwrap_or_default() == "1";

    // Try loading existing brain (unless force retrain)
    let mut model = if !force_train && brain_path.exists() {
        match load_brain(brain_path) {
            Ok(model) => {
                tracing::info!("Using existing brain. Set MEGAHAL_FORCE_TRAIN=1 to retrain.");
                model
            }
            Err(e) => {
                tracing::warn!("Failed to load brain: {}, will train from scratch", e);
                train_new_model(data_dir, order)
            }
        }
    } else {
        if force_train {
            tracing::info!("Force retrain requested, ignoring existing brain.");
        }
        train_new_model(data_dir, order)
    };

    // Supplementary training: append additional data to an existing brain
    // Set MEGAHAL_EXTRA_TRN to a comma-separated list of filenames in data_dir
    if let Ok(extra) = std::env::var("MEGAHAL_EXTRA_TRN") {
        for filename in extra.split(',') {
            let filename = filename.trim();
            if filename.is_empty() {
                continue;
            }
            let path = data_dir.join(filename);
            if path.exists() {
                tracing::info!("Supplementary training from {}", path.display());
                train_from_file(&mut model, &path);
            } else {
                tracing::warn!("Extra training file not found: {:?}", path);
            }
        }
    }

    model
}

fn train_new_model(data_dir: &Path, order: u8) -> Model {
    let mut model = Model::new(order);
    let trn_file = std::env::var("MEGAHAL_TRN").unwrap_or_else(|_| "megahal.trn".to_string());
    let trn_path = data_dir.join(trn_file);
    if trn_path.exists() {
        train_from_file(&mut model, &trn_path);
    } else {
        tracing::warn!("No training file found at {:?}", trn_path);
    }
    model
}
