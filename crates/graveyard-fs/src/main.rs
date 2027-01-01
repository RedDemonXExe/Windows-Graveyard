use clap::Parser;
use serde::Serialize;
use std::collections::HashMap;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process;
use walkdir::{DirEntry, WalkDir};

#[derive(Parser)]
#[command(
    name = "graveyard-fs",
    about = "Inspect a folder without opening Explorer"
)]
struct Args {
    #[arg(long, value_name = "DIR", required = true)]
    path: PathBuf,

    #[arg(long)]
    json: bool,

    #[arg(long, default_value_t = 6)]
    max_depth: usize,

    #[arg(long, default_value_t = 50_000)]
    max_entries: usize,
}

#[derive(Serialize)]
struct FileSummary {
    name: String,
    path: String,
    bytes: u64,
}

#[derive(Serialize)]
struct ExtensionSummary {
    ext: String,
    count: usize,
    bytes: u64,
}

#[derive(Serialize)]
struct ChildDirectory {
    name: String,
    path: String,
}

#[derive(Serialize)]
struct ScanReport {
    path: String,
    total_bytes: u64,
    file_count: u64,
    dir_count: u64,
    truncated: bool,
    errors_skipped: u64,
    top_files: Vec<FileSummary>,
    extensions: Vec<ExtensionSummary>,
    child_dirs: Vec<ChildDirectory>,
}

fn entry_name(entry: &DirEntry) -> String {
    entry
        .file_name()
        .to_str()
        .map(str::to_owned)
        .unwrap_or_else(|| entry.file_name().to_string_lossy().into_owned())
}

fn extension_name(path: &Path) -> String {
    path.extension()
        .and_then(|ext| ext.to_str())
        .filter(|ext| !ext.is_empty())
        .map(|ext| format!(".{ext}").to_ascii_lowercase())
        .unwrap_or_else(|| "(none)".to_owned())
}

fn scan(args: &Args) -> Result<ScanReport, Box<dyn Error>> {
    let metadata = fs::metadata(&args.path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("cannot inspect '{}': {error}", args.path.display()),
        )
    })?;
    if !metadata.is_dir() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("'{}' is not a directory", args.path.display()),
        )
        .into());
    }

    let mut total_bytes = 0_u64;
    let mut file_count = 0_u64;
    let mut dir_count = 0_u64;
    let mut errors_skipped = 0_u64;
    let mut truncated = false;
    let mut top_files: Vec<(u64, String, String)> = Vec::new();
    let mut extensions: HashMap<String, (usize, u64)> = HashMap::new();
    let mut child_dirs = Vec::new();
    let mut entries_seen = 0_usize;

    let mut walker = WalkDir::new(&args.path)
        .max_depth(args.max_depth)
        .follow_links(false)
        .into_iter();

    while let Some(next) = walker.next() {
        entries_seen = entries_seen.saturating_add(1);
        if entries_seen > args.max_entries {
            truncated = true;
            break;
        }

        let entry = match next {
            Ok(entry) => entry,
            Err(_) => {
                errors_skipped = errors_skipped.saturating_add(1);
                continue;
            }
        };

        if entry.depth() == 0 || entry.file_type().is_symlink() {
            continue;
        }
        if entry.file_type().is_dir() {
            dir_count = dir_count.saturating_add(1);
            if entry.depth() == 1 {
                child_dirs.push(ChildDirectory {
                    name: entry_name(&entry),
                    path: entry.path().to_string_lossy().into_owned(),
                });
            }
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }

        let size = match entry.metadata() {
            Ok(metadata) => metadata.len(),
            Err(_) => {
                errors_skipped = errors_skipped.saturating_add(1);
                continue;
            }
        };

        file_count = file_count.saturating_add(1);
        total_bytes = total_bytes.saturating_add(size);
        top_files.push((
            size,
            entry_name(&entry),
            entry.path().to_string_lossy().into_owned(),
        ));

        let ext = extension_name(entry.path());
        let summary = extensions.entry(ext).or_insert((0, 0));
        summary.0 = summary.0.saturating_add(1);
        summary.1 = summary.1.saturating_add(size);
    }

    top_files.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| left.1.cmp(&right.1)));
    top_files.truncate(5);
    let top_files = top_files
        .into_iter()
        .map(|(bytes, name, path)| FileSummary { name, path, bytes })
        .collect();

    let mut extensions: Vec<ExtensionSummary> = extensions
        .into_iter()
        .map(|(ext, (count, bytes))| ExtensionSummary { ext, count, bytes })
        .collect();
    extensions.sort_by(|left, right| {
        right
            .bytes
            .cmp(&left.bytes)
            .then_with(|| left.ext.cmp(&right.ext))
    });
    extensions.truncate(10);
    child_dirs.sort_by(|left, right| left.name.cmp(&right.name));
    child_dirs.truncate(100);

    Ok(ScanReport {
        path: args.path.to_string_lossy().into_owned(),
        total_bytes,
        file_count,
        dir_count,
        truncated,
        errors_skipped,
        top_files,
        extensions,
        child_dirs,
    })
}

fn print_human(report: &ScanReport) {
    println!("Path: {}", report.path);
    println!("Total bytes: {}", report.total_bytes);
    println!("Files: {}", report.file_count);
    println!("Directories: {}", report.dir_count);
    println!("Truncated: {}", report.truncated);
    println!("Errors skipped: {}", report.errors_skipped);
    println!("Top files:");
    for file in &report.top_files {
        println!("  {} bytes  {}", file.bytes, file.path);
    }
    println!("Extensions:");
    for extension in &report.extensions {
        println!(
            "  {}  {} files  {} bytes",
            extension.ext, extension.count, extension.bytes
        );
    }
    println!("Child directories:");
    for directory in &report.child_dirs {
        println!("  {}", directory.path);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = Args::parse();
    let report = scan(&args)?;
    if args.json {
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        print_human(&report);
    }
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("graveyard-fs: {error}");
        process::exit(1);
    }
}
