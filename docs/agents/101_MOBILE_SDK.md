# Human - Mobile SDK

"然后在此基础上做安卓和iOS客户端的适配"

---

# Agent - Mobile SDK

## Scope

Accept Android shield and iOS passport requests for local server accounts on the CN 7.3 SDK
paths. Use the existing password policy, device header, login limits, plugin checks and account
store. Do not change a client app, accept credentials from another service, or change a running
deployment. Allow up to 15 SDK, storage and documentation files and about 500 handwritten lines
including tests. The separate digest fix touches the version schema, its golden test and the
recovery instructions; the release itself did not ship those fields.

## Design

- The Android SDK uses `/hk4e_cn` for shield, combo and SDK configuration. Keep the global and
  bare paths. Register the CN passport endpoints separately. Leave region selection and hotfix
  lookup on the existing exact version strings `CNRELAndroid7.3.0` and `CNRELiOS7.3.0`.
- `loginByPassword` uses the existing passport handler with a CN response for the new path.
  `verify` takes a nested `token`, `exchange` a nested `src_token` and `dst_token_type`.
  Only a local type 1 session can verify or request a type 4 grant. An empty `mid` lets the
  account store resolve the owner; an explicit one must identify the same account.
- `Accounts::issue_mobile_grant(&AccountRow, UnixMillis) -> Result<IssuedToken, AccountError>`
  issues a distinct short-lived `TokenKind::MobileGrant` for the CN combo granter. Store only the
  hash and revoke grants on account deletion and password changes. The CN granter may receive
  an empty uid. Take a grant once, check its expiry, owner and standing, and issue a combo for
  that account. Ordinary shield sessions still use `issue_combo` and their explicit uid.
- `Accounts::redeem_mobile_grant(Option<AccountId>, &str, UnixMillis)` consumes a grant for
  one combo. An unknown grant cannot substitute for a session. The database stores only a hash
  with a discriminator distinct from sessions, web sign-ins and combos.
- The released 7.3 `PlayerLoginRsp` omits both resource digest strings, despite dispatch and
  the game using the same hotfix row. Check the non-empty wire bytes separately against the
  two published 7.3 field numbers, 952 (`client_md5`) and 604 (`client_silence_md5`).
- No proxy fallback, shared account, decryption fallback or new client security hooks.

## Verification

- Test the local SDK through its existing HTTP harness with isolated accounts and fixture keys:
  Android shield and combo, iOS password login, cached session, exchange and combo, wrong user,
  missing device, wrong token kind, expired or reused grant and unchanged global paths.
- The client must trust the deployment's SDK keys. Verify Android and iOS sign-in, world entry
  and reconnect separately against real devices. Without local instructions, leave the catalogue
  checks open. The server-side tests alone do not show the apps can enter a world.
