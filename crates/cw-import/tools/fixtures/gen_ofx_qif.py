"""OFX 1.x (SGML), OFX 2.x (XML), QFX and QIF fixtures."""
from common import write

SGML_HEADER = ["OFXHEADER:100", "DATA:OFXSGML", "VERSION:102", "SECURITY:NONE", "ENCODING:USASCII", "CHARSET:1252",
               "COMPRESSION:NONE", "OLDFILEUID:NONE", "NEWFILEUID:NONE", ""]


def ofx_amt(minor):
    sign = "-" if minor < 0 else ""
    return f"{sign}{abs(minor) // 100}.{abs(minor) % 100:02d}"


def sgml_trn(kind, date, minor, fitid, name=None, memo=None, checknum=None, dt_suffix=""):
    out = ["<STMTTRN>", f"<TRNTYPE>{kind}", f"<DTPOSTED>{date.replace('-', '')}{dt_suffix}",
           f"<TRNAMT>{ofx_amt(minor)}", f"<FITID>{fitid}"]
    if checknum:
        out.append(f"<CHECKNUM>{checknum}")
    if name:
        out.append(f"<NAME>{name}")
    if memo:
        out.append(f"<MEMO>{memo}")
    return out + ["</STMTTRN>"]


def signon(org, fid, extra=()):
    return ["<SIGNONMSGSRSV1>", "<SONRS>", "<STATUS>", "<CODE>0", "<SEVERITY>INFO", "</STATUS>",
            "<DTSERVER>20261101120000", "<LANGUAGE>ENG", "<FI>", f"<ORG>{org}", f"<FID>{fid}", "</FI>", *extra,
            "</SONRS>", "</SIGNONMSGSRSV1>"]


# 39. OFX 1.02 SGML checking statement, unclosed leaf tags, Windows-1252 text, check numbers.
t = [("2026-10-02", -450, "Café Lindenblüte", "DEBIT", "202610020001", "POS PURCHASE", None),
     ("2026-10-05", -12000, "CHECK 1042", "CHECK", "202610050001", None, "1042"),
     ("2026-10-09", 250000, "NORTHWIND PAYROLL", "DIRECTDEP", "202610090001", None, None),
     ("2026-10-15", -6412, "SAFEWAY #1234", "POS", "202610150001", "SAFEWAY #1234 SAN JOSE CA", None),
     ("2026-10-31", -500, "MONTHLY SERVICE FEE", "FEE", "202610310001", "MONTHLY SERVICE FEE", None)]
body = ["<OFX>", *signon("Bluefin Credit Union", "4321"), "<BANKMSGSRSV1>", "<STMTTRNRS>", "<TRNUID>1001",
        "<STATUS>", "<CODE>0", "<SEVERITY>INFO", "</STATUS>", "<STMTRS>", "<CURDEF>USD", "<BANKACCTFROM>",
        "<BANKID>000000123", "<ACCTID>000123456789", "<ACCTTYPE>CHECKING", "</BANKACCTFROM>", "<BANKTRANLIST>",
        "<DTSTART>20261001", "<DTEND>20261031"]
for d, a, p, k, f, m, c in t:
    body += sgml_trn(k, d, a, f, None if k == "FEE" else p, m, c)
body += ["</BANKTRANLIST>", "<LEDGERBAL>", "<BALAMT>2345.67", "<DTASOF>20261031", "</LEDGERBAL>", "<AVAILBAL>",
         "<BALAMT>2300.00", "<DTASOF>20261031", "</AVAILBAL>", "</STMTRS>", "</STMTTRNRS>", "</BANKMSGSRSV1>", "</OFX>"]
write("ofx1_sgml_checking.ofx", SGML_HEADER + body, [x[:3] for x in t], {
    "format": "Ofx", "encoding": "Windows1252", "min_confidence": 1.0, "notes_contain": ["This is an OFX file (version 1)."],
    "account": {"number_masked": "••••6789", "kind": "checking", "currency": "USD",
                "institution": "Bluefin Credit Union", "balance_minor": 234567, "balance_date": "2026-10-31"},
    "statements": 1,
    "checks": [{"index": 1, "field": "check_number", "value": "1042"},
               {"index": 0, "field": "bank_id", "value": "202610020001"},
               {"index": 0, "field": "memo", "value": "POS PURCHASE"},
               {"index": 3, "field": "memo", "value": "SAFEWAY #1234 SAN JOSE CA"},
               {"index": 4, "field": "memo", "value": None}, {"index": 4, "field": "line", "value": 5}]},
      encoding="cp1252", newline="\r\n")

# 40. OFX 2.2 XML savings statement: closed tags, PAYEE aggregate, entities, EUR.
xml = ['<?xml version="1.0" encoding="UTF-8" standalone="no"?>',
       '<?OFX OFXHEADER="200" VERSION="220" SECURITY="NONE" OLDFILEUID="NONE" NEWFILEUID="NONE"?>',
       "<OFX>",
       "  <SIGNONMSGSRSV1><SONRS><STATUS><CODE>0</CODE><SEVERITY>INFO</SEVERITY></STATUS>",
       "    <DTSERVER>20261101120000</DTSERVER><LANGUAGE>ENG</LANGUAGE>",
       "    <FI><ORG>Northwind Savings Bank</ORG><FID>10898</FID></FI></SONRS></SIGNONMSGSRSV1>",
       "  <BANKMSGSRSV1>", "    <STMTTRNRS>", "      <TRNUID>2002</TRNUID>",
       "      <STATUS><CODE>0</CODE><SEVERITY>INFO</SEVERITY></STATUS>", "      <STMTRS>",
       "        <CURDEF>EUR</CURDEF>",
       "        <BANKACCTFROM><BANKID>NWSB0001</BANKID><ACCTID>NL00NWSB0001234567</ACCTID><ACCTTYPE>SAVINGS</ACCTTYPE></BANKACCTFROM>",
       "        <BANKTRANLIST>", "          <DTSTART>20261001</DTSTART><DTEND>20261031</DTEND>"]
t = [("2026-10-01", 50000, "Transfer from checking", "XFER", "NW-1", "<NAME>Transfer from checking</NAME>"),
     ("2026-10-15", -20000, "Smith & Daughters Builders", "XFER", "NW-2", "<NAME>Smith &amp; Daughters Builders</NAME><MEMO>Deposit for repairs</MEMO>"),
     ("2026-10-20", 7500, "Lindenau Savings Club", "CREDIT", "NW-3", "<PAYEE><NAME>Lindenau Savings Club</NAME><ADDR1>1 Main St</ADDR1><CITY>Lindenau</CITY><POSTALCODE>00000</POSTALCODE></PAYEE>"),
     ("2026-10-31", 1234, "Interest", "INT", "NW-4", "<MEMO>Interest</MEMO>")]
for d, a, p, k, f, extra in t:
    xml.append(f"          <STMTTRN><TRNTYPE>{k}</TRNTYPE><DTPOSTED>{d.replace('-', '')}000000</DTPOSTED>"
               f"<TRNAMT>{ofx_amt(a)}</TRNAMT><FITID>{f}</FITID>{extra}</STMTTRN>")
xml += ["        </BANKTRANLIST>", "        <LEDGERBAL><BALAMT>10250.00</BALAMT><DTASOF>20261031</DTASOF></LEDGERBAL>",
        "      </STMTRS>", "    </STMTTRNRS>", "  </BANKMSGSRSV1>", "</OFX>"]
write("ofx2_xml_savings.ofx", xml, [x[:3] for x in t], {
    "format": "Ofx", "encoding": "Utf8", "notes_contain": ["This is an OFX file (version 2)."],
    "account": {"number_masked": "••••4567", "kind": "savings", "currency": "EUR",
                "institution": "Northwind Savings Bank", "balance_minor": 1025000},
    "checks": [{"index": 1, "field": "memo", "value": "Deposit for repairs"},
               {"index": 2, "field": "payee", "value": "Lindenau Savings Club"},
               {"index": 3, "field": "payee", "value": "Interest"}]})

# 41. QFX credit-card statement: INTU.BID, CCSTMTRS, timestamps with time zones.
t = [("2026-10-03", -2350, "TST* JOES PIZZA 44", "DEBIT", "KC0001"),
     ("2026-10-05", -8999, "BEST BUY 00001234", "DEBIT", "KC0002"),
     ("2026-10-12", 50000, "PAYMENT THANK YOU", "CREDIT", "KC0003"),
     ("2026-10-20", -1299, "STREAMFLIX", "DEBIT", "KC0004")]
body = ["<OFX>", *signon("Kestrel Card Services", "7777", ["<INTU.BID>12345", "<INTU.USERID>jexample"]),
        "<CREDITCARDMSGSRSV1>", "<CCSTMTTRNRS>", "<TRNUID>0", "<STATUS>", "<CODE>0", "<SEVERITY>INFO", "</STATUS>",
        "<CCSTMTRS>", "<CURDEF>USD", "<CCACCTFROM>", "<ACCTID>4000123412341234", "</CCACCTFROM>", "<BANKTRANLIST>",
        "<DTSTART>20261001120000.000[-5:EST]", "<DTEND>20261031120000.000[-5:EST]"]
for d, a, p, k, f in t:
    body += sgml_trn(k, d, a, f, p, dt_suffix="120000.000[-5:EST]")
body += ["</BANKTRANLIST>", "<LEDGERBAL>", "<BALAMT>-1648.00", "<DTASOF>20261031120000.000[-5:EST]", "</LEDGERBAL>",
         "</CCSTMTRS>", "</CCSTMTTRNRS>", "</CREDITCARDMSGSRSV1>", "</OFX>"]
write("qfx_creditcard.qfx", SGML_HEADER + body, [x[:3] for x in t], {
    "format": "Qfx", "encoding": "Utf8", "notes_contain": ["This is a QFX file", "Institution: Kestrel Card Services."],
    "account": {"number_masked": "••••1234", "kind": "credit", "currency": "USD", "institution": "Kestrel Card Services",
                "balance_minor": -164800, "balance_date": "2026-10-31"},
    "checks": [{"index": 2, "field": "bank_id", "value": "KC0003"}]})

# 42. Two statements (checking and savings) in one OFX file.
c = [("2026-10-01", -2000, "GROCER", "c1"), ("2026-10-02", -30000, "TRANSFER TO SAVINGS", "c2"),
     ("2026-10-03", 150000, "PAYROLL", "c3")]
s = [("2026-10-02", 30000, "TRANSFER FROM CHECKING", "s1"), ("2026-10-31", 250, "INTEREST", "s2")]


def stmt(acct, typ, rows, trnuid):
    out = ["<STMTTRNRS>", f"<TRNUID>{trnuid}", "<STATUS>", "<CODE>0", "<SEVERITY>INFO", "</STATUS>", "<STMTRS>",
           "<CURDEF>USD", "<BANKACCTFROM>", "<BANKID>000000999", f"<ACCTID>{acct}", f"<ACCTTYPE>{typ}",
           "</BANKACCTFROM>", "<BANKTRANLIST>", "<DTSTART>20261001", "<DTEND>20261031"]
    for d, a, p, f in rows:
        out += sgml_trn("CREDIT" if a > 0 else "DEBIT", d, a, f, p)
    return out + ["</BANKTRANLIST>", "</STMTRS>", "</STMTTRNRS>"]


body = ["<OFX>", *signon("Bluefin Credit Union", "4321"), "<BANKMSGSRSV1>",
        *stmt("111122223333", "CHECKING", c, 1), *stmt("444455556666", "SAVINGS", s, 2), "</BANKMSGSRSV1>", "</OFX>"]
write("ofx_multi_statement.ofx", SGML_HEADER + body, [x[:3] for x in c + s], {
    "format": "Ofx", "encoding": "Utf8", "notes_contain": ["2 statements"], "statements": 2,
    "warnings_contain": ["2 statements (••••3333, ••••6666)"],
    "account": {"number_masked": "••••3333", "kind": "checking"},
    "checks": [{"index": 2, "field": "statement", "value": 0}, {"index": 3, "field": "statement", "value": 1},
               {"index": 3, "field": "line", "value": 4}]})

# 43. Everything on one line, closed and unclosed leaves mixed, entities, decimal comma, a deleted
#     correction and an investment statement that is skipped.
t = [("2026-10-04", -1234, "A&B Hardware"), ("2026-10-08", 99900, "Salary <October>"), ("2026-10-21", -550, "Café")]
one = ("<OFX><SIGNONMSGSRSV1><SONRS><STATUS><CODE>0<SEVERITY>INFO</STATUS><DTSERVER>20261101<LANGUAGE>FRA"
       "<FI><ORG>Banque des Tilleuls</ORG><FID>555</FI></SONRS></SIGNONMSGSRSV1><BANKMSGSRSV1><STMTTRNRS><TRNUID>9"
       "<STMTRS><CURDEF>EUR<BANKACCTFROM><BANKID>30000<BRANCHID>00001<ACCTID>FR0012345678901<ACCTTYPE>CHECKING"
       "</BANKACCTFROM><BANKTRANLIST><DTSTART>20261001<DTEND>20261031"
       "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261004<TRNAMT>-12,34<FITID>T1<NAME>A&amp;B Hardware</NAME></STMTTRN>"
       "<STMTTRN><TRNTYPE>CREDIT</TRNTYPE><DTPOSTED>20261008</DTPOSTED><TRNAMT>999,00</TRNAMT><FITID>T2</FITID>"
       "<NAME>Salary &lt;October&gt;</NAME></STMTTRN>"
       "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261012<TRNAMT>-5,00<FITID>T3<CORRECTFITID>T1<CORRECTACTION>DELETE"
       "<NAME>Correction</STMTTRN>"
       "<STMTTRN><TRNTYPE>DEBIT<DTPOSTED>20261021<TRNAMT>-5,50<FITID>T4<NAME>Caf&#233;</STMTTRN>"
       "</BANKTRANLIST></STMTRS></STMTTRNRS></BANKMSGSRSV1>"
       "<INVSTMTMSGSRSV1><INVSTMTTRNRS><TRNUID>10<INVSTMTRS><DTASOF>20261031<CURDEF>EUR<INVACCTFROM><BROKERID>b"
       "<ACCTID>999</INVACCTFROM><INVTRANLIST><DTSTART>20261001<DTEND>20261031</INVTRANLIST></INVSTMTRS>"
       "</INVSTMTTRNRS></INVSTMTMSGSRSV1></OFX>")
write("ofx1_single_line.ofx", SGML_HEADER[:-1] + ["", one], t, {
    "format": "Ofx", "encoding": "Utf8", "warnings_contain": ["Investment statements"],
    "notes_contain": ["Investment statements in this file were skipped"],
    "account": {"number_masked": "••••8901", "currency": "EUR", "institution": "Banque des Tilleuls"},
    "checks": [{"index": 1, "field": "bank_id", "value": "T2"}]}, final_newline=False)

# 44. QIF bank: Quicken dates (10/ 1'26), check numbers, categories, cleared flags, a transfer.
t = [("2026-10-01", -12000, "Linden Property Mgmt", "1042", "Rent", "*", "October rent"),
     ("2026-10-05", -4523, "Grocery Outlet", None, "Groceries", "X", None),
     ("2026-10-09", 250000, "Northwind Logistics", None, "Salary", "", "Payroll"),
     ("2026-10-13", -50000, "Transfer to Savings", None, "[Savings]", "", None),
     ("2026-10-28", -1599, "Streamflix", "EFT", "Entertainment", "", None)]
lines = ["!Type:Bank"]
for d, a, p, n, cat, clr, memo in t:
    y, m, dd = d.split("-")
    lines.append(f"D{int(m)}/{int(dd):2d}'{y[2:]}")
    lines.append(("U" if p.startswith("Grocery") else "T") + f"{a / 100:,.2f}")
    if clr:
        lines.append(f"C{clr}")
    if n:
        lines.append(f"N{n}")
    lines.append(f"P{p}")
    if memo:
        lines.append(f"M{memo}")
    lines.append(f"L{cat}")
    lines.append("^")
write("qif_bank.qif", lines, [x[:3] for x in t], {
    "format": "Qif", "encoding": "Utf8", "account": {"kind": "checking"},
    "checks": [{"index": 0, "field": "check_number", "value": "1042"}, {"index": 0, "field": "memo", "value": "October rent"},
               {"index": 3, "field": "category_hint", "value": "[Savings]"}, {"index": 4, "field": "check_number", "value": None},
               {"index": 1, "field": "line", "value": 10}]})

# 45. QIF credit card with split transactions and a record without a payee.
lines = ["!Type:CCard",
         "D10/3/2026", "T-100.00", "PSuperstore", "MWeekly shop", "LGroceries",
         "SGroceries", "EFood", "$-60.00", "SHousehold", "ECleaning", "$-25.00", "SGifts", "$-15.00", "^",
         "D10/12/2026", "T250.00", "PPayment - Thank You", "^",
         "D10/19/2026", "T-42.10", "MParking garage", "^"]
t = [("2026-10-03", -10000, "Superstore"), ("2026-10-12", 25000, "Payment - Thank You"), ("2026-10-19", -4210, "Parking garage")]
write("qif_ccard_splits.qif", lines, t, {
    "format": "Qif", "account": {"kind": "credit"},
    "checks": [{"index": 0, "field": "splits", "value": 3}, {"index": 0, "field": "split_amounts", "value": [-6000, -2500, -1500]},
               {"index": 2, "field": "memo", "value": None}]})

# 46. Several accounts, an AutoSwitch account list, a category list and sections that are skipped.
lines = ["!Option:AutoSwitch", "!Account", "NJoint Checking 123456789", "TBank", "^", "NVisa Card", "TCCard", "^",
         "!Clear:AutoSwitch", "!Type:Cat", "NGroceries", "E", "^", "NSalary", "I", "^",
         "!Account", "NJoint Checking 123456789", "TBank", "^",
         "!Type:Bank", "D10/2/2026", "T-35.00", "PFarmers Market", "^", "D10/15/2026", "T1,800.00", "PPayroll", "^",
         "!Account", "NVisa Card", "TCCard", "^",
         "!Type:CCard", "D10/7/2026", "T-64.99", "PBookshop", "^", "D10/20/2026", "T64.99", "PPayment", "^",
         "!Account", "NBrokerage", "TInvst", "^",
         "!Type:Invst", "D10/9/2026", "NBuy", "YIndex Fund", "I100.00", "Q2", "T200.00", "^",
         "!Type:Memorized", "KC", "T-9.99", "PStreamflix", "^"]
t = [("2026-10-02", -3500, "Farmers Market"), ("2026-10-15", 180000, "Payroll"), ("2026-10-07", -6499, "Bookshop"),
     ("2026-10-20", 6499, "Payment")]
write("qif_accounts_lists.qif", lines, t, {
    "format": "Qif", "statements": 2,
    "warnings_contain": ["category list", "investment transactions", "memorized transactions", "2 accounts"],
    "account": {"kind": "checking", "name": "Joint Checking ••••6789"},
    "checks": [{"index": 1, "field": "statement", "value": 0}, {"index": 2, "field": "statement", "value": 1}]})

# 47. European Quicken: D.M.Y dates, decimal-comma amounts, CRLF.
t = [("2026-10-05", -123456, "Hausverwaltung Linde"), ("2026-10-13", 250000, "Gehalt"), ("2026-10-21", -1999, "Buchhandlung")]
lines = ["!Type:Bank"]
for d, a, p in t:
    y, m, dd = d.split("-")
    sign = "-" if a < 0 else ""
    whole = f"{abs(a) // 100:,}".replace(",", ".")
    lines += [f"D{int(dd)}.{m}.{y}", f"T{sign}{whole},{abs(a) % 100:02d}", f"P{p}", "^"]
write("qif_european_dates.qif", lines, t, {"format": "Qif", "account": {"kind": "checking"}}, newline="\r\n")
print("ofx/qif ok")
