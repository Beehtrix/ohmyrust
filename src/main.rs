use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(subcmd) = args.first() else {
        println!("{}", ohmyrust::help_text());
        return ExitCode::SUCCESS;
    };

    let code = match subcmd.as_str() {
        "--help" | "-h" | "help" => {
            println!("{}", ohmyrust::help_text());
            0
        }
        "--version" | "-v" | "version" => {
            println!("ohmyrust v{}", ohmyrust::VERSION);
            0
        }
        "install" => ohmyrust::install::run_cli(&args[1..]),
        "new" => ohmyrust::scaffold::run_cli(&args[1..]),
        "doctor" => ohmyrust::doctor::run_cli(&args[1..]),
        "init" => ohmyrust::init::run_cli(&args[1..]),
        "audit" => ohmyrust::audit_cli::run_cli(&args[1..]),
        "investigate" => ohmyrust::investigate::run_cli(&args[1..]),
        "prescribe" => ohmyrust::prescribe::run_cli(&args[1..]),
        "improve" => ohmyrust::improve::run_cli(&args[1..]),
        "waive" => ohmyrust::waive::run_cli(&args[1..]),
        "fix" => ohmyrust::fix::run_cli(&args[1..]),
        "deps" => ohmyrust::deps::run_cli(&args[1..]),
        "timings" => ohmyrust::timings::run_cli(&args[1..]),
        "port" => ohmyrust::port::run_cli(&args[1..]),
        "clean" => ohmyrust::clean::run_cli(&args[1..]),
        "gate" => ohmyrust::gate::run_cli(&args[1..]),
        "inspect" => ohmyrust::inspect::run_cli(&args[1..]),
        "mcp" => ohmyrust::mcp::run_cli(&args[1..]),
        other => {
            eprintln!("Unknown command '{other}'. Run 'ohmyrust --help'.");
            2
        }
    };

    #[expect(clippy::cast_sign_loss, reason = "CLI exit codes are 0..=255")]
    let byte = (code & 0xFF) as u8;
    ExitCode::from(byte)
}
