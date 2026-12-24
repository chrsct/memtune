<p align="center">
  <img src="./banner.svg" alt="memtune" width="100%" />
</p>

Sets up 2x zram (`zstd`), `earlyoom`, and `sysctl` tweaks on Arch Linux. Written in Rust with no external crates.

## Changes made

- `/etc/systemd/zram-generator.conf` — `ram * 2`, `zstd`, priority `100`
- `/etc/sysctl.d/99-memory.conf` — `swappiness = 180`, `page-cluster = 0`, `watermark_boost_factor = 0`, `watermark_scale_factor = 125`
- Enables `earlyoom` via systemd

## Build

```bash
sudo pacman -S --needed rust
git clone [https://github.com/chrsct/memtune.git](https://github.com/chrsct/memtune.git)
cd memtune
cargo build --release
sudo install -m 755 target/release/memtune /usr/local/bin/memtune
```

## Usage

```bash
memtune status
sudo memtune apply
sudo memtune revert
```

`status` reads `/proc/meminfo`, `/sys/block/zram0/mm_stat`, and `/proc/pressure/memory`.

## Check zram

```bash
zramctl && swapon --show
```

## Remove

```bash
sudo memtune revert
sudo rm -f /usr/local/bin/memtune
sudo pacman -Rns zram-generator earlyoom # optional
```