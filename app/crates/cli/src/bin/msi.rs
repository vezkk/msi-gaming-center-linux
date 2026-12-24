// SPDX-License-Identifier: MIT
//! `msi` — friendly MSI Gaming Center Linux CLI frontend.

fn main() {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let exit_code = msi_gc::run(raw_args, true);
    std::process::exit(exit_code);
}
