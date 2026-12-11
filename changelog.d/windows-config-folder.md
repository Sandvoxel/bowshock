+++
category = "bug-fixes"
area = "general"
+++

On Windows, Bowshock now keeps its settings, assembly library, downloaded motors and crash-recovery files in `%USERPROFILE%\.config\bowshock`; before, it found no home folder there and kept none of them.
