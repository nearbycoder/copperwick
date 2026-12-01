"""US/UK-style delimited fixtures."""
from common import D, amt, mdy, dmy, iso, row, write, running, MONTHS

STD = {"format": "Delimited", "encoding": "Utf8"}


def lay(**kw):
    base = {"decimal": "Dot", "has_header": True, "skip_rows": 0, "skip_footer_rows": 0, "delimiter": ","}
    base.update(kw)
    return base


# 1. Plain checking export with running balance; one day > 12 settles month/day/year.
t = [("2026-10-01", -450, "SQ *BLUE BOTTLE COFFEE 0123 OAKLAND CA"),
     ("2026-10-02", -6512, "SAFEWAY #1234 SAN JOSE CA"),
     ("2026-10-03", 250000, "ACME CORP PAYROLL"),
     ("2026-10-05", -120000, "RENT - LINDEN PROPERTY MGMT"),
     ("2026-10-08", -2399, "NETFLIX.COM LOS GATOS CA"),
     ("2026-10-13", -4210, "SHELL OIL 57444"),
     ("2026-10-15", -1599, "SPOTIFY P0F3A2B1C"),
     ("2026-10-20", 1500, "INTEREST PAID"),
     ("2026-10-22", -8800, "PG&E WEB ONLINE"),
     ("2026-10-28", -3125, "TRADER JOE S #123 PALO ALTO CA")]
bal = running(100000, t)
lines = ["Date,Description,Amount,Balance"] + [
    row([mdy(D(d)), p, amt(a, thou=""), amt(b, thou="")]) for (d, a, p), b in zip(t, bal)]
write("us_checking_basic.csv", lines, t, dict(STD, layout=lay(sign="Standard", date_format="MonthDayYear"),
      min_confidence=0.8, account={"balance_minor": bal[-1], "balance_date": t[-1][0]},
      notes_contain=["month/day/year"]))

# 2. Preamble (account name/number, period, blank line) and total lines after the data.
t = [("2026-10-01", -4250, "CHECK #1042, LINDEN DENTAL"),
     ("2026-10-02", -1899, "AMZN Mktp US*2K4LM0PQ1"),
     ("2026-10-06", 125000, "DIRECT DEP, NORTHWIND LOGISTICS"),
     ("2026-10-09", -6300, "COSTCO WHSE #0123 SAN JOSE CA"),
     ("2026-10-14", -11500, "VERIZON WIRELESS, PAYMENTS"),
     ("2026-10-21", 125000, "DIRECT DEP, NORTHWIND LOGISTICS"),
     ("2026-10-30", -500, "MONTHLY SERVICE FEE")]
bal = running(321050, t)
lines = ["Account Name:,Everyday Checking", "Account Number:,000123456789",
         "Statement Period:,10/01/2026 - 10/31/2026", "", "Posting Date,Description,Amount,Running Bal."]
lines += [row([mdy(D(d)), p, amt(a, thou=""), amt(b)]) for (d, a, p), b in zip(t, bal)]
lines += ["", "Total Debits,,-243.49,", "Total Credits,,2500.00,", f"Ending Balance,,,{amt(bal[-1], thou='')}"]
write("us_checking_preamble_footer.csv", lines, t, dict(STD,
      layout=lay(sign="Standard", date_format="MonthDayYear", skip_rows=4, skip_footer_rows=3),
      min_confidence=0.8, account={"number_masked": "••••6789", "kind": "checking", "balance_minor": bal[-1]},
      notes_contain=["Skipped 4 lines", "Ignored 3 summary lines"]))

# 3. Credit card with charges positive and payments/refunds negative.
t = [("2026-10-02", -1250, "LYFT *RIDE TUE 5PM"),
     ("2026-10-03", -4599, "WHOLEFDS MKT 10234 OAKLAND CA"),
     ("2026-10-07", -899, "SPOTIFY USA"),
     ("2026-10-10", 50000, "PAYMENT - THANK YOU"),
     ("2026-10-12", -3240, "CHEVRON 0091234 SAN RAMON CA"),
     ("2026-10-18", 2599, "REFUND AMZN Mktp US"),
     ("2026-10-25", -1999, "NETFLIX.COM")]
lines = ["Date,Description,Amount"] + [row([iso(D(d)), p, amt(-a, thou="")]) for d, a, p in t]
write("us_card_inverted.csv", lines, t, dict(STD, layout=lay(sign="Inverted", date_format="YearMonthDay"),
      min_confidence=0.8, notes_contain=["flipped"]))

# 4. Card export: transaction + posted dates, card number, category, separate Debit/Credit.
t = [("2026-10-01", -1840, "TST* JOES PIZZA 44", "2026-09-30", "Dining"),
     ("2026-10-03", -6512, "SAFEWAY #1234", "2026-10-02", "Grocery"),
     ("2026-10-05", 30000, "AUTOPAY PAYMENT", "2026-10-04", "Payment/Credit"),
     ("2026-10-10", -2400, "UBER *TRIP HELP.UBER.COM", "2026-10-09", "Travel"),
     ("2026-10-16", -11999, "BEST BUY 00001234 DENVER CO", "2026-10-15", "Merchandise"),
     ("2026-10-21", 1999, "BEST BUY 00001234 DENVER CO", "2026-10-20", "Merchandise")]
lines = ["Transaction Date,Posted Date,Card No.,Description,Category,Debit,Credit"] + [
    row([txd, d, "4821", p, cat, amt(-a, thou="") if a < 0 else "", amt(a, thou="") if a > 0 else ""])
    for d, a, p, txd, cat in t]
write("us_card_debit_credit.csv", lines, [x[:3] for x in t], dict(STD,
      layout=lay(sign="DebitCreditColumns", date_format="YearMonthDay"), min_confidence=0.8,
      account={"kind": "credit"}, checks=[{"index": 0, "field": "category_hint", "value": "Dining"}],
      notes_contain=["separate columns (Debit and Credit)"]))

# 5. Unsigned amounts with a DR/CR type column.
t = [("2026-10-01", -2500, "ATM WITHDRAWAL 10/01 MAIN ST"),
     ("2026-10-03", 180000, "PAYROLL NORTHWIND"),
     ("2026-10-07", -7342, "KROGER #512"),
     ("2026-10-14", -1500, "CHECK 1043"),
     ("2026-10-19", 2000, "ZELLE FROM ALEX SAMPLE"),
     ("2026-10-26", -9999, "COMCAST CABLE")]
lines = ["Date,Description,Type,Amount"] + [
    row([mdy(D(d)), p, "DR" if a < 0 else "CR", amt(abs(a), thou="")]) for d, a, p in t]
write("us_checking_type_column.csv", lines, t, dict(STD, layout=lay(sign="TypeColumn", date_format="MonthDayYear"),
      min_confidence=0.8, notes_contain=["Type column says whether money went out or came in"]))

# 6. Dollar signs, thousands separators and parentheses for negatives.
t = [("2026-10-02", -1234, "STARBUCKS STORE 05521 SEATTLE WA"),
     ("2026-10-05", 123456, "TAX REFUND"),
     ("2026-10-09", -250000, "LINDEN PROPERTY MGMT"),
     ("2026-10-16", -4567, "WALGREENS #1234 CHICAGO IL"),
     ("2026-10-23", 9900, "VENMO CASHOUT"),
     ("2026-10-30", -8800, "PG&E")]
lines = ["Date,Payee,Amount"] + [row([mdy(D(d)), p, amt(a, neg="paren", pre="$")]) for d, a, p in t]
write("us_parentheses_dollar.csv", lines, t, dict(STD, layout=lay(sign="Standard", date_format="MonthDayYear"),
      min_confidence=0.8))

# 7. UK statement with DR/CR suffixes on amounts and balances.
t = [("2026-10-01", -1234, "TESCO STORES 3456"),
     ("2026-10-03", -5000, "DIRECT DEBIT OCTOPUS ENERGY"),
     ("2026-10-06", 210000, "SALARY NORTHWIND LTD"),
     ("2026-10-15", -899, "NETFLIX.COM"),
     ("2026-10-22", -45000, "RENT STANDING ORDER"),
     ("2026-10-29", 1250, "INTEREST")]
bal = running(50000, t)
lines = ["Date,Details,Amount,Balance"] + [
    row([dmy(D(d)), p, amt(abs(a)) + (" DR" if a < 0 else " CR"), amt(b) + " CR"]) for (d, a, p), b in zip(t, bal)]
write("uk_cr_dr_suffix.csv", lines, t, dict(STD, layout=lay(sign="Standard", date_format="DayMonthYear"),
      min_confidence=0.8, account={"balance_minor": bal[-1]}, notes_contain=["marked DR"]))

# 8. Card statement: unmarked charges, payments marked CR, "05 Oct 2026" dates.
t = [("2026-10-02", -4520, "WOOLSTONE MARKET"),
     ("2026-10-05", -1890, "CITY PARKING"),
     ("2026-10-09", 25000, "PAYMENT RECEIVED - THANK YOU"),
     ("2026-10-14", -6400, "HARBOURSIDE FUEL"),
     ("2026-10-20", -999, "STREAMFLIX")]
lines = ["Date,Transaction Details,Amount"] + [
    row([f"{D(d).day:02d} {MONTHS[D(d).month - 1]} {D(d).year}", p, amt(abs(a)) + (" CR" if a > 0 else "")])
    for d, a, p in t]
write("card_cr_suffix_named.csv", lines, t, dict(STD, layout=lay(sign="Inverted", date_format="Named"),
      min_confidence=0.8, notes_contain=["marked CR are money in"]))

# 9. Named-month dates with a comma inside ("Oct 5, 2026"), every field quoted.
t = [("2026-10-01", -1599, "HULU 877-8244858 CA"),
     ("2026-10-05", -4200, "CHIPOTLE 1234"),
     ("2026-10-12", 300000, "PAYROLL"),
     ("2026-10-19", -2350, "SUBWAY 00123"),
     ("2026-10-31", -1000, "HALLOWEEN STORE")]
lines = [row(["Date", "Description", "Amount"], force=True)] + [
    row([f"{MONTHS[D(d).month - 1]} {D(d).day}, {D(d).year}", p, amt(a, thou="")], force=True) for d, a, p in t]
write("us_named_month_dates.csv", lines, t, dict(STD, layout=lay(sign="Standard", date_format="Named"),
      min_confidence=0.8))

# 10. No header at all (date, amount, "*", blank, description): columns found from contents.
t = [("2026-10-01", -450, "PURCHASE AUTHORIZED ON 09/30 BLUE BOTTLE COFFEE OAKLAND CA S586278657789512 CARD 1234"),
     ("2026-10-02", -6512, "PURCHASE AUTHORIZED ON 10/01 SAFEWAY #1234 SAN JOSE CA S386275539501234 CARD 1234"),
     ("2026-10-03", 250000, "NORTHWIND LOGIST PAYROLL 261003 0000123 JORDAN EXAMPLE"),
     ("2026-10-14", -12000, "ONLINE TRANSFER TO SAVINGS XXXXXX1234 REF #IB0123 ON 10/14/26"),
     ("2026-10-20", -2500, "ATM WITHDRAWAL AUTHORIZED ON 10/20 MAIN ST"),
     ("2026-10-27", -8800, "PG&E WEB ONLINE 261027 1234567890")]
lines = [row([mdy(D(d)), amt(a, thou=""), "*", "", p], force=True) for d, a, p in t]
write("us_no_header.csv", lines, t, dict(STD,
      layout=lay(sign="Standard", date_format="MonthDayYear", has_header=False), max_confidence=0.79,
      notes_contain=["no header row"]))

# 11. Two-digit years, single-digit days, Withdrawals/Deposits columns.
t = [("2026-10-01", -3500, "LINDEN GYM"),
     ("2026-10-05", 90000, "MOBILE DEPOSIT"),
     ("2026-10-09", -6043, "KROGER #512"),
     ("2026-10-13", -1200, "PARKING METER"),
     ("2026-10-27", -15000, "CITY WATER UTIL")]
lines = ["Date,Description,Withdrawals,Deposits"] + [
    row([mdy(D(d), pad=False, yy=True), p, amt(-a) if a < 0 else "", amt(a) if a > 0 else ""]) for d, a, p in t]
write("us_two_digit_years.csv", lines, t, dict(STD,
      layout=lay(sign="DebitCreditColumns", date_format="MonthDayYear"), min_confidence=0.8))

# 12. CRLF, quoted memo spanning two lines, doubled quotes.
t = [("2026-10-02", -2500, "HARBOR HARDWARE", 'Paint, brushes\r\nand "drop cloth"'),
     ("2026-10-04", -1250, "CORNER BAKERY", 'Birthday "cake" order'),
     ("2026-10-09", 50000, "TRANSFER FROM SAVINGS", ""),
     ("2026-10-16", -7800, "LINDEN ELECTRIC", "Account 5521\r\nOctober")]
lines = ["Date,Description,Memo,Amount"] + [row([iso(D(d)), p, m, amt(a, thou="")]) for d, a, p, m in t]
write("us_quoted_multiline_crlf.csv", lines, [x[:3] for x in t], dict(STD,
      layout=lay(sign="Standard", date_format="YearMonthDay"), min_confidence=0.8,
      checks=[{"index": 0, "field": "memo", "value": 'Paint, brushes and "drop cloth"'},
              {"index": 1, "field": "line", "value": 4}, {"index": 3, "field": "line", "value": 6}]),
      newline="\r\n")

# 13. Trailing delimiters on every line and a ragged short row.
lines = ["Date,Description,Debit,Credit,Balance,",
         "10/01/2026,COFFEE CART,3.75,,996.25,",
         "10/02/2026,PAYCHECK,,1500.00,2496.25,",
         "10/06/2026,GROCERY OUTLET,54.10",
         "10/13/2026,LIBRARY FINE,2.00,,2440.15,",
         "10/20/2026,BIKE SHOP,120.00,,2320.15,,,"]
t = [("2026-10-01", -375, "COFFEE CART"), ("2026-10-02", 150000, "PAYCHECK"), ("2026-10-06", -5410, "GROCERY OUTLET"),
     ("2026-10-13", -200, "LIBRARY FINE"), ("2026-10-20", -12000, "BIKE SHOP")]
write("us_trailing_delims_ragged.csv", lines, t, dict(STD,
      layout=lay(sign="DebitCreditColumns", date_format="MonthDayYear"), min_confidence=0.8), newline="\r\n")

# 14. Classic Mac line endings (CR only).
t = [("2026-10-03", -2000, "FARMERS MARKET"), ("2026-10-11", -899, "STREAMFLIX"),
     ("2026-10-15", 120000, "PAYROLL"), ("2026-10-24", -4500, "HAIRCUT")]
lines = ["Date,Description,Amount"] + [row([iso(D(d), "/"), p, amt(a, thou="")]) for d, a, p in t]
write("us_cr_only_line_endings.csv", lines, t, dict(STD, layout=lay(sign="Standard", date_format="YearMonthDay"),
      min_confidence=0.8), newline="\r")

# 15. Timestamps; pending rows have no posting date and fall back to the transaction date.
t = [("2026-10-04", -1250, "TST* JOES PIZZA 44", "2026-10-03 09:15:22", "2026-10-04 00:00:00"),
     ("2026-10-08", -5000, "SHELL OIL 57444", "2026-10-07 18:40:01", "2026-10-08 00:00:00"),
     ("2026-10-16", 75000, "VENMO CASHOUT", "2026-10-15 11:02:13", "2026-10-16 00:00:00"),
     ("2026-10-30", -899, "SPOTIFY P0F3A2B1C", "2026-10-30 18:01:09", "")]
lines = ["Transaction Date,Posting Date,Description,Amount"] + [row([tx, po, p, amt(a, thou="")]) for d, a, p, tx, po in t]
write("us_timestamps_pending.csv", lines, [x[:3] for x in t], dict(STD,
      layout=lay(sign="Standard", date_format="YearMonthDay"), min_confidence=0.8))

# 16. UK current account: Paid out / Paid in with pound signs and a transaction-code Type column.
t = [("2026-10-02", -1234, "TESCO STORES 3456", "DEB"), ("2026-10-05", -8500, "OCTOPUS ENERGY", "DD"),
     ("2026-10-13", 210000, "NORTHWIND LTD SALARY", "BGC"), ("2026-10-20", -95000, "RENT LINDEN LETTINGS", "SO"),
     ("2026-10-28", 4000, "ALEX SAMPLE", "FPI")]
bal = running(150000, t)
lines = ["Date,Type,Description,Paid out,Paid in,Balance"] + [
    row([dmy(D(d)), ty, p, amt(-a, pre="£") if a < 0 else "", amt(a, pre="£") if a > 0 else "", amt(b, pre="£")])
    for (d, a, p, ty), b in zip(t, bal)]
write("uk_paid_out_in.csv", lines, [x[:3] for x in t], dict(STD,
      layout=lay(sign="DebitCreditColumns", date_format="DayMonthYear"), min_confidence=0.8,
      account={"currency": "GBP", "balance_minor": bal[-1]},
      checks=[{"index": 0, "field": "memo", "value": "DEB"}, {"index": 0, "field": "currency", "value": "GBP"}]))

# 17. UTF-8 with BOM, Money Out / Money In.
t = [("2026-10-01", -320, "CORNER SHOP"), ("2026-10-04", -2999, "GYM MEMBERSHIP"),
     ("2026-10-17", 50000, "TRANSFER FROM JOINT"), ("2026-10-25", -1550, "CINEMA")]
bal = running(80000, t)
lines = ["Date,Description,Money Out,Money In,Balance"] + [
    row([dmy(D(d)), p, amt(-a) if a < 0 else "", amt(a) if a > 0 else "", amt(b)]) for (d, a, p), b in zip(t, bal)]
write("uk_money_out_in_bom.csv", lines, t, dict(STD, encoding="Utf8Bom",
      layout=lay(sign="DebitCreditColumns", date_format="DayMonthYear"), min_confidence=0.8), bom=b"\xef\xbb\xbf")
print("us ok")
