// SPDX-License-Identifier: GPL-3.0-only

use crate::i18n::I18n;
use authenticator_app::{AppError, ImportError, ImportProvider, ImportSummary};
use std::path::Path;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImportSource {
    TwoFas,
    Aegis,
    Authy,
    Bitwarden,
    Ente,
    Google,
    LastPass,
    Microsoft,
    ProtonAuthenticator,
    ProtonPass,
}

pub(crate) const IMPORT_SOURCE_ORDER: [ImportSource; 10] = [
    ImportSource::TwoFas,
    ImportSource::Aegis,
    ImportSource::Authy,
    ImportSource::Bitwarden,
    ImportSource::Ente,
    ImportSource::Google,
    ImportSource::LastPass,
    ImportSource::Microsoft,
    ImportSource::ProtonAuthenticator,
    ImportSource::ProtonPass,
];

#[cfg(test)]
const GOOGLE_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Transfer accounts > Export accounts.",
    "This creates one or more QR codes that can be imported here.",
];
#[cfg(test)]
const TWOFAS_IMPORT_LINES: &[&str] = &[
    "Go to Settings > 2FAS Backup > Export.",
    "This creates a 2FAS file that can be imported here.",
];
#[cfg(test)]
const AEGIS_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Import & Export > Export.",
    "This creates a JSON or TXT file that can be imported here.",
];
#[cfg(test)]
const BITWARDEN_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Export.",
    "This creates a JSON or CSV file that can be imported here.",
];
#[cfg(test)]
const ENTE_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Data > Export codes.",
    "Choose Plain text. This creates a TXT file that can be imported here.",
];
#[cfg(test)]
const LASTPASS_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Transfer accounts > Export accounts to file.",
    "This creates a JSON file that can be imported here.",
];
#[cfg(test)]
const PROTON_AUTHENTICATOR_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Export.",
    "This creates a JSON file that can be imported here.",
];
#[cfg(test)]
const PROTON_PASS_IMPORT_LINES: &[&str] = &[
    "Go to Settings > Export.",
    "Choose ZIP. This creates a ZIP file that can be imported here.",
];
#[cfg(test)]
const AUTHY_IMPORT_LINES: &[&str] = &[
    "Authy does not currently provide a supported bulk export.",
    "Import your codes manually for now.",
];
#[cfg(test)]
const MICROSOFT_IMPORT_LINES: &[&str] = &[
    "Microsoft Authenticator does not currently provide a supported bulk export.",
    "Import your codes manually for now.",
];

const IMPORT_EXT_2FAS: &[&str] = &["2fas"];
const IMPORT_EXT_AEGIS: &[&str] = &["json", "txt"];
const IMPORT_EXT_BITWARDEN: &[&str] = &["json", "csv"];
const IMPORT_EXT_ENTE: &[&str] = &["txt"];
const IMPORT_EXT_GOOGLE: &[&str] = &["png", "jpg", "jpeg"];
const IMPORT_EXT_LASTPASS: &[&str] = &["json"];
const IMPORT_EXT_PROTON_AUTHENTICATOR: &[&str] = &["json"];
const IMPORT_EXT_PROTON_PASS: &[&str] = &["zip"];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImportModalStep {
    SourcePicker,
    Instructions,
    Password,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct ImportRunReport {
    pub(crate) files: usize,
    pub(crate) imported: usize,
    pub(crate) skipped: usize,
    pub(crate) failed_files: Vec<String>,
    pub(crate) skipped_examples: Vec<String>,
}

pub(crate) fn import_source_label(source: ImportSource) -> &'static str {
    match source {
        ImportSource::TwoFas => "2FAS",
        ImportSource::Aegis => "Aegis",
        ImportSource::Authy => "Authy",
        ImportSource::Bitwarden => "Bitwarden",
        ImportSource::Ente => "Ente",
        ImportSource::Google => "Google",
        ImportSource::LastPass => "LastPass",
        ImportSource::Microsoft => "Microsoft",
        ImportSource::ProtonAuthenticator => "Proton Authenticator",
        ImportSource::ProtonPass => "Proton Pass",
    }
}

pub(crate) fn import_source_supported(source: ImportSource) -> bool {
    !matches!(source, ImportSource::Authy | ImportSource::Microsoft)
}

pub(crate) fn import_source_allows_multiple_files(source: ImportSource) -> bool {
    matches!(source, ImportSource::Google)
}

pub(crate) fn import_source_can_retry_with_password(source: ImportSource) -> bool {
    matches!(
        source,
        ImportSource::TwoFas
            | ImportSource::Aegis
            | ImportSource::Ente
            | ImportSource::ProtonAuthenticator
    )
}

#[cfg(test)]
pub(crate) fn import_source_instruction(source: ImportSource) -> &'static [&'static str] {
    match source {
        ImportSource::TwoFas => TWOFAS_IMPORT_LINES,
        ImportSource::Aegis => AEGIS_IMPORT_LINES,
        ImportSource::Authy => AUTHY_IMPORT_LINES,
        ImportSource::Bitwarden => BITWARDEN_IMPORT_LINES,
        ImportSource::Ente => ENTE_IMPORT_LINES,
        ImportSource::Google => GOOGLE_IMPORT_LINES,
        ImportSource::LastPass => LASTPASS_IMPORT_LINES,
        ImportSource::Microsoft => MICROSOFT_IMPORT_LINES,
        ImportSource::ProtonAuthenticator => PROTON_AUTHENTICATOR_IMPORT_LINES,
        ImportSource::ProtonPass => PROTON_PASS_IMPORT_LINES,
    }
}

#[cfg(test)]
pub(crate) fn import_source_file_hint(source: ImportSource) -> &'static str {
    match source {
        ImportSource::TwoFas => "Expected file: .2fas.",
        ImportSource::Aegis => "Expected file: .json or .txt.",
        ImportSource::Authy => "No supported export format.",
        ImportSource::Bitwarden => "Expected file: .json or .csv.",
        ImportSource::Ente => "Expected file: .txt.",
        ImportSource::Google => "Use the camera or select PNG/JPEG QR images.",
        ImportSource::LastPass => "Expected file: .json.",
        ImportSource::Microsoft => "No supported export format.",
        ImportSource::ProtonAuthenticator => "Expected file: .json.",
        ImportSource::ProtonPass => "Expected file: .zip.",
    }
}

pub(crate) fn import_source_instruction_texts(source: ImportSource, i18n: &I18n) -> Vec<String> {
    match source {
        ImportSource::Google => vec![
            i18n.text("import-google-instruction-1"),
            i18n.text("import-google-instruction-2"),
        ],
        ImportSource::TwoFas => vec![
            i18n.text("import-twofas-instruction-1"),
            i18n.text("import-twofas-instruction-2"),
        ],
        ImportSource::Aegis => vec![
            i18n.text("import-aegis-instruction-1"),
            i18n.text("import-aegis-instruction-2"),
        ],
        ImportSource::Bitwarden => vec![
            i18n.text("import-bitwarden-instruction-1"),
            i18n.text("import-bitwarden-instruction-2"),
        ],
        ImportSource::Ente => vec![
            i18n.text("import-ente-instruction-1"),
            i18n.text("import-ente-instruction-2"),
        ],
        ImportSource::LastPass => vec![
            i18n.text("import-lastpass-instruction-1"),
            i18n.text("import-lastpass-instruction-2"),
        ],
        ImportSource::ProtonAuthenticator => vec![
            i18n.text("import-proton-authenticator-instruction-1"),
            i18n.text("import-proton-authenticator-instruction-2"),
        ],
        ImportSource::ProtonPass => vec![
            i18n.text("import-proton-pass-instruction-1"),
            i18n.text("import-proton-pass-instruction-2"),
        ],
        ImportSource::Authy => vec![
            i18n.text("import-authy-instruction-1"),
            i18n.text("import-authy-instruction-2"),
        ],
        ImportSource::Microsoft => vec![
            i18n.text("import-microsoft-instruction-1"),
            i18n.text("import-microsoft-instruction-2"),
        ],
    }
}

pub(crate) fn import_source_file_hint_text(source: ImportSource, i18n: &I18n) -> String {
    match source {
        ImportSource::TwoFas => i18n.text("import-hint-twofas"),
        ImportSource::Aegis => i18n.text("import-hint-aegis"),
        ImportSource::Authy => i18n.text("import-hint-unsupported"),
        ImportSource::Bitwarden => i18n.text("import-hint-bitwarden"),
        ImportSource::Ente => i18n.text("import-hint-ente"),
        ImportSource::Google => i18n.text("import-hint-google"),
        ImportSource::LastPass => i18n.text("import-hint-lastpass"),
        ImportSource::Microsoft => i18n.text("import-hint-unsupported"),
        ImportSource::ProtonAuthenticator => i18n.text("import-hint-proton-authenticator"),
        ImportSource::ProtonPass => i18n.text("import-hint-proton-pass"),
    }
}

fn import_source_allowed_extensions(source: ImportSource) -> &'static [&'static str] {
    match source {
        ImportSource::TwoFas => IMPORT_EXT_2FAS,
        ImportSource::Aegis => IMPORT_EXT_AEGIS,
        ImportSource::Authy | ImportSource::Microsoft => &[],
        ImportSource::Bitwarden => IMPORT_EXT_BITWARDEN,
        ImportSource::Ente => IMPORT_EXT_ENTE,
        ImportSource::Google => IMPORT_EXT_GOOGLE,
        ImportSource::LastPass => IMPORT_EXT_LASTPASS,
        ImportSource::ProtonAuthenticator => IMPORT_EXT_PROTON_AUTHENTICATOR,
        ImportSource::ProtonPass => IMPORT_EXT_PROTON_PASS,
    }
}

fn import_source_extension_label(source: ImportSource) -> String {
    import_source_allowed_extensions(source)
        .iter()
        .map(|extension| format!(".{extension}"))
        .collect::<Vec<_>>()
        .join(" / ")
}

pub(crate) fn import_source_has_valid_extension(source: ImportSource, path: &Path) -> bool {
    let allowed = import_source_allowed_extensions(source);
    !allowed.is_empty()
        && file_extension(path)
            .as_deref()
            .is_some_and(|extension| allowed.contains(&extension))
}

pub(crate) fn import_source_extension_error(
    source: ImportSource,
    path: &Path,
    i18n: &I18n,
) -> Option<String> {
    if import_source_has_valid_extension(source, path) {
        return None;
    }

    let expected = import_source_extension_label(source);
    if expected.is_empty() {
        return Some(i18n.text_with_two_str(
            "import-extension-unsupported",
            "file",
            &display_file_name(path),
            "source",
            import_source_label(source),
        ));
    }

    Some(i18n.text_with_three_str(
        "import-extension-expected",
        "file",
        &display_file_name(path),
        "source",
        import_source_label(source),
        "extensions",
        &expected,
    ))
}

pub(crate) fn import_source_provider_for_path(
    source: ImportSource,
    path: &Path,
    has_password: bool,
) -> Option<ImportProvider> {
    let extension = file_extension(path);
    let provider = match source {
        ImportSource::TwoFas => ImportProvider::TwoFas,
        ImportSource::Aegis if extension.as_deref() == Some("txt") => ImportProvider::AegisTxt,
        ImportSource::Aegis => ImportProvider::AegisJson,
        ImportSource::Bitwarden if extension.as_deref() == Some("csv") => {
            ImportProvider::BitwardenCsv
        }
        ImportSource::Bitwarden => ImportProvider::BitwardenJson,
        ImportSource::Ente if has_password => ImportProvider::EnteEncrypted,
        ImportSource::Ente => ImportProvider::EnteTxt,
        ImportSource::Google => ImportProvider::GoogleAuthenticatorQrImage,
        ImportSource::LastPass => ImportProvider::LastPassJson,
        ImportSource::ProtonAuthenticator if has_password => {
            ImportProvider::ProtonAuthenticatorEncryptedJson
        }
        ImportSource::ProtonAuthenticator => ImportProvider::ProtonAuthenticatorJson,
        ImportSource::ProtonPass => ImportProvider::ProtonPassZip,
        ImportSource::Authy | ImportSource::Microsoft => return None,
    };
    Some(provider)
}

fn file_extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| extension.to_ascii_lowercase())
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ImportFailureReason {
    MissingPassword,
    BadPassword,
    Other(String),
}

impl ImportFailureReason {
    pub(crate) fn from_app_error(error: &AppError) -> Self {
        match error {
            AppError::ImportExport(ImportError::MissingPassword) => Self::MissingPassword,
            AppError::ImportExport(ImportError::BadPassword) => Self::BadPassword,
            _ => Self::Other(error.to_string()),
        }
    }
}

pub(crate) fn apply_import_summary_to_report(report: &mut ImportRunReport, summary: ImportSummary) {
    report.imported += summary.imported.len();
    report.skipped += summary.skipped.len();
    report.skipped_examples.extend(
        summary
            .skipped
            .into_iter()
            .take(3)
            .map(|failure| format!("{}: {}", failure.context, failure.message)),
    );
}

pub(crate) fn import_run_detail(report: &ImportRunReport, i18n: &I18n) -> String {
    let mut detail = i18n.text_with_three_str(
        "import-run-detail",
        "imported",
        &report.imported.to_string(),
        "files",
        &report.files.to_string(),
        "skipped",
        &report.skipped.to_string(),
    );
    if !report.failed_files.is_empty() {
        detail.push(' ');
        detail.push_str(&i18n.text_with_str(
            "import-run-failed-files",
            "count",
            &report.failed_files.len().to_string(),
        ));
        detail.push(' ');
        detail.push_str(
            &i18n.text_with_str(
                "import-run-details",
                "details",
                &report
                    .failed_files
                    .iter()
                    .take(3)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
        );
    }
    if !report.skipped_examples.is_empty() {
        detail.push(' ');
        detail.push_str(&i18n.text_with_str(
            "import-run-examples",
            "examples",
            &report.skipped_examples.join("; "),
        ));
    }
    detail
}

pub(crate) fn import_result_notification(report: &ImportRunReport, i18n: &I18n) -> String {
    if report.imported == 0 {
        return import_empty_notification(report, i18n);
    }

    let mut message = import_success_label(report.imported, i18n);
    if report.skipped > 0 {
        message.push_str("; ");
        message.push_str(&i18n.text_with_str(
            "import-notification-skipped",
            "items",
            &import_item_count(report.skipped, i18n),
        ));
    }
    if !report.failed_files.is_empty() {
        message.push_str("; ");
        message.push_str(&i18n.text_with_str(
            "import-notification-failed",
            "files",
            &import_file_count(report.failed_files.len(), i18n),
        ));
    }
    message
}

fn import_success_label(count: usize, i18n: &I18n) -> String {
    i18n.text_with_str(
        "import-notification-success",
        "codes",
        &import_code_count(count, i18n),
    )
}

fn import_empty_notification(report: &ImportRunReport, i18n: &I18n) -> String {
    if !report.failed_files.is_empty() {
        if report.failed_files.len() == 1 {
            i18n.text("import-empty-selected-file-failed")
        } else {
            i18n.text_with_str(
                "import-empty-files-failed",
                "files",
                &import_file_count(report.failed_files.len(), i18n),
            )
        }
    } else if report.skipped > 0 {
        i18n.text_with_str(
            "import-empty-nothing-skipped",
            "items",
            &import_item_count(report.skipped, i18n),
        )
    } else {
        i18n.text("import-empty-nothing")
    }
}

fn import_code_count(count: usize, i18n: &I18n) -> String {
    i18n.text_with_number("import-code-count", "count", count as i64)
}

fn import_item_count(count: usize, i18n: &I18n) -> String {
    i18n.text_with_number("import-item-count", "count", count as i64)
}

fn import_file_count(count: usize, i18n: &I18n) -> String {
    i18n.text_with_number("import-file-count", "count", count as i64)
}

pub(crate) fn import_failure_message(
    source: ImportSource,
    file_name: &str,
    reason: ImportFailureReason,
    i18n: &I18n,
) -> String {
    match reason {
        ImportFailureReason::MissingPassword if import_source_can_retry_with_password(source) => {
            i18n.text_with_str(
                "import-failure-needs-password",
                "source",
                import_source_label(source),
            )
        }
        ImportFailureReason::MissingPassword => i18n.text_with_two_str(
            "import-failure-protected-not-supported",
            "file",
            file_name,
            "source",
            import_source_label(source),
        ),
        ImportFailureReason::BadPassword => i18n.text("import-failure-wrong-password"),
        ImportFailureReason::Other(error) => {
            i18n.text_with_two_str("import-failure-generic", "file", file_name, "error", &error)
        }
    }
}

fn display_file_name(path: &Path) -> String {
    path.file_name()
        .and_then(|name| name.to_str())
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| path.display().to_string())
}
