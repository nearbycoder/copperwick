//! No input may panic: garbage, truncated and mutated fixtures, hostile structures and edited
//! detections must all come back as `Ok` or `Err`.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use cw_import::{
    ColumnMapping, DateFormat, Detection, FileFormat, ImportError, MAX_FILE_BYTES, SignConvention,
    TextEncoding, detect, fingerprint, normalize_merchant, parse,
};

/// xorshift64*: small, deterministic, good enough for fuzzing.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Run detect → parse (and fingerprint, and a merchant pass) and report a panic with the input.
fn exercise(label: &str, bytes: &[u8]) {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(det) = detect(bytes, Some("input.csv")) {
            let _ = fingerprint(&det);
            if let Ok(parsed) = parse(bytes, &det) {
                for t in parsed.txns.iter().take(50) {
                    let _ = normalize_merchant(&t.payee);
                }
            }
        }
    }));
    if result.is_err() {
        let preview: String = String::from_utf8_lossy(&bytes[..bytes.len().min(300)]).into_owned();
        panic!("panic on {label} ({} bytes): {preview:?}", bytes.len());
    }
}

fn fixtures() -> Vec<(String, Vec<u8>)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let mut out: Vec<(String, Vec<u8>)> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| !p.to_string_lossy().ends_with(".json"))
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&p).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn truncated_fixtures_never_panic() {
    for (name, bytes) in fixtures() {
        let step = (bytes.len() / 150).max(1);
        for cut in (0..bytes.len()).step_by(step) {
            exercise(&format!("{name} cut at {cut}"), &bytes[..cut]);
            exercise(&format!("{name} from {cut}"), &bytes[cut..]);
        }
    }
}

#[test]
fn mutated_fixtures_never_panic() {
    let mut rng = Rng(0x00C0_FFEE_D00D_F00D);
    let specials: &[u8] = b"\"\n\r,;\t|<>/!^-.()*$#:'\x00\xff\xfe\xef\xbb\xbf0123456789";
    for (name, bytes) in fixtures() {
        for round in 0..60 {
            let mut m = bytes.clone();
            for _ in 0..1 + rng.below(8) {
                if m.is_empty() {
                    break;
                }
                let at = rng.below(m.len());
                match rng.below(4) {
                    0 => m[at] = *rng.pick(specials),
                    1 => m[at] = rng.next() as u8,
                    2 => {
                        m.remove(at);
                    }
                    _ => {
                        let b = *rng.pick(specials);
                        m.insert(at, b);
                    }
                }
            }
            exercise(&format!("{name} mutation {round}"), &m);
        }
    }
}

#[test]
fn random_garbage_never_panics() {
    let mut rng = Rng(42);
    let alphabets: [&[u8]; 5] = [
        b"0123456789,.;-+()$ \n\r\"'/:",
        b"abcXYZ \t,;|\"\n\r0123456789-./",
        b"<OFX><STMTTRN></STMTTRN><TRNAMT><DTPOSTED>2026100512.-,&;#x\n ",
        b"!Type:BankDTPMLNSE$^\n\r0123456789/'.,- ",
        b"\x00\x01\xff\xfe\xef\xbb\xbf\x80\x9f\xc3\xa9\xe2\x82\xac,;\n",
    ];
    for i in 0..1500 {
        let len = rng.below(3000);
        let bytes: Vec<u8> = if i % 6 == 5 {
            (0..len).map(|_| rng.next() as u8).collect()
        } else {
            let alphabet = alphabets[i % 5];
            (0..len).map(|_| *rng.pick(alphabet)).collect()
        };
        exercise(&format!("garbage {i}"), &bytes);
    }
}

#[test]
fn hostile_structures_never_panic() {
    let mut cases: Vec<(String, Vec<u8>)> = vec![
        ("quotes only".into(), vec![b'"'; 10_000]),
        ("delimiters only".into(), b",;|\t".repeat(5_000)),
        ("one long line".into(), "10/05/2026,Coffee,-1.00".repeat(5_000).into_bytes()),
        ("deep ofx".into(), format!("OFXHEADER:100\n<OFX>{}", "<STMTRS><BANKTRANLIST>".repeat(50_000)).into_bytes()),
        ("unclosed tag".into(), b"<OFX><STMTTRN><NAME".to_vec()),
        ("qif header only".into(), b"!Type:Bank\n".to_vec()),
        ("qif no records".into(), b"!Type:Bank\n^\n^\n^\n".to_vec()),
        ("qif huge amount".into(), b"!Type:Bank\nD10/5/26\nT99999999999999999999999\nPX\n^\n".to_vec()),
        ("bom only".into(), vec![0xEF, 0xBB, 0xBF]),
        ("utf16 bom only".into(), vec![0xFF, 0xFE]),
        ("utf16 odd".into(), vec![0xFF, 0xFE, b'D', 0, b'a']),
        ("huge numbers".into(), b"Date,Description,Amount\n10/05/2026,X,99999999999999999999.99\n10/06/2026,Y,-9223372036854775808\n".to_vec()),
        ("max minor".into(), b"Date,Description,Amount\n10/05/2026,X,92233720368547758.07\n10/06/2026,Y,1.00\n".to_vec()),
        ("weird dates".into(), b"Date,Amount\n00/00/0000,1\n99/99/9999,2\n2026-02-30,3\n0000-01-01,4\n".to_vec()),
        ("header only".into(), b"Date,Description,Amount\n".to_vec()),
        ("ofx empty".into(), b"OFXHEADER:100\n<OFX></OFX>".to_vec()),
        ("ofx entities".into(), b"<OFX><STMTRS><STMTTRN><DTPOSTED>20261005<TRNAMT>1<NAME>&#xFFFFFFFF;&#0;&#55296;&".to_vec()),
    ];
    // One enormous quoted field (an unterminated quote swallowing the file) and a huge row.
    let mut runaway = b"Date,Description,Amount\n10/05/2026,\"".to_vec();
    runaway.extend(b"10/06/2026,Coffee,-1.00 ".repeat(100_000));
    cases.push(("runaway quote".into(), runaway));
    let mut huge_row = String::from("Date,Description,Amount\n10/05/2026,Coffee,-1.00");
    huge_row.push_str(&",x".repeat(1_000_000));
    for i in 0..300 {
        huge_row.push_str(&format!("\n10/{:02}/2026,Shop {i},-2.00", 1 + i % 28));
    }
    cases.push((
        "one row with a million fields".into(),
        huge_row.into_bytes(),
    ));
    let mut wide = String::from("Date");
    for i in 0..3000 {
        wide.push_str(&format!(",C{i}"));
    }
    wide.push_str("\n10/05/2026");
    wide.push_str(&",1.00".repeat(3000));
    cases.push(("very wide".into(), wide.into_bytes()));
    for (label, bytes) in cases {
        exercise(&label, &bytes);
    }
}

#[test]
fn edited_detections_never_panic() {
    let csv = b"Date,Description,Amount\n10/05/2026,Coffee,-4.50\n10/06/2026,Salary,100.00\n";
    let base = detect(csv, None).unwrap();
    let mut variants = Vec::new();
    let layout = base.csv.clone().unwrap();
    for (date, amount) in [
        (Some(99), Some(98)),
        (Some(1), Some(0)),
        (Some(2), Some(2)),
        (None, Some(2)),
        (Some(0), None),
    ] {
        let mut l = layout.clone();
        l.mapping = ColumnMapping {
            date,
            amount,
            payee: Some(500),
            memo: Some(7),
            balance: Some(1),
            ..ColumnMapping::default()
        };
        variants.push(l);
    }
    for sign in [
        SignConvention::DebitCreditColumns,
        SignConvention::TypeColumn {
            debit_values: vec![],
        },
        SignConvention::Inverted,
    ] {
        let mut l = layout.clone();
        l.sign = sign;
        variants.push(l);
    }
    let mut l = layout.clone();
    l.skip_rows = 1_000;
    l.skip_footer_rows = 1_000;
    l.date_format = DateFormat::Named;
    l.delimiter = b'"';
    variants.push(l);
    for (i, l) in variants.into_iter().enumerate() {
        let det = Detection {
            csv: Some(l),
            ..base.clone()
        };
        let r = catch_unwind(AssertUnwindSafe(|| parse(csv, &det)));
        assert!(r.is_ok(), "variant {i} panicked");
    }
    // Wrong format or encoding claimed for the bytes.
    for format in [
        FileFormat::Ofx,
        FileFormat::Qfx,
        FileFormat::Qif,
        FileFormat::Delimited,
    ] {
        for encoding in [
            TextEncoding::Utf8,
            TextEncoding::Utf16Be,
            TextEncoding::Utf16Le,
            TextEncoding::Windows1252,
        ] {
            let det = Detection {
                format,
                encoding,
                csv: None,
                ..base.clone()
            };
            let r = catch_unwind(AssertUnwindSafe(|| parse(csv, &det)));
            assert!(r.is_ok(), "{format:?}/{encoding:?} panicked");
        }
    }
}

#[test]
fn size_and_emptiness_limits() {
    assert_eq!(detect(b"", None), Err(ImportError::Empty));
    assert_eq!(detect(b"  \r\n\t ", None), Err(ImportError::Empty));
    assert_eq!(detect(&[0xEF, 0xBB, 0xBF], None), Err(ImportError::Empty));
    let big = vec![b'a'; MAX_FILE_BYTES + 1];
    assert_eq!(detect(&big, None), Err(ImportError::TooLarge));
    let det = detect(b"Date,Amount\n10/05/2026,1.00\n", None).unwrap();
    assert_eq!(parse(&big, &det), Err(ImportError::TooLarge));
    assert_eq!(
        detect(b"hello world", None),
        Err(ImportError::UnknownFormat)
    );
    assert_eq!(
        detect(&[0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9].repeat(50), None),
        Err(ImportError::UnknownFormat)
    );
}
