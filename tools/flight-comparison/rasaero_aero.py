#!/usr/bin/env python3
"""RASAero II's drag by term, from its Aero Plots tables: the files to run and the table `flight_comparison gap` and `gap-data` read.

RASAero II prints no drag by component, so variants of a file are run and differenced (`crates/bowshock-sim/examples/flight_comparison.rs`, `gap`).

  rasaero_aero.py variants <cdx1-dir> <out-dir>   # of every headline file <id>.CDX1 of `flight_comparison rasaero-export` (and its <id>_smoother.CDX1):
                                                  #   <id>-noprot (no lugs or rail guides; only when the file has one), <id>-thin (also fins 0.1 mm thick),
                                                  #   <id>-thinsmooth (also zero roughness), <id>-bare (no fins), <id>-baresmooth, and <id>-barefullnozzle
                                                  #   (the bare body with a nozzle exit as wide as its base: its power-on Cd is the body without base drag)
  rasaero_aero.py data <template.CDX1> <out-dir>  # training geometries with measured drag, written on a headline file's launch site and simulation:
                                                  #   reg-hart-* (NACA RM L52E06), reg-arcas-* (NASA TN D-4013), reg-va-* (Violent Agreement I216),
                                                  #   adv-* (the weighed HMC Adventurer at five of RASAero II's finishes); dimensions from the registry's
                                                  #   geometry.toml and the fixture hmc-adventurer-2022-j530-a.json
  rasaero_aero.py supersonic <examples-dir> <out-dir>  # the supersonic RASAero II fixtures (`SUPERSONIC`: fixture id and the example file it was transcribed from, read from
                                                  #   a local RASAero II install, never copied into the repository) as <id>.CDX1 and variants that isolate one term each
                                                  #   (`supersonic()` below lists them); docs/research/supersonic-gap.md
  rasaero_aero.py collect <aero-dir> ...          # RASAero II's exported tables (tools/compare-rasaero/vm/drive.py --aero: <workdir>/out/aero/<label>.csv) to
                                                  #   stdout as one table: label, Mach, Cd power-off, Cd power-on at alpha 0 (Mach 0.05 to 2; every 0.01 from 0.85 to 1.10)

Stored: rasaero-aero.csv, RASAero II 1.0.2.0, sea level, all turbulent, run 2026-12-09.
"""
import csv
import os
import re
import sys

ROUGH = "<Surface>Rough Camouflage Paint</Surface>"
SMOOTH = "<Surface>Smooth (Zero Roughness)</Surface>"


def zero(xml, tag):
    return re.sub(rf"<{tag}>[^<]*</{tag}>", f"<{tag}>0</{tag}>", xml)


def nozzle(xml, diameter):
    xml = re.sub(r"<SustainerNozzle>[^<]*</SustainerNozzle>", f"<SustainerNozzle>{diameter}</SustainerNozzle>", xml)
    return re.sub(r"<SustainerNozzleDiameter>[^<]*</SustainerNozzleDiameter>", f"<SustainerNozzleDiameter>{diameter}</SustainerNozzleDiameter>", xml)


def variants(src, dst):
    os.makedirs(dst, exist_ok=True)
    for name in sorted(os.listdir(src)):
        if not name.endswith(".CDX1") or "_design" in name:
            continue
        xml = open(os.path.join(src, name)).read()
        open(os.path.join(dst, name), "w").write(xml)
        if "_" in name:
            continue
        stem = name[: -len(".CDX1")]
        write = lambda suffix, text: open(os.path.join(dst, f"{stem}-{suffix}.CDX1"), "w").write(text)
        noprot = xml
        for tag in ("LaunchLugDiameter", "LaunchLugLength", "RailGuideDiameter", "RailGuideHeight", "LaunchShoeArea"):
            noprot = zero(noprot, tag)
        if noprot != xml:
            write("noprot", noprot)
        thin = re.sub(r"<Thickness>[^<]*</Thickness>", "<Thickness>0.004</Thickness>", noprot)
        write("thin", thin)
        write("thinsmooth", thin.replace(ROUGH, SMOOTH))
        bare = re.sub(r"\s*<Fin>.*?</Fin>", "", noprot, flags=re.S)
        write("bare", bare)
        write("baresmooth", bare.replace(ROUGH, SMOOTH))
        boattail = re.search(r"<BoattailRearDiameter>([1-9][^<]*)</BoattailRearDiameter>", xml)
        base = boattail.group(1) if boattail else re.search(r"<BodyTube>.*?<Diameter>([^<]*)</Diameter>", xml, re.S).group(1)
        write("barefullnozzle", nozzle(bare, base))


# Fixture id -> the example file of RASAero II 1.0.2.0 it was transcribed from (`Documents/RASAero II/Examples`).
SUPERSONIC = {
    "proteus-6": "Proteus6.CDX1",
    "qu8k": "Qu8k.CDX1",
    "kinsel-a601": "Kinsel_P4935_A-601_Rocket.CDX1",
    "fmj-balls-005": "Full Metal Jacket1.CDX1",
    "fmj-black-rock-6": "Full Metal Jacket2.CDX1",
    "kline-rogers-l500": "L500Roc.CDX1",
    "dont-debate-this": "DontDebateThisN5800MinDia.CDX1",
    "torrent": "Torrent.CDX1",
}


def tag(xml, name, value):
    return re.sub(rf"<{name}>[^<]*</{name}>", f"<{name}>{value}</{name}>", xml)


def surface(xml, name):
    return re.sub(r"<Surface>[^<]*</Surface>", f"<Surface>{name}</Surface>", xml)


def supersonic(src, dst):
    """Each example file as it is (`<id>`), and variants of it that differ in one thing, so that a difference of two Aero Plots tables is one term of RASAero II's drag:

    `-t` all turbulent (the rest derive from it); `-t-noprot` no rail guides; then, all without rail guides: `-t-thin` fins 0.004 in thick, `-t-bare` no fins,
    `-t-barefullnozzle` no fins and a nozzle exit as wide as the base (power-off less power-on = base drag), `-t-nobt` no boat-tail, `-t-sharp` no nose bluntness,
    `-t-le0` / `-t-ler` leading-edge radius zero / 0.02 in, `-t-dw` `-t-sq` `-t-rounded` `-t-biconvex` the fin section, `-t-fx2` both hexagonal bevels twice as long,
    `-t-smooth` `-t-rough` and `-t-bare-smooth` `-t-bare-rough` zero roughness and Rough Camouflage Paint, `-t-nocan` the fin can as thin as the file allows.
    """
    os.makedirs(dst, exist_ok=True)
    for stem, name in SUPERSONIC.items():
        xml = open(os.path.join(src, name), encoding="utf-8", errors="replace").read()
        write = lambda suffix, text: open(os.path.join(dst, f"{stem}{suffix}.CDX1"), "w", encoding="utf-8").write(text)
        write("", xml)
        t = tag(xml, "Turbulence", "True")
        write("-t", t)
        noprot = t
        for name in ("LaunchLugDiameter", "LaunchLugLength", "RailGuideDiameter", "RailGuideHeight", "LaunchShoeArea"):
            noprot = zero(noprot, name)
        write("-t-noprot", noprot)
        write("-t-thin", tag(noprot, "Thickness", "0.004"))
        bare = re.sub(r"\s*<Fin>.*?</Fin>", "", noprot, flags=re.S)
        write("-t-bare", bare)
        boattail = re.search(r"<BoattailRearDiameter>([1-9][^<]*)</BoattailRearDiameter>", xml) or re.search(r"<RearDiameter>([1-9][^<]*)</RearDiameter>", xml)
        can = re.search(r"<FinCan>.*?<Diameter>([^<]*)</Diameter><InsideDiameter>([^<]*)</InsideDiameter>", re.sub(r">\s+<", "><", xml), re.S)
        base = boattail.group(1) if boattail else can.group(1) if can else re.search(r"<BodyTube>.*?<Diameter>([^<]*)</Diameter>", xml, re.S).group(1)
        write("-t-barefullnozzle", nozzle(bare, base))
        if boattail:
            nobt = re.sub(r"\s*<BoatTail>.*?</BoatTail>", "", zero(zero(noprot, "BoattailLength"), "BoattailRearDiameter"), flags=re.S)
            write("-t-nobt", nobt)
        if float(re.search(r"<BluntRadius>([^<]*)</BluntRadius>", xml).group(1)) > 0:
            write("-t-sharp", zero(noprot, "BluntRadius"))
        if float(re.search(r"<LERadius>([^<]*)</LERadius>", xml).group(1)) > 0:
            write("-t-le0", zero(noprot, "LERadius"))
        else:
            write("-t-ler", tag(noprot, "LERadius", "0.02"))
        for suffix, section in (("dw", "Double Wedge"), ("sq", "Square"), ("rounded", "Rounded"), ("biconvex", "Biconvex")):
            if f"<AirfoilSection>{section}<" not in xml:
                write(f"-t-{suffix}", tag(noprot, "AirfoilSection", section))
        if "<AirfoilSection>Hexagonal<" in xml:
            fx = [float(re.search(rf"<{k}>([^<]*)</{k}>", xml).group(1)) for k in ("FX1", "FX3")]
            write("-t-fx2", tag(tag(noprot, "FX1", 2 * fx[0]), "FX3", 2 * fx[1]))
        write("-t-smooth", surface(noprot, "Smooth (Zero Roughness)"))
        write("-t-rough", surface(noprot, "Rough Camouflage Paint"))
        write("-t-bare-smooth", surface(bare, "Smooth (Zero Roughness)"))
        write("-t-bare-rough", surface(bare, "Rough Camouflage Paint"))
        if can:
            thin_can = re.sub(r"(<FinCan>.*?<Diameter>)[^<]*(</Diameter>)", rf"\g<1>{float(can.group(2)) + 0.002:g}\g<2>", noprot, count=1, flags=re.S)
            write("-t-nocan", thin_can)


def data(template, dst):
    os.makedirs(dst, exist_ok=True)
    text = open(template).read()
    head, tail = text[: text.index("<NoseCone>")], text[text.index("<Surface>") :]
    tail = re.sub(r"<Comments>.*?</Comments>", "<Comments>training geometry with measured drag</Comments>", tail, flags=re.S)

    def fin_xml(f):
        return (
            f"<Fin><Count>{f['count']}</Count><Chord>{f['root']}</Chord><Span>{f['span']}</Span><SweepDistance>{f['sweep']}</SweepDistance>"
            f"<TipChord>{f['tip']}</TipChord><Thickness>{f['t']}</Thickness><LERadius>{f.get('ler', 0)}</LERadius><Location>{f['loc']}</Location>"
            f"<AirfoilSection>{f['section']}</AirfoilSection><FX1>0</FX1><FX3>0</FX3></Fin>"
        )

    def write(name, shape, nose, d, tube, boattail, fin, surface, exit_diameter=0.0):
        bl, br = boattail or (0, 0)
        xml = (
            f"<NoseCone><PartType>NoseCone</PartType><Length>{nose}</Length><Diameter>{d}</Diameter><Shape>{shape}</Shape><BluntRadius>0</BluntRadius>"
            f"<Location>0</Location><Color>Black</Color></NoseCone>"
            f"<BodyTube><PartType>BodyTube</PartType><Length>{tube}</Length><Diameter>{d}</Diameter><LaunchLugDiameter>0</LaunchLugDiameter>"
            f"<LaunchLugLength>0</LaunchLugLength><RailGuideDiameter>0</RailGuideDiameter><RailGuideHeight>0</RailGuideHeight><LaunchShoeArea>0</LaunchShoeArea>"
            f"<Location>{nose}</Location><Color>Black</Color><BoattailLength>{bl}</BoattailLength><BoattailRearDiameter>{br}</BoattailRearDiameter>"
            f"<BoattailOffset>0</BoattailOffset><Overhang>0</Overhang>{fin_xml(fin) if fin else ''}</BodyTube>"
        )
        if boattail:
            xml += (
                f"<BoatTail><PartType>BoatTail</PartType><Length>{bl}</Length><Diameter>{d}</Diameter><RearDiameter>{br}</RearDiameter>"
                f"<Location>{nose + tube}</Location><Color>Black</Color></BoatTail>"
            )
        t = nozzle(tail.replace(ROUGH, f"<Surface>{surface}</Surface>"), exit_diameter)
        open(os.path.join(dst, f"{name}.CDX1"), "w").write(head + xml + t)

    # Hart, NACA RM L52E06: 5 in ogive-cylinder of fineness 11, four fins 0.091 in thick with a rounded leading and a square trailing edge
    hart = dict(count=4, root=8.38, tip=1.38, span=7.0, sweep=7.0, t=0.091, loc=8.62, section="Square")
    body = ("Tangent Ogive", 17.5, 5.0, 37.56, None)
    write("reg-hart-finless", *body, None, "Polished")
    write("reg-hart-finless-fullnozzle", *body, None, "Polished", 5.0)
    write("reg-hart-finned", *body, hart, "Polished")
    write("reg-hart-finned-rounded", *body, dict(hart, section="Rounded"), "Polished")
    write("reg-hart-finned-thin", *body, dict(hart, t=0.004), "Polished")
    # Arcas half-scale models, NASA TN D-4013 (the fins at the end of the tube: RASAero II has none on a boat-tail)
    arcas = dict(count=4, root=3.38, tip=2.165, span=2.103, sweep=1.215, t=0.123, loc=3.38, section="Double Wedge")
    for model, tube in (("short", 28.54), ("long", 41.09)):
        body = ("Tangent Ogive", 10.6, 2.25, tube, (1.81, 1.47))
        write(f"reg-arcas-{model}-nofins", *body, None, "Polished")
        write(f"reg-arcas-{model}-nofins-fullnozzle", *body, None, "Polished", 1.47)
        write(f"reg-arcas-{model}-fins", *body, arcas, "Polished")
    # Violent Agreement, I216
    body = ("Von Karman Ogive", 9.5, 1.6, 17.0, (0.4, 1.4))
    va = dict(count=3, root=3.7, tip=0.8, span=1.53, sweep=2.7, t=0.07, ler=0.02, loc=3.7, section="Biconvex")
    write("reg-va-nofins", *body, None, "Smooth (Zero Roughness)")
    write("reg-va-nofins-fullnozzle", *body, None, "Smooth (Zero Roughness)", 1.4)
    write("reg-va-fins", *body, va, "Smooth (Zero Roughness)")
    # HMC Madcow Adventurer (fixture hmc-adventurer-2022-j530-a): the fins' trailing edge is 1.1875 in ahead of the tail cone
    body = ("Von Karman Ogive", 13.2, 2.2638, 52, (1.5, 1.844))
    adv = dict(count=3, root=9.0625, tip=1.845, span=3.0695, sweep=6.1697, t=0.093, loc=10.25, section="Rounded")
    finishes = {"s0": "Smooth (Zero Roughness)", "pol": "Polished", "sp": "Smooth Paint", "cp": "Camouflage Paint", "rcp": "Rough Camouflage Paint"}
    for key, surface in finishes.items():
        write(f"adv-{key}", *body, adv, surface)
    for key in ("s0", "cp", "rcp"):
        write(f"adv-{key}-bare", *body, None, finishes[key])
        write(f"adv-{key}-thin", *body, dict(adv, t=0.004), finishes[key])
    write("adv-rcp-bare-fullnozzle", *body, None, finishes["rcp"], 1.844)


def collect(dirs):
    print("label,mach,cd_power_off,cd_power_on")
    for d in dirs:
        for name in sorted(os.listdir(d)):
            if not name.endswith(".csv"):
                continue
            for r in csv.DictReader(open(os.path.join(d, name))):
                m = round(float(r["Mach"]) * 100)
                if float(r["Alpha"]) == 0 and 5 <= m <= 200 and (m % 5 == 0 or 85 <= m <= 110):
                    print(f"{name[:-4]},{m / 100:.2f},{float(r['CD Power-Off']):.5f},{float(r['CD Power-On']):.5f}")


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) == 3 and args[0] == "variants":
        variants(args[1], args[2])
    elif len(args) == 3 and args[0] == "data":
        data(args[1], args[2])
    elif len(args) == 3 and args[0] == "supersonic":
        supersonic(args[1], args[2])
    elif len(args) >= 2 and args[0] == "collect":
        collect(args[1:])
    else:
        sys.exit(__doc__)
