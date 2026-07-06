use compact_str::CompactString;
use netlistdb::*;
use std::fs;

/// WS-B B1: a `(* src = ... *)`-annotated netlist must expose per-cell RTL
/// source locations on `NetlistDB.cell_src`, parallel to the cell arrays, and
/// leave un-annotated cells (and the top cell) as `None`.
#[test]
fn provenance() {
    clilog::init_stdout_simple_trace();

    let verilog = fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/provenance.v"))
        .expect("unable to read provenance.v");

    let directions = |r#macro: &CompactString, pin: &CompactString, pinwidth: Option<isize>| {
        assert_eq!(pinwidth, None);
        use Direction::*;
        match (r#macro.as_str(), pin.as_str()) {
            ("na02s01", "o") => O,
            ("in01s01", "o") => O,
            _ => I,
        }
    };

    let db: NetlistDB = NetlistDB::from_sverilog_source(&verilog, None, &directions).unwrap();

    // `cell_src` is parallel to the cell arrays.
    assert_eq!(db.cell_src.len(), db.num_cells);
    assert_eq!(db.cell_src.len(), db.celltypes.len());
    // the top-level cell (index 0) has no source location.
    assert_eq!(db.cell_src[0], None);

    let src_of = |leaf: &str| -> Option<&str> {
        let id = db
            .cellnames
            .iter()
            .position(|h| h.cur == leaf)
            .unwrap_or_else(|| panic!("no cell named {leaf}"));
        db.cell_src[id].as_deref()
    };

    // g1 carried `(* src *)`; g2 did not.
    assert_eq!(src_of("g1"), Some("prov.v:10.3-10.34"));
    assert_eq!(src_of("g2"), None);
}
