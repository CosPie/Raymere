#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod automation;
mod cli;
mod config;
mod engine;
mod hardware;
mod locale {
    pub fn app_name(lang: &str) -> &'static str {
        match lang {
            "zh" => "映昼",
            "zh-TW" => "映晝",
            _ => "Raymere",
        }
    }
    include!(concat!(env!("OUT_DIR"), "/locale.rs"));
}
mod native;
mod quick;
mod shell;
mod worker;
fn main() {
    use windows::Win32::UI::HiDpi::*;
    let _ = unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let result = cli::Args::parse(std::env::args().skip(1));
    if result.as_ref().is_err()
        || result
            .as_ref()
            .is_ok_and(|v| v.list || v.help || v.benchmark || v.benchmark_ui)
    {
        use windows::Win32::System::Console::*;
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    let args = result.unwrap_or_else(|error| {
        eprintln!("{error}\n{}", cli::HELP);
        std::process::exit(2)
    });
    if args.help {
        println!("{}", cli::HELP);
    } else if args.list {
        cli::list(&args);
    } else if args.benchmark || args.benchmark_ui {
        let measurement = if args.benchmark_ui {
            quick::benchmark()
        } else {
            cli::benchmark()
        };
        if let Err(e) = measurement {
            eprintln!("{e}");
            std::process::exit(1);
        }
    } else {
        shell::run(args);
    }
}
