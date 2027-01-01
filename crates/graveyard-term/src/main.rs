use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers, MouseEventKind};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::layout::{Constraint, Direction, Layout};
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::Frame;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;
use sysinfo::{Disks, System};

struct TerminalApp {
    input: String,
    cursor: usize,
    output: Vec<String>,
    history: Vec<String>,
    history_index: Option<usize>,
    scroll: u16,
    should_exit: bool,
}

struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
    }
}

impl TerminalApp {
    fn new() -> Self {
        let mut output = vec![
            "Windows GraveyardOS Terminal".to_owned(),
            "Type 'help' for built-in commands.".to_owned(),
        ];
        output.extend(Self::help_lines());
        Self {
            input: String::new(),
            cursor: 0,
            output,
            history: Vec::new(),
            history_index: None,
            scroll: 0,
            should_exit: false,
        }
    }

    fn help_lines() -> Vec<String> {
        vec![
            "  peek <path>       Inspect a folder with graveyard-fs".to_owned(),
            "  procs             List top processes by memory".to_owned(),
            "  drives            List mounted drives".to_owned(),
            "  shell-status      Show System5050 shell status".to_owned(),
            "  checkversionOSg-  Show Graveyard Windows 11 version".to_owned(),
            "  clear             Clear the output buffer".to_owned(),
            "  help              Show this help".to_owned(),
            "  exit              Exit Graveyard Term".to_owned(),
            "  Any other command is forwarded to cmd.exe /C".to_owned(),
        ]
    }

    fn append(&mut self, text: &str) {
        self.output.extend(text.lines().map(str::to_owned));
        if text.is_empty() {
            self.output.push(String::new());
        }
    }

    fn submit(&mut self) {
        let command = self.input.trim().to_owned();
        self.input.clear();
        self.cursor = 0;
        self.history_index = None;
        if command.is_empty() {
            return;
        }
        self.history.push(command.clone());
        self.append(&format!("> {command}"));

        let (head, tail) = command
            .split_once(' ')
            .map(|(head, tail)| (head, tail.trim()))
            .unwrap_or((command.as_str(), ""));
        if head.eq_ignore_ascii_case("peek") {
            if tail.is_empty() {
                self.append("peek: path is required");
            } else {
                self.append(&run_sibling(
                    "graveyard-fs.exe",
                    &["--path", tail, "--json"],
                ));
            }
            return;
        }

        match command.to_ascii_lowercase().as_str() {
            "checkversionosg-" => self.append(&check_version()),
            "procs" => self.append(&processes()),
            "drives" => self.append(&drives()),
            "shell-status" => self.append(&run_sibling("system5050.exe", &["--status"])),
            "clear" => self.output.clear(),
            "help" => self.append(&Self::help_lines().join("\n")),
            "exit" => self.should_exit = true,
            _ => self.append(&forward_command(&command)),
        }

        fn check_version() -> String {
            [
                "GraveyardOS G-5050",
                "Generation 50 • Model 50 | Windows Upgrade & Protest Edition",
                "Kernel: Windows NT 11 (x64) | Shell: Active | Recovery Module: System5050",
            ]
            .join("\n")
        }
    }

    fn history_previous(&mut self) {
        if self.history.is_empty() {
            return;
        }
        let next = match self.history_index {
            None => self.history.len().saturating_sub(1),
            Some(index) => index.saturating_sub(1),
        };
        self.history_index = Some(next);
        self.input = self.history[next].clone();
        self.cursor = self.input.chars().count();
    }

    fn history_next(&mut self) {
        let Some(index) = self.history_index else {
            return;
        };
        if index + 1 >= self.history.len() {
            self.history_index = None;
            self.input.clear();
            self.cursor = 0;
        } else {
            let next = index + 1;
            self.history_index = Some(next);
            self.input = self.history[next].clone();
            self.cursor = self.input.chars().count();
        }
    }

    fn handle_key(&mut self, key: crossterm::event::KeyEvent) {
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.should_exit = true;
            return;
        }
        match key.code {
            KeyCode::Enter => self.submit(),
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    self.cursor -= 1;
                    if let Some((index, _)) = self.input.char_indices().nth(self.cursor) {
                        self.input.remove(index);
                    }
                }
            }
            KeyCode::Delete => {
                if self.cursor < self.input.chars().count() {
                    if let Some((index, _)) = self.input.char_indices().nth(self.cursor) {
                        self.input.remove(index);
                    }
                }
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.input.chars().count()),
            KeyCode::Up => self.history_previous(),
            KeyCode::Down => self.history_next(),
            KeyCode::PageUp => self.scroll = self.scroll.saturating_add(10),
            KeyCode::PageDown => self.scroll = self.scroll.saturating_sub(10),
            KeyCode::Char(character) => {
                let index = self
                    .input
                    .char_indices()
                    .nth(self.cursor)
                    .map(|(index, _)| index)
                    .unwrap_or(self.input.len());
                self.input.insert(index, character);
                self.cursor += 1;
            }
            _ => {}
        }
    }

    fn render(&self, frame: &mut Frame) {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(1), Constraint::Length(3)])
            .split(frame.area());
        let output_widget = Paragraph::new(self.output.join("\n"))
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .title(" Graveyard Terminal "),
            )
            .style(Style::default().fg(Color::White))
            .scroll((self.scroll, 0));
        frame.render_widget(output_widget, chunks[0]);

        let prompt = Line::from(vec![
            Span::styled("> ", Style::default().fg(Color::Cyan)),
            Span::raw(&self.input),
        ]);
        frame.render_widget(
            Paragraph::new(prompt).block(Block::default().borders(Borders::ALL).title("Command")),
            chunks[1],
        );
    }
}

fn sibling_binary(name: &str) -> Option<PathBuf> {
    let current = std::env::current_exe().ok()?;
    let sibling = current.parent()?.join(name);
    sibling.exists().then_some(sibling)
}

fn run_sibling(name: &str, args: &[&str]) -> String {
    let binary = sibling_binary(name).unwrap_or_else(|| PathBuf::from(name));
    match Command::new(binary).args(args).output() {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let mut text = stdout.to_string();
            if !stderr.is_empty() {
                text.push_str(&stderr);
            }
            if text.is_empty() {
                format!("{name}: exited with {}", output.status)
            } else {
                text.trim_end().to_owned()
            }
        }
        Err(error) => format!("failed to run {name}: {error}"),
    }
}

fn forward_command(command: &str) -> String {
    match Command::new("cmd.exe")
        .args(["/C", command])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(output) => {
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            let mut result = stdout.to_string();
            result.push_str(&stderr);
            if result.is_empty() {
                format!("cmd.exe exited with {}", output.status)
            } else {
                result.trim_end().to_owned()
            }
        }
        Err(error) => format!("failed to run cmd.exe: {error}"),
    }
}

fn processes() -> String {
    let mut system = System::new_all();
    system.refresh_all();
    let mut processes: Vec<_> = system.processes().values().collect();
    processes.sort_by(|left, right| {
        right.memory().cmp(&left.memory()).then_with(|| {
            right
                .cpu_usage()
                .partial_cmp(&left.cpu_usage())
                .unwrap_or(std::cmp::Ordering::Equal)
        })
    });
    let mut lines = vec!["PID\tName\tRAM MB\tCPU %".to_owned()];
    for process in processes.into_iter().take(15) {
        lines.push(format!(
            "{}\t{}\t{:.1}\t{:.1}",
            process.pid(),
            process.name().to_string_lossy(),
            process.memory() as f64 / (1024.0 * 1024.0),
            process.cpu_usage()
        ));
    }
    lines.join("\n")
}

fn drives() -> String {
    let disks = Disks::new_with_refreshed_list();
    let mut lines = vec!["Mount\tFree GB\tTotal GB".to_owned()];
    for disk in disks.list() {
        lines.push(format!(
            "{}\t{:.1}\t{:.1}",
            disk.mount_point().display(),
            disk.available_space() as f64 / 1_073_741_824.0,
            disk.total_space() as f64 / 1_073_741_824.0
        ));
    }
    lines.join("\n")
}

fn run_terminal() -> io::Result<()> {
    enable_raw_mode()?;
    let _terminal_guard = TerminalGuard;
    execute!(io::stdout(), EnterAlternateScreen)?;
    let backend = ratatui::backend::CrosstermBackend::new(io::stdout());
    let mut terminal = ratatui::Terminal::new(backend)?;
    let mut app = TerminalApp::new();

    while !app.should_exit {
        terminal.draw(|frame| app.render(frame))?;
        if event::poll(Duration::from_millis(50))? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => app.handle_key(key),
                Event::Mouse(mouse) => match mouse.kind {
                    MouseEventKind::ScrollUp => app.scroll = app.scroll.saturating_add(5),
                    MouseEventKind::ScrollDown => app.scroll = app.scroll.saturating_sub(5),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    terminal.show_cursor()?;
    Ok(())
}

fn main() -> io::Result<()> {
    run_terminal()
}
