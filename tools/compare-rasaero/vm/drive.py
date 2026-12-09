"""Drive RASAero II (WinForms, UIA) over a set of CDX1 files and record the Flight Simulation results.

Runs in the interactive desktop session (see irun.ps1). Usage: drive.py <workdir> [label...]  (no labels: every CDX1 in <workdir>\\cdx1)
For each label: <workdir>\\cdx1\\<label>.CDX1 is opened by command line, screenshots of the design (motor, loaded weight)
and the Launch Site dialog are taken, the simulation is rerun, the Flight grid (Max Alt, Max Vel, Time to Apogee) is read
and a screenshot of the results is taken. One TSV row per label goes to
<workdir>\\out\\results.tsv; screenshots go to <workdir>\\out\\<label>_{design,launch,results}.png.
"""
import os, subprocess, sys, time, traceback
from pywinauto import Application
from PIL import ImageGrab

EXE = r"C:\Program Files (x86)\RASAero II\RASAero II.exe"
work = sys.argv[1]
out = os.path.join(work, "out")
os.makedirs(out, exist_ok=True)


def cell_text(el):
    for get in (lambda: el.iface_value.CurrentValue, lambda: el.legacy_properties().get("Value"), el.window_text):
        try:
            v = get()
            if v not in (None, ""):
                return str(v)
        except Exception:
            pass
    return ""


def shot(name):
    ImageGrab.grab().save(os.path.join(out, name + ".png"))


def run_one(label):
    path = os.path.join(work, "cdx1", label + ".CDX1")
    subprocess.run(["taskkill", "/IM", "RASAero II.exe", "/F"], capture_output=True)
    time.sleep(1)
    subprocess.Popen([EXE, path])
    time.sleep(7)
    app = Application(backend="uia").connect(path=EXE)
    main = app.top_window()
    time.sleep(1)
    shot(label + "_design")
    row = {"label": label}
    main.child_window(title="Flight Simulation", control_type="Button").click_input()
    time.sleep(3)
    fl = main.child_window(auto_id="MFlightScreen", control_type="Window")
    fl.child_window(title="Options", control_type="MenuItem").click_input()
    time.sleep(1)
    fl.child_window(title="Launch Site", control_type="MenuItem").click_input()
    time.sleep(2)
    site = fl.child_window(auto_id="LaunchSitefrm", control_type="Window")
    for k in ("int_Altitude", "fp_Temperature", "fp_Pressure", "fp_WindSpeed", "fp_RodLength", "fp_Angle"):
        row["site_" + k] = cell_text(site.child_window(auto_id=k, control_type="Pane").children()[0])
    shot(label + "_launch")
    site.child_window(auto_id="Cancel", control_type="Button").click_input()
    time.sleep(1)
    row["motor_cell"] = cell_text(fl.child_window(title="Motor(s) Loaded Row 0", control_type="DataItem"))
    sim = fl.child_window(title="Simulations", control_type="MenuItem")
    sim.click_input()
    time.sleep(1)
    try:
        sim.child_window(title="Rerun All Simulations", control_type="MenuItem").click_input()
    except Exception:  # popup not under the item: use the keyboard (Down, Down = second entry)
        from pywinauto.keyboard import send_keys
        send_keys("{DOWN}{DOWN}{ENTER}")
    alt = ""
    for _ in range(120):
        time.sleep(2)
        alt = cell_text(fl.child_window(title="Max Alt (ft) Row 0", control_type="DataItem", found_index=0))
        if alt not in ("", "0"):
            break
    time.sleep(2)
    row["ui_alt"] = alt
    row["ui_vel"] = cell_text(fl.child_window(title="Max Vel (ft/sec) Row 0", control_type="DataItem"))
    row["ui_tta"] = cell_text(fl.child_window(title="Time to Apogee (sec) Row 0", control_type="DataItem"))
    shot(label + "_results")
    app.kill()
    return row


labels = sys.argv[2:] or sorted(f[:-5] for f in os.listdir(os.path.join(work, "cdx1")) if f.endswith(".CDX1"))
for label in labels:
    try:
        row = run_one(label)
    except Exception:
        row = {"label": label, "error": traceback.format_exc().splitlines()[-1]}
        shot(label + "_error")
        subprocess.run(["taskkill", "/IM", "RASAero II.exe", "/F"], capture_output=True)
        open(os.path.join(out, label + ".trace"), "w").write(traceback.format_exc())
    with open(os.path.join(out, "results.tsv"), "a") as f:
        f.write("\t".join(f"{k}={v}" for k, v in row.items()) + "\n")
    print(row, flush=True)
