# RASAero II in a Windows VM (headless flights from the Mac)

`drive.py` drives RASAero II 1.0.2.0 through UI Automation (pywinauto) inside a Proxmox VM, so no Mac GUI is involved.

## Rebuild the VM (Proxmox host `root@10.0.1.83`)
1. Put a Windows 11 ISO and `virtio-win.iso` (https://fedorapeople.org/groups/virt/virtio-win/direct-downloads/stable-virtio/virtio-win.iso) in `/var/lib/vz/template/iso/`.
2. Copy `answer/` to the host and build the answer ISO: `sh build.sh <image-index> <product-key> <password>` (index 6 = Windows 11 Pro of the 26300 consumer ISO; list the names from `sources/install.wim`; the generic Pro key `VK7JG-NPHTM-C97JM-9MPGT-3V66T` installs unactivated). Put your own public key in `answer/authorized_key.pub` first (the file is not in the repository); it is the key installed in the VM.
3. Create and start (VMID 100, name `rasaero`): q35, OVMF + efidisk, TPM 2.0, 4 cores, host CPU, 6 GB, 64 GB virtio-scsi on `local-lvm`, virtio net on `vmbr0`, std VGA, guest agent; CD-ROMs: Windows ISO (boot), `virtio-win.iso`, the answer ISO. Press Enter a few times (`qm sendkey 100 ret`) at "Press any key to boot from CD". The install is unattended: it loads virtio drivers, creates admin `bowshock`, auto-logon, OpenSSH, no sleep or lock screen. First logon takes about 15 minutes (OpenSSH is a Windows capability download).
4. Find the IP with `qm agent 100 network-get-interfaces`; add a `rasaero-vm` entry to `~/.ssh/config`.

## Install RASAero (over `ssh rasaero-vm`)
- Download `https://www.rasaero.com/dloads/RASAero_II_Setup_Version_1.0.2.0.zip` in the VM and unzip it.
- The MSI needs .NET Framework 3.5, and SSH sessions cannot enable it (DISM: access denied). Run `dism /online /enable-feature /featurename:NetFx3 /all` as a SYSTEM scheduled task (`schtasks /Create /RU SYSTEM ...`), then `msiexec /i "RASAero II Setup Version 1.0.2.0.msi" /qn`.
- Put the Mac's `~/Documents/RASAero II/rasp.eng` in `C:\Users\bowshock\Documents\RASAero II\`.
- Python 3.12 (all users) + `pip install pywinauto pillow`, and the VC++ x64 redistributable (pywin32 needs it).

## Run
GUI automation needs the interactive desktop (session 1), not the SSH session. `irun.ps1` + `irun.cmd` run a Python script there through an `/IT` scheduled task as `bowshock`, wait, and print its log.

```sh
scp irun.ps1 irun.cmd drive.py rasaero-vm:C:/ras/
scp -r /tmp/rasflights/cdx1 rasaero-vm:C:/ras/work/cdx1          # the exported CDX1 files
ssh rasaero-vm 'C:\ras\irun.ps1 C:\ras\drive.py C:\ras\work'      # or add labels to run some
scp -r rasaero-vm:C:/ras/work/out/* /tmp/rasflights/vm/           # results.tsv + screenshots
```
`results.tsv` has, per file, the Launch Site fields read back from the dialog, the motor cell, and the Flight grid's `ui_alt` (ft), `ui_vel` (ft/s), `ui_tta` (s). Screenshots: `<label>_design.png` (motor, loaded weight, CP), `_launch.png`, `_results.png`. Look at them; the design and launch shots are the input check.

Notes: RASAero's Save menu is not reachable by UIA, so results come from the grid, not the saved XML. The launch-site pressure stays blank (exported as 0).

## Aero Plots tables (drag against Mach)
`drive.py <workdir> --aero [label ...]` runs no flight: it opens each file's Aero Plots window and writes its table (File > Export > To CSV File: Mach 0.01 to 25 at
alpha 0, 2 and 4 degrees; CD power-off and power-on, CN, CP, Reynolds number at sea level) to `<workdir>\out\aero\<label>.csv`, with a screenshot `<label>_aero.png`.
About 45 s per file. A task's command line holds 261 characters, so run a long list as the whole directory (no labels).

```sh
python3 tools/flight-comparison/rasaero_aero.py variants /tmp/rasflights/cdx1 /tmp/gap/cdx1   # the files and their variants (RASAero II prints no drag by component)
scp /tmp/gap/cdx1/*.CDX1 rasaero-vm:C:/ras/gap/cdx1/
ssh rasaero-vm 'C:\ras\irun.ps1 C:\ras\drive.py C:\ras\gap --aero'
scp 'rasaero-vm:C:/ras/gap/out/aero/*.csv' /tmp/gap/aero/
python3 tools/flight-comparison/rasaero_aero.py collect /tmp/gap/aero > tools/flight-comparison/rasaero-aero.csv
```

`--resume` skips a label whose table (or, for flights, whose row of `results.tsv`) is already there: a list of a hundred files takes over an hour (25 to 45 s each) and
can be stopped and started again. To run some labels first, move the other `.CDX1` files out of `<workdir>\cdx1`, start, and move them back for a second `--resume` run.

### Supersonic fixtures (docs/research/supersonic-gap.md)
The eight RASAero II flight fixtures that pass Mach 1.2 are run from RASAero II's own example files (never copied into the repository: they are read from a local
install), each with the variants that isolate one term (all turbulent, no rail guides, thin fins, no fins, full nozzle, no boat-tail, sharp nose, leading-edge radius,
other fin sections, other roughness, a thin fin can): 139 files.

```sh
python3 tools/flight-comparison/rasaero_aero.py supersonic "$HOME/Documents/RASAero II/Examples" /tmp/ss/cdx1
ssh rasaero-vm 'mkdir C:\ras\ss\cdx1'; scp /tmp/ss/cdx1/*.CDX1 rasaero-vm:C:/ras/ss/cdx1/
ssh rasaero-vm 'C:\ras\irun.ps1 C:\ras\drive.py C:\ras\ss --aero --resume'
scp 'rasaero-vm:C:/ras/ss/out/aero/*.csv' /tmp/ss/aero/
python3 tools/supersonic-gap/terms.py collect /tmp/ss/aero        # -> tools/supersonic-gap/rasaero-aero-supersonic.csv (Mach 0.3 to 5, alpha 0)
```
