"""Drive RASAero II (WinForms, UIA) over a set of CDX1 files and record the Flight Simulation results, or export the Aero Plots table.

Runs in the interactive desktop session (see irun.ps1). Usage: drive.py <workdir> [--aero] [--resume] [label...]  (no labels: every CDX1 in <workdir>\\cdx1)
With --resume a label whose result exists (its Aero Plots CSV, or its row in results.tsv) is skipped, so a long list that was interrupted can be run again.
For each label: <workdir>\\cdx1\\<label>.CDX1 is opened by command line, screenshots of the design (motor, loaded weight)
and the Launch Site dialog are taken, the simulation is rerun, the Flight grid (Max Alt, Max Vel, Time to Apogee) is read
and a screenshot of the results is taken. One TSV row per label goes to
<workdir>\\out\\results.tsv; screenshots go to <workdir>\\out\\<label>_{design,launch,results}.png.

With --aero no flight is run: for each label the Aero Plots window is opened and its table (Mach 0.01 to 25, alpha 0 / 2 / 4 degrees; CD power-off and power-on,
CN, CP, Reynolds number at sea level) is written with File > Export > To CSV File to <workdir>\\out\\aero\\<label>.csv, with a screenshot <label>_aero.png.
RASAero II has no drag by component: export variants of a file (no fins, thin fins, no lugs) and difference them.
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


def run_aero(label):
    """The Aero Plots table as a CSV. Only direct children are walked: a descendant search would enumerate the 37 500 cells of the table and take minutes."""
    from pywinauto.keyboard import send_keys

    path = os.path.join(work, "cdx1", label + ".CDX1")
    csv = os.path.join(out, "aero", label + ".csv")
    os.makedirs(os.path.dirname(csv), exist_ok=True)
    if os.path.exists(csv):
        if resume and os.path.getsize(csv) > 0:
            return None
        os.remove(csv)
    subprocess.run(["taskkill", "/IM", "RASAero II.exe", "/F"], capture_output=True)
    time.sleep(1)
    subprocess.Popen([EXE, path])
    time.sleep(7)
    app = Application(backend="uia").connect(path=EXE)
    main = app.top_window()
    main.child_window(title="Aero Plots", control_type="Button").click_input()
    plots = None
    for _ in range(60):
        time.sleep(1)
        plots = next((c for c in main.wrapper_object().children() if c.window_text() == "Aero Plots" and c.element_info.control_type == "Window"), None)
        if plots is not None:
            break
    if plots is None:
        raise RuntimeError("Aero Plots never opened")
    time.sleep(3)
    shot(label + "_aero")
    bar = next(c for c in plots.children() if c.element_info.control_type == "MenuBar")
    file_menu = next(c for c in bar.children() if c.window_text() == "File")
    file_menu.click_input()
    time.sleep(1)
    export = next(c for c in file_menu.children() if c.window_text().strip() == "Export")
    export.click_input()
    time.sleep(1)
    next(c for c in export.children() if c.window_text() == "To CSV File").click_input()
    time.sleep(2)
    send_keys(csv + "{ENTER}", with_spaces=True)
    for _ in range(60):
        time.sleep(1)
        if os.path.exists(csv) and os.path.getsize(csv) > 0:
            break
    else:
        raise RuntimeError("the CSV was not written")
    time.sleep(2)
    app.kill()
    with open(csv) as f:
        return {"label": label, "rows": sum(1 for _ in f) - 1}


args = sys.argv[2:]
aero = "--aero" in args
resume = "--resume" in args
args = [a for a in args if a not in ("--aero", "--resume")]
tsv = os.path.join(out, "aero.tsv" if aero else "results.tsv")
done = set()
if resume and not aero and os.path.exists(tsv):
    done = {line.split("\t")[0][len("label=") :] for line in open(tsv) if "\terror=" not in line}
if aero:
    run_one = run_aero
labels = args or sorted(f[:-5] for f in os.listdir(os.path.join(work, "cdx1")) if f.endswith(".CDX1"))
for label in labels:
    if label in done:
        continue
    try:
        row = run_one(label)
        if row is None:
            continue
    except Exception:
        row = {"label": label, "error": traceback.format_exc().splitlines()[-1]}
        shot(label + "_error")
        subprocess.run(["taskkill", "/IM", "RASAero II.exe", "/F"], capture_output=True)
        open(os.path.join(out, label + ".trace"), "w").write(traceback.format_exc())
    with open(tsv, "a") as f:
        f.write("\t".join(f"{k}={v}" for k, v in row.items()) + "\n")
    print(row, flush=True)
