# Assemblies and the library

An **assembly** is a group of parts you reuse: an avionics bay, a fin can, a booster stage. Select the parts and choose
**Edit > Group** (**Cmd/Ctrl+G**); **Shift+Cmd/Ctrl+G** ungroups.

- An assembly placed in a rocket behaves as one piece: clicking any part of it selects the whole, and you move it by dragging. To
  change its parts, ungroup it, or edit the assembly itself (below).
- The **shelf** at the foot of the parts bin lists the assemblies in this rocket and those in your library. Drag one onto the rocket
  to place another copy. Drop a part or a selection you are holding onto the shelf to save it as an assembly.
- Right-click an assembly on the shelf for **Update**, **Edit**, **Rename**, **Duplicate as new assembly**, **Add to my library**
  and **Delete**.
- **Edit** opens the assembly in a second window as a document of its own. Its inspector has a **Publisher** section (maker, part
  number, link, price, licence, what it fits) for assemblies you share.

## The library

Your library is a folder of `.bowasm` files, one per assembly (see [Files](files.md#where-bowshock-keeps-things)). When the library
has a newer version of an assembly your rocket uses, its tile is marked **update**; **Update** brings the rocket up to date in one
undo step.

**File > Import > Assemblies…** copies `.bowasm` files into your library, and opening or double-clicking a `.bowasm` adds it too. A
manufacturer can publish an avionics bay or a fin can this way, ready to drop into a design.
