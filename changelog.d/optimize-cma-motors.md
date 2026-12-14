+++
category = "changes"
area = "analyze"
+++

Optimize polishes with CMA-ES instead of Nelder-Mead, and a motor search flies every fitting motor first, then searches the dimensions for the best few. On the L1 example, the top speed found with a motor search rose from 396 to 564 m/s for the same 1000 designs. The plot's vertical axis now follows the goal (top speed, margin, drift or mass) instead of always showing apogee.
