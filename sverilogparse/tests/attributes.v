// Hand-annotated netlist exercising Yosys `(* src = "file:line" *)` source
// provenance capture (WS-B B0). Mirrors what `write_verilog` emits without
// `-noattr`: the src attribute on its own line above each cell. Also exercises
// module-, wire-, and non-src cell-attributes, which must be tolerated (and,
// except for cell `src`, discarded).
(* top = 1, src = "prov.v:4.1-18.10" *)
module prov(a, b, c, y);
  input a;
  input b;
  input c;
  output y;
  wire n1;
  wire n2;
  (* src = "prov.v:5.10-5.25" *)
  AND2 g1 (.A(a), .B(b), .Y(n1));
  (* keep = 32'd1, src = "prov.v:6.3-6.18" *)
  XOR2 g2 (.A(n1), .B(c), .Y(n2));
  BUF g3 (.A(n2), .Y(y));
  (* keep *)
  wire n3;
endmodule
