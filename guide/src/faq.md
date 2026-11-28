# FAQ and troubleshooting

## Where are my settings, motors and assemblies?

Under `~/.config/bowshock/`; **Preferences > Storage** opens each folder. See
[Import and export](import-export.md#where-your-data-lives).

## A motor in my imported design is not found

`bowshock import` and the import warnings list each motor and whether the bundled database or your motors folder has it. The app
looks up missing motors on ThrustCurve.org when a document loads (exactly one match is accepted), so offline you can drop the motor's
`.eng` file in `~/.config/bowshock/motors/`.

## The CFD controls are missing

You need both a build with `--features cfd` and **Preferences > Experimental > CFD** ticked: [CFD](cfd.md).

## A flight result looks faint

It is stale: the rocket or the flight's conditions changed since it was flown. Run it again (**F5**).

## Landing drift or descent looks too simple

Descent and drift modelling is simpler than ascent. The known gaps and a plan are in
[docs/research/descent-and-drift.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/research/descent-and-drift.md).

## The app or a CFD run hangs at exit on Linux with an NVIDIA driver

A driver bug seen with a process that used the GPU; the results are already written. See the
[library FAQ](library/faq.md#the-program-hangs-or-crashes-when-it-exits).

## Questions about the `bowshock-core` library

[Library FAQ](library/faq.md).
