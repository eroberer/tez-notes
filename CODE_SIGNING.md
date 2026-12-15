# Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## Team roles

| Role | Members |
| --- | --- |
| Authors (committers) | Fatih Şimşek ([@eroberer](https://github.com/eroberer)) |
| Reviewers | Fatih Şimşek ([@eroberer](https://github.com/eroberer)) |
| Approvers | Fatih Şimşek ([@eroberer](https://github.com/eroberer)) |

## What gets signed

- Only `tez.exe` is signed, and only when it is built by GitHub Actions ([release workflow](.github/workflows/release.yml)) from the source code in this repository ([eroberer/tez-notes](https://github.com/eroberer/tez-notes)).
- Nothing built on a personal computer and no third-party program is ever signed.
- Every signing request is approved by hand by an Approver before it is signed.

## Privacy

Tez makes no network connections. It collects and sends no data. All data stays in local files on your computer.

## Checking the signature

In PowerShell, in the folder where you unzipped Tez:

```powershell
Get-AuthenticodeSignature .\tez.exe | Format-List Status, SignerCertificate
```

`Status` should be `Valid`, and the signer certificate should name **SignPath Foundation**. You can also right-click `tez.exe`, open **Properties** and look at the **Digital Signatures** tab.
