"""Fixture helpers: render ground-truth transactions into bank-export quirks and write
`<file>` plus `<stem>.expect.json` computed from the ground truth (not from parser output)."""
import datetime as dt
import json
import os

OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "fixtures")
os.makedirs(OUT, exist_ok=True)

MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"]
MONTHS_LONG = ["January", "February", "March", "April", "May", "June", "July", "August",
               "September", "October", "November", "December"]


def D(s):
    return dt.date.fromisoformat(s)


def amt(minor, dec=".", thou=",", digits=2, neg="minus", plus=False, pre="", post="", group=True):
    """Format minor units. neg: minus | paren | trailing | unicode | none (unsigned)."""
    negative = minor < 0
    m = abs(minor)
    if digits:
        ip, fp = divmod(m, 10 ** digits)
        frac = dec + str(fp).zfill(digits)
    else:
        ip, frac = m, ""
    s_int = f"{ip:,}".replace(",", thou) if (group and thou) else str(ip)
    s = pre + s_int + frac + post
    if negative:
        s = {"minus": "-" + s, "paren": "(" + s + ")", "trailing": s + "-",
             "unicode": "−" + s, "none": s}[neg]
    elif plus and minor > 0:
        s = "+" + s
    return s


def mdy(d, sep="/", pad=True, yy=False):
    y = f"{d.year % 100:02d}" if yy else str(d.year)
    return f"{d.month:02d}{sep}{d.day:02d}{sep}{y}" if pad else f"{d.month}{sep}{d.day}{sep}{y}"


def dmy(d, sep="/", pad=True, yy=False):
    y = f"{d.year % 100:02d}" if yy else str(d.year)
    return f"{d.day:02d}{sep}{d.month:02d}{sep}{y}" if pad else f"{d.day}{sep}{d.month}{sep}{y}"


def iso(d, sep="-"):
    return f"{d.year}{sep}{d.month:02d}{sep}{d.day:02d}"


def q(field, delim=",", force=False):
    """CSV-quote a field when needed (or always with force)."""
    s = str(field)
    if force or any(c in s for c in (delim, '"', "\n", "\r")):
        return '"' + s.replace('"', '""') + '"'
    return s


def row(fields, delim=",", force=False):
    return delim.join(q(f, delim, force) for f in fields)


def write(name, lines, txns, expect, encoding="utf-8", bom=b"", newline="\n", final_newline=True):
    """lines: rendered text lines. txns: [(iso_date, amount_minor, payee)] ground truth."""
    text = newline.join(lines) + (newline if final_newline else "")
    data = bom + text.encode(encoding)
    with open(os.path.join(OUT, name), "wb") as f:
        f.write(data)
    stem = name.rsplit(".", 1)[0]
    exp = {"file": name}
    exp.update(expect)
    exp["count"] = len(txns)
    exp["sum_minor"] = sum(t[1] for t in txns)
    first, last = txns[0], txns[-1]
    exp["first"] = {"date": first[0], "amount_minor": first[1], "payee": first[2]}
    exp["last"] = {"date": last[0], "amount_minor": last[1], "payee": last[2]}
    with open(os.path.join(OUT, stem + ".expect.json"), "w", encoding="utf-8") as f:
        json.dump(exp, f, indent=2, ensure_ascii=False)
        f.write("\n")
    return name


def running(start, txns):
    """Running balances after each txn (oldest first)."""
    out, bal = [], start
    for t in txns:
        bal += t[1]
        out.append(bal)
    return out
