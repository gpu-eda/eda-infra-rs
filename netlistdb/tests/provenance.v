// Annotated gate-level netlist for WS-B B1: NetlistDB must carry the
// per-cell `(* src = "file:line" *)` provenance from sverilogparse through
// flattening into `cell_src`. `g1` carries src; `g2` does not.
(* top = 1 *)
module prov(a, b, o);
  input a;
  input b;
  output o;
  wire n1;
  (* src = "prov.v:10.3-10.34" *)
  na02s01 g1 (.a(a), .b(b), .o(n1));
  in01s01 g2 (.a(n1), .o(o));
endmodule
