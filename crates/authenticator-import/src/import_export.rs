// SPDX-License-Identifier: GPL-3.0-only

use authenticator_domain::{AuthenticatorItem, DomainError};
use proton_authenticator::{
    AuthenticatorClient, ImportResult as ProtonImportResult, parse_2fas_file, parse_aegis_json,
    parse_aegis_txt, parse_bitwarden_csv, parse_bitwarden_json, parse_ente_encrypted,
    parse_ente_txt, parse_google_authenticator_totp, parse_lastpass_json, parse_pass_zip,
    parse_proton_authenticator_export, parse_proton_authenticator_export_with_password,
    qr::parse_qr_code,
};
use thiserror::Error;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ImportProvider {
    TwoFas,
    AegisJson,
    AegisTxt,
    BitwardenCsv,
    BitwardenJson,
    EnteTxt,
    EnteEncrypted,
    GoogleAuthenticatorUri,
    GoogleAuthenticatorQrImage,
    LastPassJson,
    ProtonAuthenticatorJson,
    ProtonAuthenticatorEncryptedJson,
    ProtonPassZip,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ImportSummary {
    pub imported: Vec<AuthenticatorItem>,
    pub skipped: Vec<ImportFailure>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportFailure {
    pub context: String,
    pub message: String,
}

#[derive(Debug, Error)]
pub enum ImportError {
    #[error("import provider requires valid UTF-8 text")]
    InvalidUtf8,
    #[error("password is required for this import")]
    MissingPassword,
    #[error("QR code was not found in the selected image")]
    QrCodeNotFound,
    #[error("provider parser failed: {0}")]
    Parser(String),
    #[error("domain conversion failed: {0}")]
    Domain(#[from] DomainError),
    #[error("export failed: {0}")]
    Export(String),
}

pub fn import_items(
    provider: ImportProvider,
    bytes: &[u8],
    password: Option<&str>,
) -> Result<ImportSummary, ImportError> {
    let result = match provider {
        ImportProvider::GoogleAuthenticatorQrImage => {
            let input = parse_qr_code(bytes).ok_or(ImportError::QrCodeNotFound)?;
            parse_google_authenticator_totp(&input)
                .map_err(|e| ImportError::Parser(format!("{e:?}")))?
        }
        ImportProvider::ProtonPassZip => {
            parse_pass_zip(bytes).map_err(|e| ImportError::Parser(format!("{e:?}")))?
        }
        _ => {
            let input = std::str::from_utf8(bytes).map_err(|_| ImportError::InvalidUtf8)?;
            parse_text_provider(provider, input, password)?
        }
    };
    to_summary(result)
}

pub fn export_items(items: &[AuthenticatorItem]) -> Result<String, ImportError> {
    let client = AuthenticatorClient::new();
    let entries = items
        .iter()
        .map(AuthenticatorItem::to_entry)
        .collect::<authenticator_domain::Result<Vec<_>>>()?;
    client
        .export_entries(entries)
        .map_err(|e| ImportError::Export(format!("{e:?}")))
}

pub fn export_items_with_password(
    items: &[AuthenticatorItem],
    password: &str,
) -> Result<String, ImportError> {
    let client = AuthenticatorClient::new();
    let entries = items
        .iter()
        .map(AuthenticatorItem::to_entry)
        .collect::<authenticator_domain::Result<Vec<_>>>()?;
    client
        .export_entries_with_password(entries, password)
        .map_err(|e| ImportError::Export(format!("{e:?}")))
}

fn parse_text_provider(
    provider: ImportProvider,
    input: &str,
    password: Option<&str>,
) -> Result<ProtonImportResult, ImportError> {
    match provider {
        ImportProvider::TwoFas => parse_2fas_file(input, password.map(ToOwned::to_owned))
            .map_err(|e| ImportError::Parser(format!("{e:?}"))),
        ImportProvider::AegisJson => parse_aegis_json(input, password.map(ToOwned::to_owned))
            .map_err(|e| ImportError::Parser(format!("{e:?}"))),
        ImportProvider::AegisTxt => {
            parse_aegis_txt(input).map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::BitwardenCsv => {
            parse_bitwarden_csv(input).map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::BitwardenJson => {
            parse_bitwarden_json(input).map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::EnteTxt => {
            parse_ente_txt(input).map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::EnteEncrypted => {
            let password = password.ok_or(ImportError::MissingPassword)?;
            parse_ente_encrypted(input, password).map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::GoogleAuthenticatorUri => parse_google_authenticator_totp(input)
            .map_err(|e| ImportError::Parser(format!("{e:?}"))),
        ImportProvider::GoogleAuthenticatorQrImage => {
            unreachable!("QR image provider is handled before text parsing")
        }
        ImportProvider::LastPassJson => {
            parse_lastpass_json(input).map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::ProtonAuthenticatorJson => parse_proton_authenticator_export(input)
            .map_err(|e| ImportError::Parser(format!("{e:?}"))),
        ImportProvider::ProtonAuthenticatorEncryptedJson => {
            let password = password.ok_or(ImportError::MissingPassword)?;
            parse_proton_authenticator_export_with_password(input, password)
                .map_err(|e| ImportError::Parser(format!("{e:?}")))
        }
        ImportProvider::ProtonPassZip => {
            unreachable!("zip provider is handled before text parsing")
        }
    }
}

fn to_summary(result: ProtonImportResult) -> Result<ImportSummary, ImportError> {
    let mut imported = Vec::with_capacity(result.entries.len());
    for (idx, entry) in result.entries.into_iter().enumerate() {
        imported.push(AuthenticatorItem::from_entry(entry, idx as f64, None)?);
    }
    Ok(ImportSummary {
        imported,
        skipped: result
            .errors
            .into_iter()
            .map(|e| ImportFailure {
                context: e.context,
                message: e.message,
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use authenticator_domain::{EntryType, NewItem, OtpAlgorithm};

    struct RealImportFixture {
        name: &'static str,
        provider: ImportProvider,
        bytes: &'static [u8],
        password: Option<&'static str>,
    }

    fn item() -> AuthenticatorItem {
        NewItem {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: "alice".to_string(),
            note: "note".to_string(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        }
        .into_item(0.0)
        .unwrap()
    }

    fn assert_imported_items_are_usable(name: &str, summary: ImportSummary) {
        assert!(
            !summary.imported.is_empty(),
            "{name} should import at least one item"
        );
        for item in &summary.imported {
            assert!(!item.secret.is_empty(), "{name}: {:?}", item);
            assert!(
                !item.issuer.is_empty() || !item.name.is_empty(),
                "{name}: {:?}",
                item
            );
            assert!(item.period > 0, "{name}: {:?}", item);
            assert!(item.digits > 0, "{name}: {:?}", item);
        }
    }

    fn assert_fixture_imports(fixture: RealImportFixture) {
        let imported = import_items(fixture.provider, fixture.bytes, fixture.password)
            .unwrap_or_else(|err| panic!("{} should import: {err}", fixture.name));

        assert_imported_items_are_usable(fixture.name, imported);
    }

    #[test]
    fn proton_export_round_trips() {
        let exported = export_items(&[item()]).unwrap();
        let imported = import_items(
            ImportProvider::ProtonAuthenticatorJson,
            exported.as_bytes(),
            None,
        )
        .unwrap();
        assert_eq!(imported.imported.len(), 1);
        assert_eq!(imported.imported[0].issuer, "Example");
        assert_eq!(imported.imported[0].secret, "JBSWY3DPEHPK3PXP");
    }

    #[test]
    fn proton_authenticator_json_imports_real_export_shape() {
        let exported = export_items(&[item()]).unwrap();
        let imported = import_items(
            ImportProvider::ProtonAuthenticatorJson,
            exported.as_bytes(),
            None,
        )
        .unwrap();

        assert_imported_items_are_usable("Proton Authenticator JSON", imported);
    }

    #[test]
    fn encrypted_proton_export_requires_password_and_round_trips() {
        let exported = export_items_with_password(&[item()], "passphrase").unwrap();
        assert!(matches!(
            import_items(
                ImportProvider::ProtonAuthenticatorEncryptedJson,
                exported.as_bytes(),
                None
            ),
            Err(ImportError::MissingPassword)
        ));
        let imported = import_items(
            ImportProvider::ProtonAuthenticatorEncryptedJson,
            exported.as_bytes(),
            Some("passphrase"),
        )
        .unwrap();
        assert_eq!(imported.imported.len(), 1);
    }

    #[test]
    fn encrypted_proton_authenticator_json_imports_real_export_shape() {
        let exported = export_items_with_password(&[item()], "passphrase").unwrap();
        let imported = import_items(
            ImportProvider::ProtonAuthenticatorEncryptedJson,
            exported.as_bytes(),
            Some("passphrase"),
        )
        .unwrap();

        assert_imported_items_are_usable("Proton Authenticator encrypted JSON", imported);
    }

    #[test]
    fn real_supported_import_fixtures_import_items() {
        for fixture in [
            RealImportFixture {
                name: "2FAS",
                provider: ImportProvider::TwoFas,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/2fas/decrypted.2fas"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Aegis JSON",
                provider: ImportProvider::AegisJson,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/aegis/aegis-json-unencrypted.json"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Aegis TXT",
                provider: ImportProvider::AegisTxt,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/aegis/aegis-txt.txt"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Bitwarden JSON",
                provider: ImportProvider::BitwardenJson,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/bitwarden/bitwarden.json"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Bitwarden CSV",
                provider: ImportProvider::BitwardenCsv,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/bitwarden/bitwarden.csv"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Ente TXT",
                provider: ImportProvider::EnteTxt,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/ente/plain.txt"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Google Authenticator QR image",
                provider: ImportProvider::GoogleAuthenticatorQrImage,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/qr/GoogleAuthenticatorExport_1.png"
                ),
                password: None,
            },
            RealImportFixture {
                name: "LastPass JSON",
                provider: ImportProvider::LastPassJson,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/lastpass/lastpass.json"
                ),
                password: None,
            },
            RealImportFixture {
                name: "Proton Pass ZIP",
                provider: ImportProvider::ProtonPassZip,
                bytes: include_bytes!(
                    "../../../../proton-pass-common/proton-authenticator/test_data/authenticator/pass/PassExport.zip"
                ),
                password: None,
            },
        ] {
            assert_fixture_imports(fixture);
        }
    }

    #[test]
    fn google_authenticator_qr_image_import_uses_core_qr_parser() {
        let image = include_bytes!(
            "../../../../proton-pass-common/proton-authenticator/test_data/qr/GoogleAuthenticatorExport_1.png"
        );

        let imported = import_items(ImportProvider::GoogleAuthenticatorQrImage, image, None)
            .expect("Google Authenticator QR image should import");

        assert!(!imported.imported.is_empty());
    }

    #[test]
    fn google_authenticator_qr_image_import_rejects_non_images() {
        assert!(matches!(
            import_items(
                ImportProvider::GoogleAuthenticatorQrImage,
                b"not an image",
                None
            ),
            Err(ImportError::QrCodeNotFound)
        ));
    }
}
