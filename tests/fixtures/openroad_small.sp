* Netlist for VDD
* Resistive network
Rgrid Node_met5_0_0 ITermNode_met4_100_200 R=2.000000e+00
Rterm ITermNode_met4_100_200 BPinNode_met5_200_300 R=4.000000e+00
* Sinks
Iload ITermNode_met4_100_200 0 DC 1.234e-03
* Sources
Vstrap BPinNode_met5_200_300 0 DC 1.800000e+00
Vstrap_duplicate BPinNode_met5_200_300 0 DC 1.800000e+00
* Footer
.OPTION NUMDGT=6
.OP
.SAVE TYPE=IC FILE=compare.ic
.END
