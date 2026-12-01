"""European, multi-currency, UTF-16 and odd-layout delimited fixtures."""
from common import D, amt, mdy, dmy, iso, row, write, running

U8 = {"format": "Delimited", "encoding": "Utf8"}
W1252 = {"format": "Delimited", "encoding": "Windows1252"}


def lay(**kw):
    base = {"has_header": True, "skip_rows": 0, "skip_footer_rows": 0}
    base.update(kw)
    return base


def eu(a, **kw):
    """1.234,56 style."""
    return amt(a, dec=",", thou=".", **kw)


# 18. German bank: Windows-1252, semicolons, preamble, value date, payee + purpose, currency column.
t = [("2026-10-01", -123456, "Lindenau Wohnbau GmbH", "Miete Oktober"),
     ("2026-10-05", -2345, "REWE Markt GmbH", "Kartenzahlung girocard"),
     ("2026-10-08", 285000, "Northwind Logistik AG", "Gehalt Oktober"),
     ("2026-10-15", -480, "Bäckerei Müller", "Kartenzahlung"),
     ("2026-10-22", -1999, "Café Zur Börse", "Kartenzahlung"),
     ("2026-10-30", -600, "Stadtbank Lindenau", "Kontoführung")]
lines = ["Kontoinhaber;Max Mustermann", "Konto;Girokonto", "Kontonummer;DE00 0000 0000 0012 3456 78",
         "Zeitraum;01.10.2026 - 31.10.2026", "",
         "Buchungstag;Valuta;Auftraggeber/Empfänger;Verwendungszweck;Betrag;Währung"]
lines += [row([dmy(D(d), "."), dmy(D(d), "."), p, m, eu(a), "EUR"], ";") for d, a, p, m in t]
lines += ["Kontostand am 31.10.2026;;;;1.234,56;EUR"]
write("de_bank_1252_preamble.csv", lines, [x[:3] for x in t], dict(W1252,
      layout=lay(sign="Standard", date_format="DayMonthYear", decimal="Comma", delimiter=";", skip_rows=5,
                 skip_footer_rows=1),
      min_confidence=0.8, account={"number_masked": "••••5678", "kind": "checking", "currency": "EUR"},
      checks=[{"index": 0, "field": "memo", "value": "Miete Oktober"}, {"index": 3, "field": "currency", "value": "EUR"}],
      notes_contain=["decimal comma", "day/month/year"]), encoding="cp1252")

# 19. German Soll/Haben columns with running Saldo, UTF-8.
t = [("2026-10-02", -5490, "Edeka Center", "EC-Karte"), ("2026-10-06", -123456, "Hausverwaltung Linde", "Miete"),
     ("2026-10-14", 310000, "Northwind Logistik AG", "Lohn/Gehalt"), ("2026-10-27", -2990, "Stadtwerke Lindenau", "Strom")]
bal = running(250000, t)
lines = ["Buchungsdatum;Empfänger;Verwendungszweck;Soll;Haben;Saldo"] + [
    row([dmy(D(d), "."), p, m, eu(-a) if a < 0 else "", eu(a) if a > 0 else "", eu(b)], ";")
    for (d, a, p, m), b in zip(t, bal)]
write("de_soll_haben.csv", lines, [x[:3] for x in t], dict(U8,
      layout=lay(sign="DebitCreditColumns", date_format="DayMonthYear", decimal="Comma", delimiter=";"),
      min_confidence=0.8, account={"balance_minor": bal[-1]}))

# 20. German S/H (Soll/Haben) indicator column with unsigned amounts.
t = [("2026-10-01", -8999, "Möbelhaus Eiche"), ("2026-10-04", 12000, "Erstattung Krankenkasse"),
     ("2026-10-18", -450, "Parkhaus Mitte"), ("2026-10-25", -3300, "Tankstelle Nord")]
lines = ["Datum;Text;Betrag;S/H"] + [row([dmy(D(d), "."), p, eu(abs(a)), "S" if a < 0 else "H"], ";") for d, a, p in t]
write("de_sh_indicator.csv", lines, t, dict(U8,
      layout=lay(sign="TypeColumn", date_format="DayMonthYear", decimal="Comma", delimiter=";"), min_confidence=0.8))

# 21. French bank: Windows-1252, Débit/Crédit, no-break-space thousands, preamble.
t = [("2026-10-02", -4210, "CARTE X1234 CARREFOUR MARKET"), ("2026-10-07", -123450, "PRLV SEPA LOYER TILLEULS"),
     ("2026-10-12", 245000, "VIR SALAIRE NORTHWIND FRANCE"), ("2026-10-19", -1890, "CARTE X1234 BOULANGERIE DUPONT"),
     ("2026-10-26", -5990, "PRLV SEPA FREE MOBILE")]
lines = ["Relevé de compte;Compte courant n° 00012345678", "Période;du 01/10/2026 au 31/10/2026", "",
         "Date;Libellé;Débit;Crédit"]
lines += [row([dmy(D(d)), p, amt(-a, dec=",", thou=" ") if a < 0 else "",
               amt(a, dec=",", thou=" ") if a > 0 else ""], ";") for d, a, p in t]
write("fr_debit_credit_1252.csv", lines, t, dict(W1252,
      layout=lay(sign="DebitCreditColumns", date_format="DayMonthYear", decimal="Comma", delimiter=";", skip_rows=3),
      min_confidence=0.8, account={"number_masked": "••••5678", "kind": "checking"}), encoding="cp1252")

# 22. French: UTF-8 BOM, signed Montant with narrow no-break space thousands and a euro sign.
t = [("2026-10-03", -2750, "PAIEMENT CB BOULANGERIE DES TILLEULS"), ("2026-10-09", -123456, "VIREMENT LOYER"),
     ("2026-10-16", 198000, "VIREMENT SALAIRE"), ("2026-10-28", -999, "PRLV SEPA MUSIQUEFLUX")]
lines = ["Date opération;Date valeur;Libellé;Montant"] + [
    row([dmy(D(d)), dmy(D(d)), p, amt(a, dec=",", thou=" ", post=" €")], ";") for d, a, p in t]
write("fr_montant_bom_nnbsp.csv", lines, t, dict(U8, encoding="Utf8Bom",
      layout=lay(sign="Standard", date_format="DayMonthYear", decimal="Comma", delimiter=";", currency="EUR"),
      min_confidence=0.8, account={"currency": "EUR"}), bom=b"\xef\xbb\xbf")

# 23. Spanish: Fecha / Concepto / Importe / Saldo.
t = [("2026-10-01", -3550, "COMPRA EN MERCADONA VALENCIA, TARJ. :*1234"), ("2026-10-05", -78000, "RECIBO ALQUILER"),
     ("2026-10-15", 175000, "NOMINA NORTHWIND IBERIA"), ("2026-10-20", -1240, "PANADERÍA MUÑOZ"),
     ("2026-10-29", -4500, "RECIBO LUZ")]
bal = running(120000, t)
lines = ["Fecha;Concepto;Importe;Saldo"] + [row([dmy(D(d)), p, eu(a), eu(b)], ";") for (d, a, p), b in zip(t, bal)]
write("es_importe_saldo.csv", lines, t, dict(U8,
      layout=lay(sign="Standard", date_format="DayMonthYear", decimal="Comma", delimiter=";"), min_confidence=0.8,
      account={"balance_minor": bal[-1]}))

# 24. Spanish Cargo/Abono, pipe-delimited, dashes in dates.
t = [("2026-10-02", -2290, "PAGO EN FARMACIA DEL VALLE"), ("2026-10-09", 50000, "TRASPASO DESDE AHORRO"),
     ("2026-10-13", -6480, "COMPRA SUPERMERCADO ROBLE"), ("2026-10-24", -1500, "CUOTA GIMNASIO")]
bal = running(40000, t)
lines = ["Fecha Operación|Concepto|Cargo|Abono|Saldo"] + [
    row([dmy(D(d), "-"), p, eu(-a) if a < 0 else "", eu(a) if a > 0 else "", eu(b)], "|") for (d, a, p), b in zip(t, bal)]
write("es_cargo_abono_pipe.txt", lines, t, dict(U8,
      layout=lay(sign="DebitCreditColumns", date_format="DayMonthYear", decimal="Comma", delimiter="|"),
      min_confidence=0.8))

# 25. Dutch: everything quoted, comma delimiter with decimal-comma amounts, YYYYMMDD, Af/Bij.
t = [("2026-10-01", -2345, "Albert Heijn 1234", "BA", "Betaalautomaat", "Pasvolgnr: 001"),
     ("2026-10-03", 260000, "Northwind Nederland BV", "GT", "Online bankieren", "Salaris oktober"),
     ("2026-10-11", -95000, "Woonstichting De Linde", "IC", "Incasso", "Huur oktober"),
     ("2026-10-21", -1250, "Fietsenmaker Jansen", "BA", "Betaalautomaat", "Pasvolgnr: 001")]
lines = [row(["Datum", "Naam / Omschrijving", "Rekening", "Tegenrekening", "Code", "Af Bij", "Bedrag (EUR)",
              "Mutatiesoort", "Mededelingen"], force=True)]
lines += [row([iso(D(d), ""), p, "NL00BANK0123456789", "NL00BANK0987654321", c, "Af" if a < 0 else "Bij",
               amt(abs(a), dec=",", thou=""), ms, med], force=True) for d, a, p, c, ms, med in t]
write("nl_af_bij.csv", lines, [x[:3] for x in t], dict(U8,
      layout=lay(sign="TypeColumn", date_format="YearMonthDay", decimal="Comma", delimiter=",", currency="EUR"),
      min_confidence=0.8, account={"currency": "EUR"},
      checks=[{"index": 1, "field": "memo", "value": "Salaris oktober"}]))

# 26. Portuguese: Windows-1252 accents, Data / Descrição / Valor / Saldo.
t = [("2026-10-02", -1890, "Padaria São João"), ("2026-10-06", -4520, "Farmácia Conceição"),
     ("2026-10-15", 165000, "Ordenado Northwind Portugal"), ("2026-10-27", -60000, "Renda Outubro")]
bal = running(90000, t)
lines = ["Data;Descrição;Valor;Saldo"] + [row([dmy(D(d)), p, eu(a), eu(b)], ";") for (d, a, p), b in zip(t, bal)]
write("pt_valor_1252.csv", lines, t, dict(W1252,
      layout=lay(sign="Standard", date_format="DayMonthYear", decimal="Comma", delimiter=";"), min_confidence=0.8),
      encoding="cp1252")

# 27. Italian: Dare/Avere, accounting + value dates with dashes.
t = [("2026-10-01", -85000, "AFFITTO OTTOBRE"), ("2026-10-08", -3260, "PAGAMENTO POS ESSELUNGA MILANO"),
     ("2026-10-16", 210000, "STIPENDIO NORTHWIND ITALIA"), ("2026-10-23", -1800, "PAGAMENTO POS BAR CENTRALE")]
lines = ["Data contabile;Data valuta;Descrizione;Dare;Avere"] + [
    row([dmy(D(d), "-"), dmy(D(d), "-"), p, eu(-a) if a < 0 else "", eu(a) if a > 0 else ""], ";") for d, a, p in t]
write("it_dare_avere.csv", lines, t, dict(U8,
      layout=lay(sign="DebitCreditColumns", date_format="DayMonthYear", decimal="Comma", delimiter=";"),
      min_confidence=0.8))

# 28. Swiss: apostrophe thousands and a decimal point despite the semicolon delimiter.
t = [("2026-10-01", -184000, "Miete Oktober"), ("2026-10-05", -4520, "Migros Zürich HB"),
     ("2026-10-15", 652000, "Lohn Northwind Schweiz AG"), ("2026-10-28", -12550, "SBB Halbtax")]
bal = running(1000000, t)
lines = ["Konto;CH00 0000 0000 0000 1234 5", "Währung;CHF", "",
         "Datum;Buchungstext;Betrag;Saldo"] + [
    row([dmy(D(d), "."), p, amt(a, thou="'"), amt(b, thou="'")], ";") for (d, a, p), b in zip(t, bal)]
write("ch_apostrophe_thousands.csv", lines, t, dict(U8,
      layout=lay(sign="Standard", date_format="DayMonthYear", decimal="Dot", delimiter=";", skip_rows=3, currency="CHF"),
      min_confidence=0.8, account={"currency": "CHF", "number_masked": "••••2345"}))

# 29. Per-row currency: JPY has no minor units, KWD has three.
t = [("2026-10-01", -1250, "COFFEE STAND", "USD", "-12.50"), ("2026-10-02", -1200, "KONBINI TOKYO", "JPY", "-1,200"),
     ("2026-10-03", -12345, "SOUQ KUWAIT", "KWD", "-12.345"), ("2026-10-04", -999, "MUSEUM SHOP", "EUR", "-9.99"),
     ("2026-10-05", 50000, "TOP UP", "USD", "500.00")]
lines = ["Date,Description,Amount,Currency"] + [row([iso(D(d)), p, s, c]) for d, a, p, c, s in t]
write("multi_currency.csv", lines, [x[:3] for x in t], dict(U8,
      layout=lay(sign="Standard", date_format="YearMonthDay", decimal="Dot", delimiter=","), min_confidence=0.8,
      checks=[{"index": 1, "field": "currency", "value": "JPY"}, {"index": 1, "field": "amount_minor", "value": -1200},
              {"index": 2, "field": "currency", "value": "KWD"}, {"index": 2, "field": "amount_minor", "value": -12345}]))

# 30-32. UTF-16 exports (Excel "Unicode text": UTF-16LE + tabs), with and without BOM, and BE.
t = [("2026-10-02", -1599, "Café Lindenblüte"), ("2026-10-09", -4200, "Grocer & Co"),
     ("2026-10-14", 99900, "Payroll"), ("2026-10-23", -2500, "Bookshop")]
lines = ["Date\tDescription\tAmount"] + [row([mdy(D(d)), p, amt(a, thou="")], "\t") for d, a, p in t]
write("excel_unicode_text_utf16le.txt", lines, t, dict(U8, encoding="Utf16Le",
      layout=lay(sign="Standard", date_format="MonthDayYear", delimiter="\t"), min_confidence=0.8),
      encoding="utf-16-le", bom=b"\xff\xfe", newline="\r\n")
write("utf16le_no_bom.tsv", lines, t, dict(U8, encoding="Utf16Le",
      layout=lay(sign="Standard", date_format="MonthDayYear", delimiter="\t"), min_confidence=0.8),
      encoding="utf-16-le", newline="\r\n")
lines = ["Date,Description,Amount"] + [row([mdy(D(d)), p, amt(a, thou="")]) for d, a, p in t]
write("utf16be_bom.csv", lines, t, dict(U8, encoding="Utf16Be",
      layout=lay(sign="Standard", date_format="MonthDayYear", delimiter=","), min_confidence=0.8),
      encoding="utf-16-be", bom=b"\xfe\xff")

# 33. Every date reads both ways; consecutive days favour day-first, but confidence stays low.
t = [(f"2026-10-0{i}", -100 * i, f"SHOP {i}") for i in range(1, 8)]
lines = ["Date,Description,Amount"] + [row([dmy(D(d)), p, amt(a, thou="")]) for d, a, p in t]
write("ambiguous_dates.csv", lines, t, dict(U8,
      layout=lay(sign="Standard", date_format="DayMonthYear", delimiter=","), max_confidence=0.6,
      notes_contain=["could be day/month or month/day"]))

# 34. Australian-style: no header, date, signed amount with +/-, description, balance with +.
t = [("2026-10-01", -1250, "WOOLSTONE MARKET KENSINGTON"), ("2026-10-04", -6000, "HARBOURSIDE FUEL"),
     ("2026-10-15", 320000, "SALARY NORTHWIND PTY LTD"), ("2026-10-21", -2499, "STREAMFLIX"),
     ("2026-10-30", -14000, "COUNCIL RATES")]
bal = running(200000, t)
lines = [row([dmy(D(d)), amt(a, thou="", plus=True), p, amt(b, thou="", plus=True)], force=True)
         for (d, a, p), b in zip(t, bal)]
write("au_no_header_signed.csv", lines, t, dict(U8,
      layout=lay(sign="Standard", date_format="DayMonthYear", delimiter=",", has_header=False), max_confidence=0.79,
      account={"balance_minor": bal[-1]}, checks=[{"index": 4, "field": "balance_minor", "value": bal[-1]}]))

# 35. Canadian chequing: cheque numbers, Withdrawals/Deposits, ISO dates.
t = [("2026-10-01", -45000, "CHEQUE", "123"), ("2026-10-04", -2310, "MAPLEWOOD GROCERS", ""),
     ("2026-10-15", 240000, "PAYROLL DEPOSIT", ""), ("2026-10-22", -12000, "CHEQUE", "124")]
bal = running(300000, t)
lines = ["Date,Cheque Number,Description,Withdrawals,Deposits,Balance"] + [
    row([iso(D(d)), c, p, amt(-a, thou="") if a < 0 else "", amt(a, thou="") if a > 0 else "", amt(b, thou="")])
    for (d, a, p, c), b in zip(t, bal)]
write("ca_cheque_withdrawals.csv", lines, [x[:3] for x in t], dict(U8,
      layout=lay(sign="DebitCreditColumns", date_format="YearMonthDay", delimiter=","), min_confidence=0.8,
      checks=[{"index": 0, "field": "check_number", "value": "123"}, {"index": 1, "field": "check_number", "value": None}]))

# 36. Card export where only the payment descriptions reveal the inverted signs (60 % positive).
t = [("2026-10-02", -2599, "HARBOR BOOKS"), ("2026-10-05", 40000, "AUTOPAY PAYMENT"),
     ("2026-10-11", -7450, "LINDEN GARDEN CENTER"), ("2026-10-19", 15000, "ONLINE PAYMENT THANK YOU"),
     ("2026-10-26", -1899, "CINEMA LINDENAU")]
lines = ["Date,Description,Amount"] + [row([mdy(D(d)), p, amt(-a, thou="")]) for d, a, p in t]
write("card_keywords_inverted.csv", lines, t, dict(U8,
      layout=lay(sign="Inverted", date_format="MonthDayYear", delimiter=","), min_confidence=0.8))

# 37. Reference ids and bank categories.
t = [("2026-10-01", -1299, "MUSIC STORE", "TXN-000184213", "Entertainment"),
     ("2026-10-08", -5600, "PHARMACY", "TXN-000184377", "Health"),
     ("2026-10-08", -5600, "PHARMACY", "TXN-000184378", "Health"),
     ("2026-10-20", 100000, "TRANSFER FROM SAVINGS", "TXN-000185002", "Transfer")]
lines = ["Date,Reference,Description,Category,Amount"] + [row([mdy(D(d)), r, p, c, amt(a, thou="")]) for d, a, p, r, c in t]
write("reference_ids.csv", lines, [x[:3] for x in t], dict(U8,
      layout=lay(sign="Standard", date_format="MonthDayYear", delimiter=","), min_confidence=0.8,
      checks=[{"index": 0, "field": "bank_id", "value": "TXN-000184213"},
              {"index": 2, "field": "bank_id", "value": "TXN-000184378"},
              {"index": 1, "field": "category_hint", "value": "Health"}]))

# 38. No header, but a title, a period line and a blank line before the data and a total after it.
t = [("2026-10-01", -95000, "Miete"), ("2026-10-06", -3420, "Wochenmarkt"), ("2026-10-15", 280000, "Gehalt"),
     ("2026-10-24", -1250, "Kino am Ring")]
lines = ["Umsatzliste Girokonto", "01.10.2026 - 31.10.2026", ""] + [
    row([dmy(D(d), "."), p, eu(a)], ";") for d, a, p in t] + ["Summe;;" + eu(sum(x[1] for x in t))]
write("de_no_header_preamble_total.csv", lines, t, dict(U8,
      layout=lay(sign="Standard", date_format="DayMonthYear", decimal="Comma", delimiter=";", has_header=False,
                 skip_rows=3, skip_footer_rows=1), max_confidence=0.79, account={"kind": "checking"}))
print("eu ok")
