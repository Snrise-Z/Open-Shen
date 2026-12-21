use std::net::IpAddr;
use std::time::Duration;

use open_shen_data::{AccountRow, TokenKind};
use open_shen_types::{AccountId, UnixMillis};
use tracing::debug;

use crate::accounts::{
    AccountError, AccountKey, Accounts, Created, IssuedToken, Login, TokenSecret,
    check_not_deleted, keep_address,
};

pub const GAME_LOGIN_TTL: Duration = Duration::from_secs(120);

impl Accounts {
    /// A grant can buy one combo, never a new session.
    pub(crate) async fn issue_mobile_grant(
        &self,
        account: &AccountRow,
        now: UnixMillis,
    ) -> Result<IssuedToken, AccountError> {
        self.check_email_verified(account)?;
        self.issue_for_password(account, TokenKind::MobileGrant, GAME_LOGIN_TTL, now)
            .await
    }

    /// `None` lets the granter check for an ordinary shield session with an explicit uid.
    pub(crate) async fn redeem_mobile_grant(
        &self,
        requested: Option<AccountId>,
        secret: &str,
        now: UnixMillis,
    ) -> Result<Option<(IssuedToken, AccountRow)>, AccountError> {
        let key = TokenSecret::parse(secret)
            .ok_or(AccountError::TokenRejected)?
            .hash();
        let kind = TokenKind::MobileGrant;
        let Some(grant) = self.store.token(kind, key.as_str()).await? else {
            return Ok(None);
        };
        if grant.expires_at <= now || requested.is_some_and(|id| id != grant.account_id) {
            return Err(AccountError::TokenRejected);
        }

        let account = self.get(AccountKey::Id(grant.account_id)).await?;
        check_not_deleted(&account)?;
        self.check_email_verified(&account)?;
        // Only the caller that removes the row may issue a combo.
        if self.store.take_token(kind, key.as_str()).await?.is_none() {
            return Err(AccountError::TokenRejected);
        }

        let combo = self
            .issue_for_password(&account, TokenKind::Combo, self.ttl.combo, now)
            .await?;

        Ok(Some((combo, account)))
    }

    /// A single-use ticket the website passes to the client's loopback callback.
    ///
    /// `WrongPassword` when the password changed since `account` was read.
    pub async fn issue_game_login(
        &self,
        account: &AccountRow,
        now: UnixMillis,
    ) -> Result<IssuedToken, AccountError> {
        self.check_email_verified(account)?;

        self.issue_for_password(account, TokenKind::GameLogin, GAME_LOGIN_TTL, now)
            .await
    }

    /// Spends the ticket and signs in its account as a password login would.
    ///
    /// A refused ticket counts as a failed login from the address.
    pub async fn login_ticket(
        &self,
        ticket: &str,
        client: IpAddr,
        now: UnixMillis,
    ) -> Result<Login, AccountError> {
        let address = self.reserve_address_deferred(client, now)?;

        let Some(owner) = self.take_game_login(ticket, now).await? else {
            keep_address(address, client).await?;
            debug!("refused a game login ticket");
            return Err(AccountError::TokenRejected);
        };

        let account = self.get(AccountKey::Id(owner)).await?;
        let session = self.ticket_session(&account, now).await?;
        debug!("account {} logged in with a game login ticket", account.id);

        Ok(Login { account, session, created: Created::Existing })
    }

    /// A password changed since `account` was read refuses it like a spent ticket.
    async fn ticket_session(
        &self,
        account: &AccountRow,
        now: UnixMillis,
    ) -> Result<IssuedToken, AccountError> {
        check_not_deleted(account)?;
        self.check_email_verified(account)?;

        self.issue_for_password(account, TokenKind::Session, self.ttl.session, now)
            .await
            .map_err(|error| match error {
                AccountError::WrongPassword => AccountError::TokenRejected,
                other => other,
            })
    }

    /// The ticket's account, `None` for one unknown, used or expired.
    async fn take_game_login(
        &self,
        ticket: &str,
        now: UnixMillis,
    ) -> Result<Option<AccountId>, AccountError> {
        let Some(secret) = TokenSecret::parse(ticket) else {
            return Ok(None);
        };

        let hash = secret.hash();
        let token = self
            .store
            .take_token(TokenKind::GameLogin, hash.as_str())
            .await?;

        Ok(token
            .filter(|token| token.expires_at > now)
            .map(|token| token.account_id))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use open_shen_bootstrap::ConfigDoc;
    use open_shen_data::Store;

    use super::*;
    use crate::accounts::{CreateAccount, NewAccountSource};

    async fn accounts() -> (Accounts, AccountId) {
        let text = "[sdk]\npassword_transport = \"rsa_or_plain\"\n[sdk.http]\n\
                    listen = \"127.0.0.1:0\"\n[sdk.database]\nurl = \"sqlite::memory:\"\n\
                    [broker]\nkind = \"in_process\"\n";
        let config = crate::load_config(&ConfigDoc::from_parts(text, Vec::new()).unwrap()).unwrap();
        let store = Arc::new(Store::connect(&config.database).await.unwrap());
        let accounts = Accounts::new(store, &config, None);
        let new = CreateAccount {
            username: "kirara",
            email: None,
            password: "correct horse",
            permissions: None,
        };
        let id = accounts
            .create(new, NewAccountSource::Admin, UnixMillis(1))
            .await
            .unwrap()
            .id;

        (accounts, id)
    }

    #[tokio::test]
    async fn a_mobile_grant_expires_at_the_end_of_its_login_window() {
        let (accounts, id) = accounts().await;
        let owner = accounts.get(AccountKey::Id(id)).await.unwrap();
        let now = UnixMillis(1_000_000);
        let grant = accounts.issue_mobile_grant(&owner, now).await.unwrap();
        assert_eq!(grant.expires_at, now.saturating_add(GAME_LOGIN_TTL));

        let spent = accounts
            .redeem_mobile_grant(None, grant.secret.expose(), grant.expires_at)
            .await;
        assert!(matches!(spent, Err(AccountError::TokenRejected)));
    }

    #[tokio::test]
    async fn deleting_an_account_revokes_a_mobile_grant_even_after_reactivation() {
        let (accounts, id) = accounts().await;
        let owner = accounts.get(AccountKey::Id(id)).await.unwrap();
        let now = UnixMillis::now();
        let grant = accounts.issue_mobile_grant(&owner, now).await.unwrap();
        accounts.delete(id, now).await.unwrap();
        accounts.reactivate(id, now).await.unwrap();

        let spent = accounts
            .redeem_mobile_grant(Some(id), grant.secret.expose(), now)
            .await;
        assert!(matches!(spent, Ok(None)));
    }

    #[tokio::test]
    async fn a_ticket_redeemed_racing_a_new_password_gets_no_session() {
        let (accounts, id) = accounts().await;
        let now = UnixMillis(1_000_000);
        let taken = accounts.get(AccountKey::Id(id)).await.unwrap();
        let changed =
            accounts.change_password(&taken, Some("correct horse"), "battery staple", now);
        changed.await.unwrap();

        let session = accounts.ticket_session(&taken, now).await;
        assert!(matches!(session, Err(AccountError::TokenRejected)));
        let left = accounts.store.delete_tokens(id, TokenKind::Session).await;
        assert_eq!(left.unwrap(), 0);
    }
}
