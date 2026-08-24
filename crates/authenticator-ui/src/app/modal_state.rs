// SPDX-License-Identifier: GPL-3.0-only

use super::AddForm;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ActiveModalKind {
    AddToken,
    Sync,
    Import,
    Export,
    Backup,
    Lock,
}

pub(super) enum ActiveModal {
    AddToken(Box<AddForm>),
    Sync,
    Import,
    Export,
    Backup,
    Lock,
}

#[derive(Default)]
pub(super) struct ModalState {
    active: Option<ActiveModal>,
}

impl ActiveModal {
    pub(super) fn kind(&self) -> ActiveModalKind {
        match self {
            Self::AddToken(_) => ActiveModalKind::AddToken,
            Self::Sync => ActiveModalKind::Sync,
            Self::Import => ActiveModalKind::Import,
            Self::Export => ActiveModalKind::Export,
            Self::Backup => ActiveModalKind::Backup,
            Self::Lock => ActiveModalKind::Lock,
        }
    }

    pub(super) fn add_form(&self) -> Option<&AddForm> {
        match self {
            Self::AddToken(form) => Some(form.as_ref()),
            _ => None,
        }
    }

    pub(super) fn add_form_mut(&mut self) -> Option<&mut AddForm> {
        match self {
            Self::AddToken(form) => Some(form.as_mut()),
            _ => None,
        }
    }
}

impl ModalState {
    pub(super) fn is_open(&self, kind: ActiveModalKind) -> bool {
        self.active
            .as_ref()
            .is_some_and(|modal| modal.kind() == kind)
    }

    pub(super) fn active_kind(&self) -> Option<ActiveModalKind> {
        self.active.as_ref().map(ActiveModal::kind)
    }

    pub(super) fn add_form(&self) -> Option<&AddForm> {
        self.active.as_ref().and_then(ActiveModal::add_form)
    }

    pub(super) fn add_form_mut(&mut self) -> Option<&mut AddForm> {
        self.active.as_mut().and_then(ActiveModal::add_form_mut)
    }

    pub(super) fn activate(&mut self, modal: ActiveModal) {
        self.active = Some(modal);
    }

    pub(super) fn dismiss(&mut self, kind: ActiveModalKind) {
        if self.is_open(kind) {
            self.active = None;
        }
    }
}
