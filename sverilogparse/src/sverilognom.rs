use super::*;
use nom::{
    branch::alt,
    bytes::complete::{is_not, tag, take_till, take_till1, take_until},
    // we do not plan to stream verilog. so we
    // only include completes.
    character::complete::{char, digit1, multispace0, one_of, satisfy},
    character::{is_alphanumeric, is_hex_digit},
    combinator::{cut, map, map_opt, not, opt, recognize, value, verify},
    multi::{fold_many0, many0, many0_count, separated_list0},
    sequence::{delimited, pair, preceded, terminated, tuple},
    IResult,
};
use std::fmt;
use std::{num::NonZeroUsize, str::FromStr};

fn u82str_unsafe(i: &[u8]) -> &str {
    unsafe { std::str::from_utf8_unchecked(i) }
}

/// comment: starts with // and ends with a line.
/// do not use streaming operators here.
/// performance critical.
///
/// Note: `(* ... *)` attributes are deliberately **not** consumed here — they
/// carry `src` source provenance and are captured explicitly at the leading
/// edge of each declaration/instantiation (see [leading_attributes]). A
/// bare `(` that is not an attribute (e.g. an expression paren) breaks the
/// loop as before, so expression parsing is unaffected.
pub fn skip_whitespace_and_comment(mut i: &[u8]) -> IResult<&[u8], ()> {
    (i, _) = multispace0(i)?;
    while i.len() > 0 && i[0] == b'/' {
        i = match value(
            (),
            tuple((
                char('/'),
                alt((
                    value((), pair(char('/'), is_not("\r\n"))),
                    value((), tuple((char('*'), take_until("*/"), tag("*/")))),
                )),
            )),
        )(i) as IResult<&[u8], ()>
        {
            Ok((i, ())) => i,
            Err(_) => break,
        };
        (i, _) = multispace0(i)?;
    }
    Ok((i, ()))
}

/// True for characters allowed inside a bare (non-escaped) identifier or an
/// attribute key: alphanumerics plus `_` and `$`. Shared by [ident] and
/// [attr_key] so the two cannot drift.
fn is_ident_char(c: u8) -> bool {
    is_alphanumeric(c) || c == b'_' || c == b'$'
}

/// The name of an attribute key (`src`, `keep`, `fully_defined`, ...).
fn attr_key(i: &[u8]) -> IResult<&[u8], &[u8]> {
    take_till1(|c| !is_ident_char(c))(i)
}

/// An attribute value: a double-quoted string (inner bytes returned, Yosys
/// `src` values contain no embedded quotes) or a bare token (e.g. `32'd1`).
fn attr_value(i: &[u8]) -> IResult<&[u8], &[u8]> {
    alt((
        delimited(char('"'), take_till(|c| c == b'"'), char('"')),
        take_till1(|c: u8| c == b',' || c.is_ascii_whitespace()),
    ))(i)
}

/// Given the body between `(*` and `*)`, return the `src` attribute's string
/// value if the block declares one. Scans the comma-separated `key [= value]`
/// list one pair at a time and stops at the first `src = "..."`; other keys are
/// skipped. Short-circuiting avoids allocating a `Vec` of every pair on what is,
/// for Yosys output, a per-cell hot path.
fn extract_src_attr(mut body: &[u8]) -> Option<CompactString> {
    loop {
        let (rest, key) = delimited(multispace0, attr_key, multispace0)(body).ok()?;
        let (rest, val): (&[u8], Option<&[u8]>) = opt(preceded(
            pair(char('='), multispace0),
            terminated(attr_value, multispace0),
        ))(rest)
        .ok()?;
        if key == b"src" {
            if let Some(v) = val {
                return Some(CompactString::from(u82str_unsafe(v)));
            }
        }
        // Advance past the comma to the next `key [= value]`, or stop.
        let comma: IResult<&[u8], char> = char(',')(rest);
        match comma {
            Ok((next, _)) => body = next,
            Err(_) => return None,
        }
    }
}

/// Consume the whitespace, comments, and `(* ... *)` attribute block(s) that
/// precede a declaration/instantiation, returning the value of the `src`
/// attribute if any block declares one (first wins). Unlike the generic
/// [ws]/whitespace skipper this does not silently drop the attributes — it
/// inspects them for `src` provenance. When there is no attribute it just skips
/// leading whitespace and returns `None`.
///
/// Note: because [skip_whitespace_and_comment] no longer treats `(* ... *)` as
/// whitespace, attributes are only accepted where this is called (module
/// declaration, port items, and module-body items) — the positions Yosys/DC
/// structural netlists actually emit them. This narrows accepted input versus
/// the crate's earlier "attributes silently ignored anywhere" behaviour.
fn leading_attributes(i: &[u8]) -> IResult<&[u8], Option<CompactString>> {
    let (mut i, ()) = skip_whitespace_and_comment(i)?;
    let mut src = None;
    loop {
        let block: IResult<&[u8], &[u8]> =
            delimited(tag("(*"), take_until("*)"), tag("*)"))(i);
        let (rest, body) = match block {
            Ok(v) => v,
            Err(_) => break,
        };
        if src.is_none() {
            src = extract_src_attr(body);
        }
        (i, _) = skip_whitespace_and_comment(rest)?;
    }
    Ok((i, src))
}

/// a higher-order parser transforming a parser to one that
/// eats up all spaces.
pub fn ws<'a, F, O>(inner: F) -> impl FnMut(&'a [u8]) -> IResult<&'a [u8], O>
where
    F: FnMut(&'a [u8]) -> IResult<&'a [u8], O>,
{
    delimited(
        skip_whitespace_and_comment,
        inner,
        skip_whitespace_and_comment,
    )
}

/// Parse an identifier.
fn ident(i: &[u8]) -> IResult<&[u8], CompactString> {
    map(
        alt((
            preceded(
                char('\\'),
                cut(take_till1(|c| {
                    c == b'\n' || c == b'\r' || c == b' ' || c == b'\t'
                })),
            ),
            recognize(pair(
                satisfy(|c| c.is_alphabetic() || c == '_'),
                take_till(|c| !is_ident_char(c)),
            )),
        )),
        |s| CompactString::from(u82str_unsafe(s)),
    )(i)
}

fn int(input: &[u8]) -> IResult<&[u8], isize> {
    map_opt(recognize(preceded(opt(char('-')), digit1)), |i| {
        isize::from_str(u82str_unsafe(i)).ok()
    })(input)
}

fn uint(input: &[u8]) -> IResult<&[u8], usize> {
    map_opt(recognize(digit1), |i| {
        usize::from_str(u82str_unsafe(i)).ok()
    })(input)
}

/// parses a constant literal.
/// if the width of the constant exceeds 128, it will be split to multiple
/// 128-bit entries.
fn literal(i: &[u8]) -> IResult<&[u8], Vec<WirexprBasic>> {
    map_opt(
        tuple((
            uint,
            char('\''),
            one_of("bBoOdDhH"),
            take_till1(|c| {
                !is_hex_digit(c) && c != b'_' && c != b'x' && c != b'X' && c != b'z' && c != b'Z'
            }),
        )),
        |(width, _, radix, hexint)| {
            use awint::ExtAwi;
            let hexint = &hexint.to_ascii_lowercase()[..];
            let width_nonzero = NonZeroUsize::new(width)?;
            let radix = match radix {
                'b' | 'B' => 2,
                'o' | 'O' => 8,
                'd' | 'D' => 10,
                'h' | 'H' => 16,
                _ => unreachable!(),
            };

            let has_xz = hexint.iter().any(|c| matches!(*c, b'x' | b'z'));
            let (mut value, mut is_xz) = if !has_xz {
                (
                    ExtAwi::from_bytes_radix(None, hexint, radix, width_nonzero).ok()?,
                    ExtAwi::zero(width_nonzero),
                )
            } else {
                // we need to decode the x/z into is_xz bits.
                // also we need to expand the highest-digit if it is x or z.
                let (radix_full_char, radix_bits) = match radix {
                    // Valid Verilog only as a single digit, which netlists don't use.
                    10 => return None,
                    2 => (b'1', 1),
                    8 => (b'7', 3),
                    16 => (b'f', 4),
                    _ => unreachable!(),
                };
                let full_ndigits = (width + radix_bits - 1) / radix_bits;
                let mut tmp_value = vec![b'0'; full_ndigits];
                let mut tmp_is_xz = vec![b'0'; full_ndigits];
                let full_width_nonzero = NonZeroUsize::new(full_ndigits * radix_bits).unwrap();

                let mut pos = full_ndigits;
                for i in (0..hexint.len()).rev() {
                    let (d_value, d_is_xz) = match hexint[i] {
                        b'_' => continue,
                        b'x' => (b'0', radix_full_char),
                        b'z' => (radix_full_char, radix_full_char),
                        num @ _ => (num, b'0'),
                    };
                    pos = pos.checked_sub(1)?; // more digits than the width
                    tmp_value[pos] = d_value;
                    tmp_is_xz[pos] = d_is_xz;
                }
                if pos != 0 && tmp_is_xz[pos] == radix_full_char {
                    for i in 0..pos {
                        tmp_value[i] = tmp_value[pos];
                        tmp_is_xz[i] = tmp_is_xz[pos];
                    }
                }
                let value =
                    ExtAwi::from_bytes_radix(None, &tmp_value, radix, full_width_nonzero).ok()?;
                let is_xz =
                    ExtAwi::from_bytes_radix(None, &tmp_is_xz, radix, full_width_nonzero).ok()?;
                (value, is_xz)
            };

            let n_u128s = (width + 127) / 128;
            let mut ret = Vec::with_capacity(n_u128s);
            for i in 0..n_u128s {
                use std::num::Wrapping;
                let w = (width - i * 128).min(128);
                let mask = ((Wrapping(!0u128) << (128 - w)) >> (128 - w)).0;
                ret.push(WirexprBasic::Literal(
                    w,
                    value.to_u128() & mask,
                    is_xz.to_u128() & mask,
                ));
                if i + 1 != n_u128s {
                    value.lshr_(128).unwrap();
                    is_xz.lshr_(128).unwrap();
                }
            }
            ret.reverse();
            Some(ret)
        },
    )(i)
}

fn wirexpr(i: &[u8]) -> IResult<&[u8], Wirexpr> {
    use Wirexpr::*;
    use WirexprBasic::*;
    alt((
        // unary NOT: ~wirexpr
        map(
            preceded(ws(char('~')), cut(wirexpr)),
            |inner| match inner {
                Not(twice) => *twice,
                inner => Not(Box::new(inner)),
            },
        ),
        // parenthesized expression: (expr)
        delimited(ws(char('(')), cut(wirexpr), ws(char(')'))),
        // ident[int:int]
        map(
            pair(
                ws(ident),
                cut(opt(delimited(
                    char('['),
                    pair(ws(int), opt(preceded(char(':'), ws(int)))),
                    char(']'),
                ))),
            ),
            |(name, o)| {
                Basic(match o {
                    None => Full(name),
                    Some((l, None)) => SingleBit(name, l),
                    Some((l, Some(r))) => Slice(name, SVerilogRange(l, r)),
                })
            },
        ),
        // literal
        map(literal, |mut l| {
            if l.len() == 1 {
                Basic(l.swap_remove(0))
            } else {
                Concat(l)
            }
        }),
        // concat. An error if there's an inversion in it, which `Concat` can't hold.
        map_opt(
            delimited(
                ws(char('{')),
                separated_list0(char(','), ws(cut(wirexpr))),
                ws(char('}')),
            ),
            |ws| {
                let mut v = Vec::new();
                for mut w in ws {
                    match w {
                        Basic(basic) => v.push(basic),
                        Concat(ref mut v2) => v.append(v2),
                        Not(_) => return None,
                    }
                }
                Some(Concat(v))
            },
        ),
    ))(i)
}

/// An expression without an inversion. Only the right side of an `assign` can have one,
/// because that's the only place where `netlistdb` makes an inverter for it.
fn wirexpr_without_not(i: &[u8]) -> IResult<&[u8], Wirexpr> {
    verify(wirexpr, |expr| !matches!(expr, Wirexpr::Not(_)))(i)
}

fn portdef(i: &[u8]) -> IResult<&[u8], SVerilogPortDef> {
    use SVerilogPortDef::*;
    alt((
        map(ident, |name| Basic(name)),
        map(
            pair(
                preceded(ws(char('.')), cut(ident)),
                delimited(ws(char('(')), cut(wirexpr_without_not), ws(char(')'))),
            ),
            |(name, expr)| Conn(name, expr),
        ),
    ))(i)
}

/// One item from a module header port list.
///
/// `Legacy` covers the historical Verilog-1995 forms the original
/// `portdef` parser handled: a bare port name (`CLK`) or a
/// connection-style `.name(expr)` re-mapping.
///
/// `Ansi` covers the Verilog-2001 ANSI form
/// `input [7:0] WEN` / `output Q` / `inout VDD` — where the port
/// declaration carries its direction and (optional) bus width
/// inline rather than as a separate body-level `input/output`
/// declaration. The dominant shape in modern third-party IP
/// blackbox.v files.
///
/// Each ANSI-declared port carries both a port-list entry (just
/// the name) AND a synthesized wire def, reconciled by `module()`.
enum PortItem {
    Legacy(SVerilogPortDef),
    Ansi {
        name: CompactString,
        typ: WireDefType,
        width: Option<SVerilogRange>,
    },
}

/// Skip `signed` in a declaration. It says how to do arithmetic on the net, and a
/// structural netlist does none. Yosys writes it for ports that are signed in the RTL.
fn skip_signed(i: &[u8]) -> IResult<&[u8], ()> {
    let keyword = terminated(tag("signed"), not(take_till1(|c| !is_ident_char(c))));
    value((), opt(ws(keyword)))(i)
}

/// Parse one entry from the module header port list.
///
/// Tries the ANSI form first (since `input`/`output`/`inout` are
/// keywords that disambiguate from any legitimate bare-identifier
/// port name), then falls back to the legacy `portdef`.
fn port_item(i: &[u8]) -> IResult<&[u8], PortItem> {
    use WireDefType::*;
    // Skip any per-port `(* ... *)` attributes (the generic whitespace skipper
    // no longer eats them). Port-level provenance is not retained.
    let (i, _) = leading_attributes(i)?;
    let ansi = map(
        tuple((
            ws(alt((
                value(Input, tag("input")),
                value(Output, tag("output")),
                value(InOut, tag("inout")),
            ))),
            // Optional `wire` / `reg` net-type keyword between the
            // direction and the (optional) width / name. Some flows
            // emit `input wire CLK`; others omit it. Discarded — the
            // direction is what matters for downstream consumers.
            opt(ws(alt((tag("wire"), tag("reg"))))),
            skip_signed,
            opt(map(
                tuple((char('['), ws(int), char(':'), ws(int), char(']'))),
                |(_, l, _, r, _)| SVerilogRange(l, r),
            )),
            ws(cut(ident)),
        )),
        |(typ, _net_type, _, width, name)| PortItem::Ansi { name, typ, width },
    );
    alt((ansi, map(portdef, PortItem::Legacy)))(i)
}

fn wiredef_push_<'i>(i: &'i [u8], defs: &mut Vec<SVerilogWireDef>) -> IResult<&'i [u8], ()> {
    use WireDefType::*;
    let (i, typ) = ws(alt((
        value(Input, tag("input")),
        value(Output, tag("output")),
        value(InOut, tag("inout")),
        value(Wire, tag("wire")),
    )))(i)?;
    let (i, ()) = skip_signed(i)?;
    let (i, width) = opt(map(
        tuple((char('['), ws(int), char(':'), ws(int), char(']'))),
        |(_, l, _, r, _)| SVerilogRange(l, r),
    ))(i)?;
    // println!("after wiredef parsing typ {:?}, rng {:?}, remain: {:?}",
    //          typ, width, u82str_unsafe(i));
    let build_def = |name| SVerilogWireDef { name, width, typ };
    let (i, ()) = cut(map(ws(ident), |name| defs.push(build_def(name))))(i)?;
    let (i, ()) = fold_many0(
        preceded(char(','), ws(cut(ident))),
        || (),
        |_, name| defs.push(build_def(name)),
    )(i)?;
    let (i, _) = ws(cut(char(';')))(i)?;
    Ok((i, ()))
}

fn assign(i: &[u8]) -> IResult<&[u8], SVerilogAssign> {
    map(
        tuple((
            ws(tag("assign")),
            cut(wirexpr_without_not),
            ws(cut(char('='))),
            cut(wirexpr),
            ws(cut(char(';'))),
        )),
        |(_, lhs, _, rhs, _)| SVerilogAssign { lhs, rhs },
    )(i)
}

fn cell(i: &[u8], src: Option<CompactString>) -> IResult<&[u8], SVerilogCell> {
    // `src` is the provenance captured from the leading `(* src = ... *)`
    // attribute by the module-body loop (which parses attributes before
    // dispatching, since `skip_whitespace_and_comment` no longer eats them).
    let (i, (macro_name, cell_name, ioports)) = tuple((
        ws(ident),
        ident,
        delimited(
            ws(char('(')),
            cut(separated_list0(
                char(','),
                map(
                    tuple((
                        ws(char('.')),
                        ident,
                        ws(char('(')),
                        opt(wirexpr_without_not),
                        ws(char(')')),
                    )),
                    |(_, name, _, expr, _)| expr.map(|e| (name, e)),
                ),
            )),
            pair(ws(char(')')), ws(char(';'))),
        ),
    ))(i)?;
    Ok((
        i,
        SVerilogCell {
            macro_name,
            cell_name,
            ioports: ioports.into_iter().filter_map(|port| port).collect(),
            src,
        },
    ))
}

fn module(i: &[u8]) -> IResult<&[u8], (CompactString, SVerilogModule)> {
    // Skip any module-level `(* ... *)` attributes (e.g. `(* blackbox *)`,
    // `(* top = 1 *)`) that precede the `module` keyword — the generic
    // whitespace skipper no longer consumes them. Module-level provenance is
    // out of scope; we only retain `src` on cells.
    let (i, _) = leading_attributes(i)?;
    let (i, (name, port_items)) = pair(
        preceded(ws(tag("module")), cut(ident)),
        cut(delimited(
            ws(char('(')),
            separated_list0(char(','), ws(port_item)),
            pair(ws(char(')')), ws(char(';'))),
        )),
    )(i)?;

    // Split parsed port items into the public port list and the
    // synthesised def list. ANSI-style declarations (`input [7:0]
    // CLK`) emit BOTH a `Basic(name)` port entry AND a
    // corresponding `SVerilogWireDef` — body-level
    // `input/output/inout` decls aren't legal alongside ANSI ports
    // per IEEE 1364-2001, so this is the only place those defs come
    // from for ANSI-style modules.
    let mut ports = Vec::with_capacity(port_items.len());
    let mut defs = Vec::new();
    for item in port_items {
        match item {
            PortItem::Legacy(p) => ports.push(p),
            PortItem::Ansi { name, typ, width } => {
                ports.push(SVerilogPortDef::Basic(name.clone()));
                defs.push(SVerilogWireDef { name, width, typ });
            }
        }
    }

    let mut assigns = Vec::new();
    let mut cells = Vec::new();
    let (i, _) = many0_count(|i| {
        // Capture any leading `(* src = ... *)` attribute before dispatching to
        // the item parsers. For a cell it becomes the cell's provenance; for a
        // wire/assign it is simply consumed (only `src` on cells is retained).
        let (i, src) = leading_attributes(i)?;
        // Bind the result so the `alt` parser temporary (which borrows `src`)
        // is dropped before `src` at the end of this closure body.
        let parsed = alt((
            |i| wiredef_push_(i, &mut defs),
            map(assign, |a| assigns.push(a)),
            map(|i| cell(i, src.clone()), |c| cells.push(c)),
        ))(i);
        parsed
    })(i)?;
    let (i, _) = cut(ws(tag("endmodule")))(i)?;
    Ok((
        i,
        (
            name,
            SVerilogModule {
                ports,
                defs,
                assigns,
                cells,
            },
        ),
    ))
}

fn sverilog(i: &[u8]) -> IResult<&[u8], SVerilog> {
    map(
        preceded(
            many0_count(ws(char(';'))),
            ws(many0(terminated(ws(module), many0_count(ws(char(';')))))),
        ),
        |modules| SVerilog { modules },
    )(i)
}

/// a `Display`able parsing error type, which prints at most
/// 50 characters after the error position.
pub(crate) struct ParseError {
    code: nom::error::ErrorKind,
    partial_input: String,
}

impl From<nom::Err<nom::error::Error<&[u8]>>> for ParseError {
    fn from(e: nom::Err<nom::error::Error<&[u8]>>) -> Self {
        match e {
            nom::Err::Incomplete(_) => ParseError {
                code: nom::error::ErrorKind::Fail,
                partial_input: "<incomplete>".into(),
            },
            nom::Err::Error(e) | nom::Err::Failure(e) => ParseError {
                code: e.code,
                // The 50 bytes can end inside a character.
                partial_input: String::from_utf8_lossy(&e.input[..e.input.len().min(50)])
                    .into_owned(),
            },
        }
    }
}

impl From<std::io::Error> for ParseError {
    fn from(e: std::io::Error) -> Self {
        ParseError {
            code: nom::error::ErrorKind::Fail,
            partial_input: format!("<io error: {}>", e),
        }
    }
}

impl From<ParseError> for String {
    fn from(e: ParseError) -> String {
        format!("{}", e)
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "error {:?} at: {}", self.code, self.partial_input)
    }
}

pub(crate) fn parse_sverilog(i: &[u8]) -> Result<SVerilog, ParseError> {
    let (rem, sv) = sverilog(i)?;
    if rem.len() > 0 {
        return Err(nom::Err::Error(nom::error::Error {
            input: rem,
            code: nom::error::ErrorKind::Complete,
        })
        .into());
    }
    Ok(sv)
}
