use std::env;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command, ExitCode};

const ZRAM_CONF: &str = "/etc/systemd/zram-generator.conf";
const SYSCTL_CONF: &str = "/etc/sysctl.d/99-memory.conf";

const ZRAM_CONTENT: &str = "\
[zram0]
zram-size = ram * 2
compression-algorithm = zstd
swap-priority = 100
";

const SYSCTL_CONTENT: &str = "\
vm.swappiness = 180
vm.page-cluster = 0
vm.watermark_boost_factor = 0
vm.watermark_scale_factor = 125
";

fn run(cmd: &str, args: &[&str]) -> bool {
    Command::new(cmd)
        .args(args)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn is_root() -> bool {
    fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("Uid:")).map(String::from))
        .and_then(|line| line.split_whitespace().nth(1).map(|uid| uid == "0"))
        .unwrap_or(false)
}

fn require_root(action: &str) -> bool {
    if !is_root() {
        eprintln!("error: run `sudo memtune {action}`");
        return false;
    }
    true
}

fn write_file(path: &str, content: &str) -> io::Result<()> {
    fs::write(path, content)
}

fn apply() -> ExitCode {
    if !require_root("apply") {
        return ExitCode::FAILURE;
    }

    println!("[*] Installing zram-generator and earlyoom...");
    if !run("pacman", &["-S", "--needed", "--noconfirm", "zram-generator", "earlyoom"]) {
        eprintln!("error: pacman failed");
        return ExitCode::FAILURE;
    }

    println!("[*] Writing {ZRAM_CONF}...");
    if let Err(e) = write_file(ZRAM_CONF, ZRAM_CONTENT) {
        eprintln!("error writing {ZRAM_CONF}: {e}");
        return ExitCode::FAILURE;
    }

    println!("[*] Writing {SYSCTL_CONF}...");
    if let Err(e) = write_file(SYSCTL_CONF, SYSCTL_CONTENT) {
        eprintln!("error writing {SYSCTL_CONF}: {e}");
        return ExitCode::FAILURE;
    }

    println!("[*] Reloading systemd and applying zram...");
    run("systemctl", &["daemon-reload"]);

    let swap_active = fs::read_to_string("/proc/swaps")
        .map(|s| s.contains("/dev/zram0"))
        .unwrap_or(false);

    if swap_active && !run("swapoff", &["/dev/zram0"]) {
        eprintln!("warn: /dev/zram0 is busy (memory too tight to swapoff safely).");
        eprintln!("      Reboot to apply the new zram size.");
    } else {
        run("systemctl", &["restart", "systemd-zram-setup@zram0.service"]);
    }

    run("systemctl", &["enable", "--now", "earlyoom"]);
    run("sysctl", &["--system"]);

    println!("\n[+] Applied. Current status:\n");
    status()
}

fn revert() -> ExitCode {
    if !require_root("revert") {
        return ExitCode::FAILURE;
    }

    println!("[*] Reverting memtune settings...");
    if Path::new("/dev/zram0").exists() {
        if !run("swapoff", &["/dev/zram0"]) {
            eprintln!("warn: could not swapoff /dev/zram0 cleanly; reboot after revert.");
        }
    }

    for path in [ZRAM_CONF, SYSCTL_CONF] {
        if Path::new(path).exists() {
            if let Err(e) = fs::remove_file(path) {
                eprintln!("warn: failed to remove {path}: {e}");
            }
        }
    }

    run("systemctl", &["disable", "--now", "earlyoom"]);
    run("systemctl", &["daemon-reload"]);
    run("sysctl", &["--system"]);

    println!("[+] Reverted to Arch defaults.");
    ExitCode::SUCCESS
}

fn read_kb(meminfo: &str, key: &str) -> Option<u64> {
    meminfo
        .lines()
        .find(|l| l.starts_with(key))
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|v| v.parse().ok())
}

fn fmt_mib(bytes: u64) -> String {
    format!("{:.1} MiB", bytes as f64 / (1024.0 * 1024.0))
}

fn status() -> ExitCode {
    if let Ok(meminfo) = fs::read_to_string("/proc/meminfo") {
        if let (Some(total), Some(avail)) = (read_kb(&meminfo, "MemTotal:"), read_kb(&meminfo, "MemAvailable:")) {
            let used = total.saturating_sub(avail);
            let pct = (used as f64 / total as f64) * 100.0;
            println!(
                "RAM:  {} / {} used ({:.1}%)",
                fmt_mib(used * 1024),
                fmt_mib(total * 1024),
                pct
            );
        }
    }

    if let Ok(mm_stat) = fs::read_to_string("/sys/block/zram0/mm_stat") {
        let cols: Vec<u64> = mm_stat
            .split_whitespace()
            .filter_map(|v| v.parse().ok())
            .collect();
        if cols.len() >= 3 {
            let (orig, compr, mem_used) = (cols[0], cols[1], cols[2]);
            let ratio = if compr > 0 { orig as f64 / compr as f64 } else { 0.0 };
            println!(
                "ZRAM: orig {} | compr {} | real {} | ratio {:.2}x",
                fmt_mib(orig),
                fmt_mib(compr),
                fmt_mib(mem_used),
                ratio
            );
        }
    } else {
        println!("ZRAM: inactive (/sys/block/zram0/mm_stat not found)");
    }

    if let Ok(psi) = fs::read_to_string("/proc/pressure/memory") {
        if let Some(some) = psi.lines().next() {
            println!("PSI:  {some}");
        }
    }

    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    match args.get(1).map(|s| s.as_str()) {
        Some("apply") => apply(),
        Some("revert") => revert(),
        Some("status") | None => status(),
        _ => {
            eprintln!("usage: memtune [status | apply | revert]");
            ExitCode::FAILURE
        }
    }
}