use std::env;
use std::fs;
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::{self, Command};
use sysinfo::{ProcessesToUpdate, System};

#[cfg(target_os = "windows")]
const SHELL_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
#[cfg(target_os = "windows")]
const SHELL_VALUE: &str = "Shell";
const GRAVEYARD_PROCESSES: [&str; 3] = [
    "graveyard-shell.exe",
    "graveyard-term.exe",
    "graveyard-fs.exe",
];

#[cfg(target_os = "windows")]
fn read_shell() -> Result<Option<String>, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let key = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(SHELL_KEY)
        .map_err(|error| format!("Unable to open Winlogon registry key: {error}"))?;
    match key.get_value::<String, _>(SHELL_VALUE) {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("Unable to read Shell registry value: {error}")),
    }
}

#[cfg(not(target_os = "windows"))]
fn read_shell() -> Result<Option<String>, String> {
    Err("System5050 registry operations require Windows".to_owned())
}

#[cfg(target_os = "windows")]
fn set_shell(value: &str) -> Result<(), String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let (key, _) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(SHELL_KEY)
        .map_err(|error| format!("Unable to open Winlogon registry key: {error}"))?;
    key.set_value(SHELL_VALUE, &value)
        .map_err(|error| format!("Unable to set Shell registry value: {error}"))
}

#[cfg(not(target_os = "windows"))]
fn set_shell(_value: &str) -> Result<(), String> {
    Err("System5050 registry operations require Windows".to_owned())
}

fn process_running(system: &mut System, name: &str) -> bool {
    system.refresh_processes(ProcessesToUpdate::All, true);
    system
        .processes()
        .values()
        .any(|process| process.name().eq_ignore_ascii_case(name))
}

fn process_snapshot() -> System {
    let mut system = System::new_all();
    system.refresh_all();
    system
}

fn shell_status_text(system: &mut System) -> Result<String, String> {
    let shell = read_shell()?.unwrap_or_else(|| "<DEFAULT> (explorer.exe)".to_owned());
    let explorer = process_running(system, "explorer.exe");
    let graveyard = GRAVEYARD_PROCESSES
        .iter()
        .filter(|name| process_running(system, name))
        .copied()
        .collect::<Vec<_>>();
    Ok(format!(
        "HKCU\\Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon\\Shell: {shell}\nexplorer.exe running: {}\ngraveyard processes running: {}",
        if explorer { "yes" } else { "no" },
        if graveyard.is_empty() {
            "none".to_owned()
        } else {
            graveyard.join(", ")
        }
    ))
}

fn backup_shell() -> Result<(), String> {
    let local_app_data =
        env::var_os("LOCALAPPDATA").ok_or_else(|| "LOCALAPPDATA is not set".to_owned())?;
    let directory = PathBuf::from(local_app_data).join("GraveyardOS");
    fs::create_dir_all(&directory)
        .map_err(|error| format!("Unable to create backup directory: {error}"))?;
    let value = read_shell()?.unwrap_or_else(|| "<DEFAULT>".to_owned());
    let backup = directory.join("shell-backup.txt");
    fs::write(&backup, format!("{value}\n"))
        .map_err(|error| format!("Unable to write {}: {error}", backup.display()))?;
    println!("Shell value backed up to {}", backup.display());
    Ok(())
}

fn kill_graveyard_processes(system: &mut System) -> Result<(), String> {
    system.refresh_processes(ProcessesToUpdate::All, true);
    let mut failures = Vec::new();
    for process in system.processes().values() {
        let name = process.name().to_string_lossy().to_ascii_lowercase();
        if GRAVEYARD_PROCESSES
            .iter()
            .any(|candidate| name == candidate.to_ascii_lowercase())
            && !process.kill()
        {
            failures.push(process.name().to_string_lossy().into_owned());
        }
    }
    if failures.is_empty() {
        Ok(())
    } else {
        Err(format!("Unable to stop: {}", failures.join(", ")))
    }
}

fn restore_explorer() -> Result<(), String> {
    let mut system = process_snapshot();
    kill_graveyard_processes(&mut system)?;
    set_shell("explorer.exe")?;

    let verified = read_shell()?
        .as_deref()
        .is_some_and(|value| value.eq_ignore_ascii_case("explorer.exe"));
    if !verified {
        return Err("Verification failed: Shell registry value is not explorer.exe".to_owned());
    }

    let mut system = process_snapshot();
    if !process_running(&mut system, "explorer.exe") {
        Command::new("explorer.exe")
            .spawn()
            .map_err(|error| format!("Unable to start explorer.exe: {error}"))?;
    }

    println!("Shell registry verification: explorer.exe");
    println!("explorer.exe is active");
    Ok(())
}

fn interactive() -> Result<(), String> {
    let mut system = process_snapshot();
    println!("{}", shell_status_text(&mut system)?);
    loop {
        print!(
            "[R] Restore Windows Explorer | [E] Enable GraveyardOS Shell | [B] Backup Shell Key | [Q] Quit: "
        );
        io::stdout()
            .flush()
            .map_err(|error| format!("Unable to read terminal: {error}"))?;
        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .map_err(|error| format!("Unable to read terminal: {error}"))?;
        match input.trim().to_ascii_uppercase().as_str() {
            "R" => restore_explorer()?,
            "E" => enable_shell()?,
            "B" => backup_shell()?,
            "Q" => return Ok(()),
            _ => println!("Invalid selection"),
        }
    }
}

fn run() -> Result<(), String> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    if arguments.iter().any(|argument| argument == "--status") {
        let mut system = process_snapshot();
        println!("{}", shell_status_text(&mut system)?);
    } else if arguments.iter().any(|argument| argument == "--backup") {
        backup_shell()?;
    } else if arguments.iter().any(|argument| argument == "--restore") {
        restore_explorer()?;
    } else if arguments
        .iter()
        .any(|argument| argument == "--enable-shell")
    {
        enable_shell()?;
    } else if arguments.is_empty() {
        interactive()?;
    } else {
        return Err(format!("Unknown arguments: {}", arguments.join(" ")));
    }

    Ok(())
}

#[cfg(target_os = "windows")]
fn enable_shell() -> Result<(), String> {
    backup_shell()?;
    let executable =
        env::current_exe().map_err(|error| format!("Unable to resolve System5050: {error}"))?;
    let graveyard_shell = executable
        .parent()
        .ok_or_else(|| "Unable to resolve GraveyardOS installation directory".to_owned())?
        .join("graveyard-shell.exe");
    if !graveyard_shell.is_file() {
        return Err(format!("Missing {}", graveyard_shell.display()));
    }
    let graveyard_shell = graveyard_shell.to_string_lossy().into_owned();
    set_shell(&graveyard_shell)?;
    match read_shell()? {
        Some(value) if value.eq_ignore_ascii_case(&graveyard_shell) => {
            println!("GraveyardOS shell enabled: {graveyard_shell}");
            Ok(())
        }
        Some(value) => Err(format!(
            "Verification failed: Shell registry value is '{value}'"
        )),
        None => Err("Verification failed: Shell registry value is missing".to_owned()),
    }
}

#[cfg(not(target_os = "windows"))]
fn enable_shell() -> Result<(), String> {
    Err("System5050 registry operations require Windows".to_owned())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("system5050: {error}");
        process::exit(1);
    }
}
