# Privacy

Copperwick is built so your financial data never leaves your computer. This is how the app behaves; the website's privacy policy (a draft pending review) covers purchases.

## What stays on your computer — all of it

- Your ledger (accounts, transactions, budgets, rules, goals), the files you import, your questions and their answers, the categorizer's learning and your settings are stored only in Copperwick's data folder:
  - macOS `~/Library/Application Support/Copperwick`
  - Windows `%APPDATA%\Copperwick`
  - Linux `~/.local/share/copperwick`
- The ledger is encrypted (SQLCipher, AES-256). Its key is in your system keychain, a private key file, or derived from your passphrase. Backups are encrypted the same way.
- Imported bank files are read and parsed in memory; Copperwick doesn't copy them anywhere.

## What Copperwick never does

- No account or sign-in. No bank logins or aggregators.
- No analytics, telemetry, crash reporting or advertising identifiers.
- The on-device model has no network access and no database connection: it only turns your question into a query plan, which Copperwick checks and runs read-only.

## The only network requests (both optional)

1. **Update check** (on by default; Settings → Updates). At launch, Copperwick downloads a small signed file from the Copperwick website (`nearbycoder.github.io/copperwick-site/update-manifest.json`, hosted by GitHub Pages) to see if a newer version exists; installers themselves come from GitHub Releases when you choose to download one. Nothing about you or your data is sent beyond what any web request carries (your IP address and the app's version in the user agent). Turn it off for a fully silent app.
2. **Model download** (only when you choose it; Settings → On-device AI). The model file is downloaded once from Hugging Face and verified against its SHA-256. Your data and questions are never sent. You can instead import a model file you already have.

Opening the Buy page opens your browser at the Copperwick website; purchases are handled there (by Stripe), not in the app.

## Licenses

License keys are checked on your computer with a public key built into the app. Activation, deactivation and moving a license to another computer happen offline.

## Deleting everything

Quit Copperwick and delete the data folder above (and, if used, the keychain item `io.github.nearbycoder.Copperwick.ledger`). Uninstalling the app on Windows leaves your data folder in place so a reinstall finds it; delete it by hand to remove it.
