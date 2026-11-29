# Assemblies and the library

An **assembly** is a reusable group of parts: an avionics bay, a booster stage, a set of fins on a tube. Select parts and use
**Edit > Group** (**Ctrl/Cmd+G**; **Shift+Ctrl/Cmd+G** ungroups). The group becomes one definition with one or more placed
instances.

* An instance behaves as one thing: selecting any member selects the whole instance, you move it by dragging, and its members
  cannot be edited in place (the status strip says `Part of <name>. Ungroup to edit.`). Double-click opens one member read-only.
* The **shelf** at the foot of the parts bin lists the definitions of the open document (`This rocket`, with how many instances
  are placed) and of your library (`Library`). Drag a tile onto the rocket to place another instance. Dropping a carried part
  or instance on the shelf saves it as an assembly.
* The tile menu (right-click) has *Update*, *Edit*, *Rename*, *Duplicate as new assembly*, *Add to my library* and *Delete*
  (disabled while instances use the definition).
* **Edit** opens the assembly as a document of its own in a second Bowshock window; Save writes the `.bowasm` file.

## The library

The library is a folder of `.bowasm` files, one per assembly, at `~/.config/bowshock/assemblies/` (override with
`BOWSHOCK_ASSEMBLIES_DIR`). Grouping writes the definition there. When the library holds a newer version of an assembly your
rocket uses, its tile is marked `update` and *Update* brings the rocket up to it as one undo step. **File > Import assemblies...**
copies `.bowasm` files into the library. A file that cannot be read is skipped and counted, never fatal. Files are written
atomically, so a second window scanning the folder never sees half a file.

A headless `bowshock drive` run keeps no library unless `BOWSHOCK_ASSEMBLIES_DIR` names one, so scripts never write into yours.
