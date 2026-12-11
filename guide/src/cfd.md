# CFD (experimental)

Bowshock can replace its engineering drag and stability model with tables solved by computational fluid dynamics (CFD). **This is
experimental:** it is not in the installers, its results have known limits ([Validation](library/validation.md)), and it will change
as the solver matures. Treat CFD numbers as a cross-check on the engineering model, not a replacement for it.

## Switching it on

CFD needs a build with the `cfd` feature:

```sh
cargo run --release -p bowshock --features cfd
```

Then tick **Preferences > Experimental > CFD**. Until then the CFD controls stay hidden.

Rockets that hold CFD tables open and save the same in any build.

## What it does

With CFD on, Analyze has a **CFD table** method and Simulate a **CFD table** drag source. A solve computes, one Mach number at a time
in the background:

- the drag at zero angle of attack (axisymmetric RANS, fully turbulent), and
- the normal force and centre of pressure at angle of attack (3D Euler).

Fins are added empirically, not solved. The table is stored in the rocket file. **Quick** solves on a coarse grid, **Refine** on a
finer one; **Re-solve** brings a table up to date after you change the rocket. **Flow field** shows the solved flow (Mach number,
pressure, schlieren).

## Where it runs

**Preferences > Compute** lists the machines that can solve: this computer, and remote GPU machines you add over SSH. Every machine
that is switched on takes the next Mach number when it is free. Without a usable GPU the solver falls back to the CPU, which is much
slower.
