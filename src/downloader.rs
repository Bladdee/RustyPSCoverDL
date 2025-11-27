use anyhow::{Context, Result};
use indicatif::{ProgressBar, ProgressStyle};
use rayon::prelude::*;
use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

const PS1_COVERS_URL_DEFAULT: &str =
    "https://raw.githubusercontent.com/xlenore/psx-covers/main/covers/default";
const PS1_COVERS_URL_3D: &str =
    "https://raw.githubusercontent.com/xlenore/psx-covers/main/covers/3d";
const PS2_COVERS_URL_DEFAULT: &str =
    "https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers/default";
const PS2_COVERS_URL_3D: &str =
    "https://raw.githubusercontent.com/xlenore/ps2-covers/main/covers/3d";

pub enum Emulator {
    DuckStation,
    PCSX2,
}

impl Emulator {
    pub fn from_str(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "duckstation" => Some(Self::DuckStation),
            "pcsx2" => Some(Self::PCSX2),
            _ => None,
        }
    }
}

pub struct CoverDownloader {
    cover_dir: PathBuf,
    gamelist_path: PathBuf,
    cover_type: i32,
    use_ssl: bool,
    emulator: Emulator,
}

impl CoverDownloader {
    pub fn new(
        cover_dir: impl AsRef<Path>,
        gamelist_path: impl AsRef<Path>,
        cover_type: i32,
        use_ssl: bool,
        emulator: Emulator,
    ) -> Self {
        Self {
            cover_dir: cover_dir.as_ref().to_path_buf(),
            gamelist_path: gamelist_path.as_ref().to_path_buf(),
            cover_type,
            use_ssl,
            emulator,
        }
    }

    pub fn download(&self) -> Result<()> {
        println!("[DOWNLOADER] Starting download process");
        println!("[DOWNLOADER] Cover dir: {}", self.cover_dir.display());
        println!("[DOWNLOADER] Gamelist: {}", self.gamelist_path.display());
        
        // Create cover directory if it doesn't exist
        fs::create_dir_all(&self.cover_dir)?;
        println!("[DOWNLOADER] Cover directory created/verified");

        // Get existing covers
        let existing_covers = self.get_existing_covers()?;
        println!("[DOWNLOADER] Found {} existing covers", existing_covers.len());
        
        // Get name list
        let name_list = self.get_name_list()?;
        println!("[DOWNLOADER] Loaded {} game names", name_list.len());
        
        // Get serial list
        let serial_list = self.get_serial_list(&existing_covers)?;

        if serial_list.is_empty() {
            println!("[LOG]: All covers have already been downloaded");
            return Ok(());
        }

        println!("[DOWNLOADER] {} covers to download", serial_list.len());

        // Determine cover URL
        let base_url = match (&self.emulator, self.cover_type) {
            (Emulator::DuckStation, 0) => PS1_COVERS_URL_DEFAULT,
            (Emulator::DuckStation, 1) => PS1_COVERS_URL_3D,
            (Emulator::PCSX2, 0) => PS2_COVERS_URL_DEFAULT,
            (Emulator::PCSX2, 1) => PS2_COVERS_URL_3D,
            _ => PS2_COVERS_URL_DEFAULT,
        };

        let extension = if self.cover_type == 1 { "png" } else { "jpg" };
        println!("[DOWNLOADER] Using base URL: {}", base_url);

        // Build cover URLs
        let cover_urls: Vec<_> = serial_list
            .iter()
            .map(|serial| format!("{}/{}.{}", base_url, serial, extension))
            .collect();

        // Setup progress bar
        let pb = ProgressBar::new(cover_urls.len() as u64);
        pb.set_style(
            ProgressStyle::default_bar()
                .template("[{bar:40}] {pos}/{len}")
                .unwrap()
                .progress_chars("=> "),
        );

        // Download covers in parallel
        let results: Vec<_> = cover_urls
            .par_iter()
            .map(|url| {
                let serial = self.extract_serial(url);
                let cover_path = self.cover_dir.join(
                    url.split('/').last().unwrap_or("cover.jpg")
                );
                let success = self.download_cover(url, &cover_path);
                pb.inc(1);
                
                let game_name = name_list.get(&serial)
                    .map(|s| s.as_str())
                    .unwrap_or("Unknown");
                
                (serial, game_name.to_string(), success)
            })
            .collect();

        pb.finish();

        // Print results
        let mut success_count = 0;
        let mut fail_count = 0;
        for (serial, name, success) in results {
            if success {
                println!("[✓] {} | {}", serial, name);
                success_count += 1;
            } else {
                println!("[✗] {} | {} - Not found", serial, name);
                fail_count += 1;
            }
        }

        println!("\n[SUMMARY] Downloaded: {}, Failed: {}", success_count, fail_count);

        Ok(())
    }

    fn get_existing_covers(&self) -> Result<HashSet<String>> {
        let mut covers = HashSet::new();
        
        if self.cover_dir.exists() {
            for entry in fs::read_dir(&self.cover_dir)? {
                let entry = entry?;
                let path = entry.path();
                
                if let Some(ext) = path.extension() {
                    if ext == "jpg" || ext == "png" {
                        if let Some(stem) = path.file_stem() {
                            covers.insert(stem.to_string_lossy().to_string());
                        }
                    }
                }
            }
        }
        
        Ok(covers)
    }

    fn get_serial_list(&self, existing_covers: &HashSet<String>) -> Result<Vec<String>> {
        println!("[DOWNLOADER] Reading gamelist from: {}", self.gamelist_path.display());
        
        if !self.gamelist_path.exists() {
            eprintln!("[ERROR] Gamelist file does not exist: {}", self.gamelist_path.display());
            return Err(anyhow::anyhow!("Gamelist file not found: {}", self.gamelist_path.display()));
        }

        // Read as bytes and convert to string, replacing invalid UTF-8
        let bytes = fs::read(&self.gamelist_path)
            .context("Failed to read gamelist.cache file")?;
        
        // Convert bytes to string, replacing invalid UTF-8 sequences
        let content = String::from_utf8_lossy(&bytes);

        println!("[DOWNLOADER] Gamelist file size: {} bytes", bytes.len());

        let re = Regex::new(r"(\w{4}-\d{5})").unwrap();
        let serials: HashSet<String> = re
            .find_iter(&content)
            .map(|m| m.as_str().to_string())
            .collect();

        println!("[LOG]: {} unique games found in cache", serials.len());
        
        if serials.is_empty() {
            eprintln!("[WARNING] No game serials found in gamelist.cache file");
            eprintln!("[WARNING] Make sure the file contains PS1/PS2 game serials in format: XXXX-12345");
            return Ok(Vec::new());
        }

        println!("[LOG]: Removing already downloaded covers from queue...");
        let filtered: Vec<String> = serials
            .into_iter()
            .filter(|s| !existing_covers.contains(s))
            .collect();
        
        println!("[LOG]: {} covers need to be downloaded", filtered.len());
        
        Ok(filtered)
    }

    fn get_name_list(&self) -> Result<HashMap<String, String>> {
        match self.emulator {
            Emulator::PCSX2 => self.load_pcsx2_names(),
            Emulator::DuckStation => self.load_duckstation_names(),
        }
    }

    fn load_pcsx2_names(&self) -> Result<HashMap<String, String>> {
        let gameindex_path = PathBuf::from("resources/GameIndex.yaml");
        
        if !gameindex_path.exists() {
            return Ok(HashMap::new());
        }

        let content = fs::read_to_string(gameindex_path)?;
        let data: HashMap<String, serde_yaml::Value> = serde_yaml::from_str(&content)?;
        
        let mut names = HashMap::new();
        for (key, value) in data {
            if let Some(name) = value.get("name").and_then(|v| v.as_str()) {
                names.insert(key, name.to_string());
            }
        }
        
        Ok(names)
    }

    fn load_duckstation_names(&self) -> Result<HashMap<String, String>> {
        let gamedb_path = PathBuf::from("resources/gamedb.json");
        
        if !gamedb_path.exists() {
            return Ok(HashMap::new());
        }

        let content = fs::read_to_string(gamedb_path)?;
        let data: Vec<serde_json::Value> = serde_json::from_str(&content)?;
        
        let mut names = HashMap::new();
        for item in data {
            if let (Some(serial), Some(name)) = (
                item.get("serial").and_then(|v| v.as_str()),
                item.get("name").and_then(|v| v.as_str()),
            ) {
                names.insert(serial.to_string(), name.to_string());
            }
        }
        
        Ok(names)
    }

    fn download_cover(&self, url: &str, path: &Path) -> bool {
        let url = if self.use_ssl {
            url.to_string()
        } else {
            url.replace("https://", "http://")
        };

        match reqwest::blocking::get(&url) {
            Ok(response) if response.status().is_success() => {
                if let Ok(bytes) = response.bytes() {
                    fs::write(path, bytes).is_ok()
                } else {
                    false
                }
            }
            _ => false,
        }
    }

    fn extract_serial(&self, url: &str) -> String {
        url.split('/')
            .last()
            .and_then(|s| s.split('.').next())
            .unwrap_or("")
            .to_string()
    }
}

pub fn download_covers(
    cover_dir: &str,
    gamelist_path: &str,
    cover_type: i32,
    use_ssl: bool,
    emulator_str: &str,
) -> Result<()> {
    let emulator = Emulator::from_str(emulator_str)
        .ok_or_else(|| anyhow::anyhow!("Invalid emulator: {}", emulator_str))?;

    let downloader = CoverDownloader::new(
        cover_dir,
        gamelist_path,
        cover_type,
        use_ssl,
        emulator,
    );

    downloader.download()
}