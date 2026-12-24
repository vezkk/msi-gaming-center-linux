// SPDX-License-Identifier: MIT
//! `msi-gc` — MSI Gaming Center Linux CLI (explicit backend).

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let exit_code = msi_gc::run(raw_args, false);
    std::process::exit(exit_code);
}
