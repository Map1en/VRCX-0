use std::sync::Arc;

use vrcx_0_application::social::UserNoteStore;
use vrcx_0_application_core::Result;
use vrcx_0_contracts::memos::UserNoteOutput;
use vrcx_0_core::OwnerId;
use vrcx_0_persistence::{memos, DatabaseService};

#[derive(Clone)]
pub struct LocalUserNoteStore {
    db: Arc<DatabaseService>,
}

impl LocalUserNoteStore {
    pub fn new(db: Arc<DatabaseService>) -> Self {
        Self { db }
    }
}

impl UserNoteStore for LocalUserNoteStore {
    fn list(&self, owner: &OwnerId) -> Result<Vec<UserNoteOutput>> {
        memos::memo_list_user_notes(&self.db, owner.clone()).map_err(crate::Error::from)
    }

    fn sync(
        &self,
        owner: &OwnerId,
        remote: &[UserNoteOutput],
        removed: &[UserNoteOutput],
    ) -> Result<()> {
        memos::memo_sync_user_notes(&self.db, owner, remote, removed).map_err(crate::Error::from)
    }

    fn save(&self, owner: &OwnerId, note: &UserNoteOutput) -> Result<()> {
        memos::memo_save_user_note(&self.db, owner, note).map_err(crate::Error::from)
    }
}
