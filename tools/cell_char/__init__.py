"""Transistor-level current curves for any library cell (CPU droop step 5).

See docs/development/cpu-droop-step5-design.md. The modules build ngspice decks
from a cell's Liberty description and transistor netlist, read the results,
store each event class's curves on a slew x load grid, and compare curves with
the accepted model's error limits.
"""
