#![forbid(unsafe_code)]
// SigmaOS Bootloader CLI
// Command-Query Separation: Read operations separate from write operations
// Interface Segregation: Small, focused interfaces

use sigmaos_bootloader::{BootloaderFactory, BootloaderManager};
use std::env;
use std::process::ExitCode;

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 3 {
        return Err(
            "usage: sigmaos-bootloader <systemd-boot|grub> <install|uninstall|list|add-entry|remove-entry|set-default> [config] [action arguments...]"
                .into(),
        );
    }

    let bootloader_type = &args[1];
    let action = &args[2];
    let default_config = if bootloader_type == "grub" {
        "efi:/boot/efi"
    } else {
        "/boot/efi"
    };
    let config = args.get(3).map(String::as_str).unwrap_or(default_config);

    // Factory Pattern - create appropriate bootloader
    let bootloader = BootloaderFactory::create_bootloader(bootloader_type, config)
        .map_err(|error| error.to_string())?;

    // Manager Pattern - manage bootloader lifecycle
    let manager = BootloaderManager::new(bootloader);

    manager
        .manage_action(action, args.get(4..).unwrap_or(&[]))
        .map_err(|error| error.to_string())?;
    println!("Action '{}' completed successfully", action);
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("sigmaos-bootloader: {error}");
            ExitCode::FAILURE
        }
    }
}
