//! A forgiving delimited-text tokenizer: quoted fields with embedded delimiters, doubled quotes and
//! newlines; CRLF, LF and CR line ends; blank lines kept as empty records (so preamble counts match
//! what the user sees); unterminated quotes run to the end of the file instead of failing.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Record {
    pub fields: Vec<String>,
    /// 1-based line on which the record starts.
    pub line: usize,
}

impl Record {
    /// No non-blank field (an empty line, or only delimiters).
    pub fn is_blank(&self) -> bool {
        self.fields.iter().all(|f| f.trim().is_empty())
    }

    /// The field at `index`, or `""` for short (ragged) rows.
    pub fn get(&self, index: usize) -> &str {
        self.fields.get(index).map_or("", String::as_str)
    }

    /// Number of fields up to the last non-empty one (ignores trailing delimiters).
    pub fn effective_len(&self) -> usize {
        self.fields
            .iter()
            .rposition(|f| !f.trim().is_empty())
            .map_or(0, |p| p + 1)
    }
}

/// Split `text` into at most `max_records` records using the one-byte ASCII `delim`.
pub(crate) fn split(text: &str, delim: u8, max_records: usize) -> Vec<Record> {
    let b = text.as_bytes();
    let len = b.len();
    let mut records = Vec::new();
    let mut i = 0;
    let mut line = 1;
    let is_eol = |c: u8| c == b'\n' || c == b'\r';
    while i < len && records.len() < max_records {
        let start_line = line;
        let mut fields: Vec<String> = Vec::new();
        if is_eol(b[i]) {
            i += if b[i] == b'\r' && i + 1 < len && b[i + 1] == b'\n' {
                2
            } else {
                1
            };
            line += 1;
            records.push(Record {
                fields,
                line: start_line,
            });
            continue;
        }
        loop {
            let mut j = i;
            while j < len && b[j] == b' ' {
                j += 1;
            }
            if j < len && b[j] == b'"' {
                let mut field = String::new();
                let mut k = j + 1;
                let mut seg = k;
                let mut closed = false;
                while k < len {
                    match b[k] {
                        b'"' if k + 1 < len && b[k + 1] == b'"' => {
                            field.push_str(&text[seg..=k]);
                            k += 2;
                            seg = k;
                        }
                        b'"' => {
                            field.push_str(&text[seg..k]);
                            k += 1;
                            closed = true;
                            break;
                        }
                        b'\n' => {
                            line += 1;
                            k += 1;
                        }
                        b'\r' => {
                            if !(k + 1 < len && b[k + 1] == b'\n') {
                                line += 1;
                            }
                            k += 1;
                        }
                        _ => k += 1,
                    }
                }
                if !closed {
                    field.push_str(&text[seg..k.min(len)]);
                }
                // Text after the closing quote (`"abc" def`) is kept, minus padding.
                let rest = k;
                while k < len && b[k] != delim && !is_eol(b[k]) {
                    k += 1;
                }
                let tail = text[rest..k].trim_end();
                field.push_str(tail);
                fields.push(field);
                i = k;
            } else {
                let start = i;
                let mut k = i;
                while k < len && b[k] != delim && !is_eol(b[k]) {
                    k += 1;
                }
                fields.push(text[start..k].to_string());
                i = k;
            }
            if i < len && b[i] == delim {
                i += 1;
                if i >= len || is_eol(b[i]) {
                    fields.push(String::new());
                } else {
                    continue;
                }
            }
            if i < len && is_eol(b[i]) {
                i += if b[i] == b'\r' && i + 1 < len && b[i + 1] == b'\n' {
                    2
                } else {
                    1
                };
                line += 1;
            }
            break;
        }
        records.push(Record {
            fields,
            line: start_line,
        });
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields(text: &str, delim: u8) -> Vec<Vec<String>> {
        split(text, delim, usize::MAX)
            .into_iter()
            .map(|r| r.fields)
            .collect()
    }

    #[test]
    fn basic_and_quotes() {
        let got = fields("a,b,c\n\"x, y\",\"say \"\"hi\"\"\",3\n", b',');
        assert_eq!(
            got,
            vec![vec!["a", "b", "c"], vec!["x, y", "say \"hi\"", "3"]]
        );
    }

    #[test]
    fn embedded_newlines_and_line_numbers() {
        let recs = split("h1;h2\r\n1;\"multi\r\nline\"\r\n2;x\r\n", b';', usize::MAX);
        assert_eq!(recs.len(), 3);
        assert_eq!(recs[1].fields, vec!["1", "multi\r\nline"]);
        assert_eq!(recs[1].line, 2);
        assert_eq!(recs[2].line, 4);
    }

    #[test]
    fn line_endings_blank_lines_and_trailing_delimiters() {
        let recs = split("a|b\r\rc|d|\re|f", b'|', usize::MAX);
        assert_eq!(recs.len(), 4);
        assert!(recs[1].is_blank());
        assert_eq!(recs[2].fields, vec!["c", "d", ""]);
        assert_eq!(recs[2].effective_len(), 2);
        assert_eq!(recs[3].line, 4);
        assert_eq!(recs[3].get(5), "");
    }

    #[test]
    fn unterminated_quote_and_odd_text() {
        let recs = split("a,\"open\nnext", b',', usize::MAX);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].fields, vec!["a", "open\nnext"]);
        let recs = split(" \"q\" tail ,x", b',', usize::MAX);
        assert_eq!(recs[0].fields, vec!["q tail", "x"]);
        assert_eq!(split("", b',', 10), vec![]);
        assert_eq!(split("a\tb\n", b'\t', 1).len(), 1);
        assert_eq!(fields("é,ü\n", b','), vec![vec!["é", "ü"]]);
    }
}
