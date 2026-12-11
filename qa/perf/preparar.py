"""Initialize a disposable Linux profile with four synthetic hands before idle measurement."""
import argparse
import os
import sys
from pathlib import Path
sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from control import WebKit, wait_for
from e2e import UI, fixture

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--profile", type=Path, required=True)
    parser.add_argument("--theme", choices=("grafito","inkpaper"),required=True)
    args=parser.parse_args()
    args.profile.mkdir(parents=True)
    driver=WebKit(args.binary.resolve(),args.profile,args.profile)
    try:
        driver.start()
        ui=UI(driver)
        ui.loaded()
        ui.click("#btn-tour-skip")
        ui.import_file(fixture(args.profile)/"sesión de prueba.txt")
        wait_for("cuatro manos", lambda:ui.read("return document.querySelectorAll('#hands-body tr').length===4"))
        ui.click(f"label:has(#theme-{args.theme})")
        wait_for("tema", lambda:ui.read("return document.documentElement.dataset.theme") == args.theme)
    finally:
        driver.stop()
    for k in ("HOME", "XDG_DATA_HOME","XDG_CONFIG_HOME","XDG_CACHE_HOME","XDG_STATE_HOME"):
        os.environ[k]=driver.env[k]
    os.execv(sys.executable, [sys.executable, str(Path(__file__).with_name("reposo.py")), str(args.binary.resolve()), "--output", str(args.profile/"reposo.json")])
if __name__=="__main__": main()
