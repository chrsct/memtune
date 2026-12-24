<p align="center">
  <img src="./banner.svg" alt="memtune" width="100%" />
</p>

Simple bash script to set up 2x zram (`zstd`), `earlyoom`, and `sysctl` memory tweaks on Arch Linux. Mainly aimed at 8 GB RAM machines to prevent desktop freezes under heavy multitasking or gaming.

## What it does

- Installs `zram-generator` and `earlyoom` via `pacman -S --needed`.
- Writes `/etc/systemd/zram-generator.conf` with `zram-size = ram * 2`, `compression-algorithm = zstd`, and `swap-priority = 100`.
- Writes `/etc/sysctl.d/99-memory.conf` with:
  - `vm.swappiness = 180`
  - `vm.page-cluster = 0`
  - `vm.watermark_boost_factor = 0`
  - `vm.watermark_scale_factor = 125`
- Enables `earlyoom` to kill the heaviest process around ~90% RAM usage before the system locks up.

## Install

```bash
git clone [https://github.com/chrsct/memtune.git](https://github.com/chrsct/memtune.git)
cd memtune
chmod +x setup
./setup
```

## Verify

```bash
zramctl && swapon --show
```

Check that `/dev/zram0` uses `zstd`, priority `100`, and a size roughly 2x your usable RAM.

## Uninstall

```bash
sudo swapoff /dev/zram0
sudo rm -f /etc/systemd/zram-generator.conf /etc/sysctl.d/99-memory.conf
sudo systemctl disable --now earlyoom
sudo systemctl daemon-reload
sudo sysctl --system
```

To also remove the packages:

```bash
sudo pacman -Rns zram-generator earlyoom
```