//! unit tests for sverilogparse

use sverilogparse::*;

const VERILOG_SIMPLE: &str = include_str!("simple.v");
const VERILOG_NOT_CONNECTED: &str = include_str!("not_connected.v");

#[test]
fn test_simple() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_SIMPLE).expect("parse error");
    println!("Parsed is: {parsed:?}");
    println!("Restructure: \n{parsed}");
    assert_eq!(
        format!("{parsed}"),
        "\
module simple(inp1, inp2, ispd_clk, out);
  input inp1;
  input inp2;
  input ispd_clk;
  output out;
  wire n1;
  wire n2;
  wire inp1;
  wire inp2;
  wire ispd_clk;
  wire out;

  na02s01 u1(.a(inp1), .b(inp2), .o(n1));
  ms00f80 f1(.d(n1), .ck(ispd_clk), .o(n2));
  in01s01 u2(.a(n2), .o(out));
endmodule
"
    );
}

const VERILOG_VECTOR: &str = include_str!("vector.v");

#[test]
fn test_vector() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_VECTOR).expect("parse error");
    println!("Restructure: \n{parsed}");
    assert_eq!(format!("{parsed}"), "\
module aes256(VGND, VPWR, clk, key, out, state);
  input VGND;
  input VPWR;
  input clk;
  input [255:0] key;
  output [127:0] out;
  inout [127:0] state;
  wire [255:0] long_wire;

  assign long_wire = {128'b11011110101011011011xxxxxxxx1111000100111000001111000000100110100101100000011000001000001110110000101101001111100100100001001101, 128'b11111100110000100100011010101000001100100001001011100101101101100101101110110000111011101101100100010010111111010010101110011010};
  anothercell x(.in({key[32:1], 4'bxx01, 3'b01z, state}), .out(out));
endmodule
");
}

const VERILOG_ASSIGN: &str = include_str!("assign.v");

#[test]
fn test_assign() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_ASSIGN).expect("parse error");
    println!("Restructure: \n{parsed}");
    assert_eq!(
        format!("{parsed}"),
        "\
module xyz(x, y, z);
  input [3:0] x;
  input y;
  output [4:0] z;
  wire [1:0] a;
  wire b;

  assign z = {x, y};
  assign z[3:1] = {x, y};
  assign z[3:1] = {x, y};
  assign z[4] = 1'b1;
  assign z[3:1] = {x, y};
  assign z[3:1] = {x, y};
  assign z = {x[1:0], y};
  assign z[2:0] = {x[1:0], y};
  assign {a, b} = {x, y};
  assign {a, b} = {x, y};
endmodule
"
    );
}

const VERILOG_PORTDEF: &str = include_str!("portdef.v");

#[test]
fn test_portdef() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_PORTDEF).expect("parse error");
    println!("Restructure: \n{parsed}");
    assert_eq!(format!("{parsed}"), "\
module portdef_test_pulpino_top(clk, rst_n, clk_sel_i, clk_standalone_i, testmode_i, fetch_enable_i, scan_enable_i, spi_clk_i, spi_cs_i, spi_mode_o, uart_rx, uart_rts, uart_dtr, uart_cts, uart_dsr, gpio_in, gpio_out, gpio_dir, .gpio_padcfg({\\gpio_padcfg[31][5] , \\gpio_padcfg[30][3] , \\gpio_padcfg[30][2] , \\gpio_padcfg[30][1] }), \\masters[1].w_last );

  TIEHBWP7T35P140 U5(.Z(\\masters[1].w_last ));
  TIELBWP7T35P140 U6(.ZN(net44357));
endmodule
");
}

const VERILOG_NOT_EXPR: &str = include_str!("not_expr.v");

#[test]
fn test_not_expr() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_NOT_EXPR).expect("parse error");
    println!("Parsed is: {parsed:?}");
    println!("Restructure: \n{parsed}");
    assert_eq!(
        format!("{parsed}"),
        "\
module not_test(a, b, c, d, e);
  input a;
  output b;
  input [3:0] c;
  output [3:0] d;
  output e;
  wire a;
  wire b;
  wire [3:0] c;
  wire [3:0] d;
  wire e;

  assign b = ~(a);
  assign d = ~(c);
  assign e = ~(escaped_name);
endmodule
"
    );
}

const VERILOG_ANSI_PORTS: &str = include_str!("ansi_ports.v");

#[test]
fn test_ansi_ports() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_ANSI_PORTS).expect("parse error");
    println!("Restructure: \n{parsed}");
    // Each ANSI-declared port emits both a port-list entry (just
    // the name) and a synthesized wire def, in declaration order.
    // Display reformats to non-ANSI for consistency with the
    // crate's existing emission shape.
    assert_eq!(
        format!("{parsed}"),
        "\
module ansi_ports_test(CLK, CEN, GWEN, WEN, A, D_BIT, D, Q);
  input CLK;
  input CEN;
  input GWEN;
  input [7:0] WEN;
  input [9:0] A;
  input D_BIT;
  input [7:0] D;
  output [7:0] Q;

endmodule
"
    );
}

const VERILOG_SIGNED: &str = include_str!("signed.v");

/// `signed` is dropped, but not from the start of a name.
#[test]
fn test_signed() {
    let parsed = SVerilog::parse_str(VERILOG_SIGNED).expect("parse error");
    assert_eq!(
        format!("{parsed}"),
        "\
module signed_test(a, b, signed_c, d);
  input [3:0] a;
  input b;
  output signed_c;
  output [1:0] d;
  wire [3:0] e;
  wire f;
  wire g;
  wire signed_h;

endmodule
"
    );
}

#[test]
fn test_allow_not_connected() {
    let parsed = SVerilog::parse_str(VERILOG_NOT_CONNECTED).expect("parse error");
    println!("Parsed is: {parsed:?}");
    println!("Restructure: \n{parsed}");
    assert_eq!(
        format!("{parsed}"),
        "\
module simple(inp1, inp2, ispd_clk, out);
  input inp1;
  input inp2;
  input ispd_clk;
  output out;
  wire n1;
  wire n2;
  wire inp1;
  wire inp2;
  wire ispd_clk;
  wire out;

  na02s01 u1(.a(inp1), .b(inp2), .o(n1));
  ms00f80 f1(.d(n1), .ck(ispd_clk), .o(n2));
  in01s01 u2(.a(n2));
endmodule
"
    );
}

const VERILOG_ATTRIBUTES: &str = include_str!("attributes.v");

#[test]
fn test_src_attribute() {
    clilog::init_stdout_simple_trace();
    let parsed = SVerilog::parse_str(VERILOG_ATTRIBUTES).expect("parse error");
    println!("Parsed is: {parsed:?}");
    let (_, m) = &parsed.modules[0];
    let by_name = |n: &str| {
        m.cells
            .iter()
            .find(|c| c.cell_name == n)
            .unwrap_or_else(|| panic!("no cell {n}"))
    };

    // `(* src = ... *)` on its own line is captured onto the cell.
    assert_eq!(by_name("g1").src.as_deref(), Some("prov.v:5.10-5.25"));
    // `src` need not be the first attribute in a multi-attribute block.
    assert_eq!(by_name("g2").src.as_deref(), Some("prov.v:6.3-6.18"));
    // a cell with no `(* src *)` carries no provenance.
    assert_eq!(by_name("g3").src, None);

    // Round-trip: format -> parse preserves `src` on every cell.
    let reparsed =
        SVerilog::parse_str(&format!("{parsed}")).expect("round-trip parse error");
    let (_, rm) = &reparsed.modules[0];
    for c in &m.cells {
        let rc = rm
            .cells
            .iter()
            .find(|x| x.cell_name == c.cell_name)
            .unwrap_or_else(|| panic!("cell {} lost in round-trip", c.cell_name));
        assert_eq!(
            rc.src, c.src,
            "src mismatch after round-trip for cell {}",
            c.cell_name
        );
    }
}

/// RTL and unusual netlists give an error, which the caller can report.
#[test]
fn unsupported_syntax_is_an_error() {
    let parse = |body: &str| SVerilog::parse_str(&format!("module t(a, b);\n{body}\nendmodule\n"));
    for body in [
        "assign b = {a[0], ~a[1]};",
        "assign b = {a[0], {2{~a[1]}}};",
        "assign ~b = a;",
        "INV g(.A(~a), .Y(b));",
        "INV g(.A((~a)), .Y(b));",
        "assign b = 99999999999999999999;",
        "wire [99999999999999999999:0] w;",
        "assign b = 4'dx;",
        "assign b = 4'd1x;",
        "assign b = 0'b0;",
        "assign b = 2'b00x1;",
        "assign b = 4'b2;",
        // A character of several bytes across the end of the quoted source, at any offset.
        "always @(posedge clk) q <= d; // ééééééééééééééééééééééé",
        "always @(posedge clk)  q <= d; // ééééééééééééééééééééééé",
    ] {
        assert!(parse(body).is_err(), "{body}");
    }
    let value = |body: &str| format!("{:?}", parse(body).unwrap().modules[0].1.assigns[0].rhs);
    assert_eq!(value("assign b = ~(~a);"), value("assign b = a;"));
    assert_eq!(value("assign b = ~~~a;"), value("assign b = ~a;"));
    assert_eq!(value("assign b = 4'b0X1Z;"), value("assign b = 4'b0x1z;"));
}
