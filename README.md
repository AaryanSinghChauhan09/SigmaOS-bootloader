# SigmaOS-bootloader

Bootloader configuration & chainload manager

The CLI supports `install`, `uninstall`, `list`, `add-entry`, `remove-entry`,
and `set-default` for the `systemd-boot` and `grub` backends. Entry values are
validated before writing bootloader configuration. Invalid backend names and
failed operations return a non-zero process status.

```sh
sigmaos-bootloader systemd-boot add-entry /boot/efi 6.1.0 /vmlinuz-linux /initramfs-linux.img
sigmaos-bootloader grub set-default efi:/boot/efi 'SigmaOS 6.1.0'
```

- **Category:** System Services
- **Engine:** bootloader
- **Language:** Rust

## Build & Test

```sh
cargo build
cargo test
```

Part of the SigmaOS multi-repository component ecosystem.
