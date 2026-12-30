# Code signing

**Tez releases are currently unsigned.** Neither `tez.exe` nor the MSI carries a digital signature, so Windows shows the publisher as unknown and SmartScreen may show a warning. The macOS app has only an ad-hoc signature and is not notarized.

## Where releases come from

Releases are built by GitHub Actions ([release workflow](.github/workflows/release.yml)) from the source code in this repository ([eroberer/tez-notes](https://github.com/eroberer/tez-notes)). Nothing built on a personal computer is published.

## Checking a download

Every file on the [Releases page](https://github.com/eroberer/tez-notes/releases) has a `.sha256` file next to it. In PowerShell, in the download folder:

```powershell
Get-FileHash .\tez-*.zip, .\tez-*.msi -Algorithm SHA256 | Format-List Path, Hash
```

`Hash` should match the value in the `.sha256` file (upper and lower case don't matter). This shows that the download is complete and unchanged; unlike a signature, it does not prove who published it.

## Signing Tez yourself

Companies can sign `tez.exe` with their own certificate, rebuild the MSI around it and sign that too. The steps are in the [SCCM guide](docs-it/SCCM.md#imzalama) (Turkish). You can also [build Tez from source](README.md#building-from-source).

## Privacy

Tez makes no network connections. It collects and sends no data. All data stays in local files on your computer.
