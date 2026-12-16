# Accounts and security

Each person signs in with their own account: their progress, their settings, the libraries open to them.

| Role | Can |
|---|---|
| **Administrator** | everything: libraries, scans, metadata (shared by all), accounts, default settings, backups; sees every library |
| **Reader** | read the libraries open to them, with their own progress, reading settings and preferences |

## Creating accounts

- **First account**: the **Setup** page while no account exists, with the **setup token** shown when Shiori starts (it changes at every launch and keeps the first comer on your network from taking over the instance). Without the interface: `shiori user add <name> --admin`.
- **Administration → Accounts**: create an account (name, role, open libraries), change its role and libraries, disable it, give it a new temporary password, sign out all its devices and tokens, remove its two-factor authentication, delete it (its progress goes with it, not the files or entries).
- A **temporary password** is shown only once and must be changed at the first sign-in.
- **Invite** (same page): instead of a password to pass on, an **invite link** with the future account's role and libraries, valid for 1, 7 or 30 days. The person opens the link, picks their name and password, and is signed in. The link is shown only once and works only once; pending invites (and expired ones) are listed below the accounts, each one revocable. An invite dies if the administrator who created it loses that role. Nobody can sign up without a link.

![Invite window: single-use link to pass on](/screens/en/ecran_invitation.jpg)

- The last active administrator can be neither demoted, nor disabled, nor deleted.

## Signing in

Name and password (8 characters at least), then the two-factor code if it is on. After several wrong passwords, Shiori makes you wait before the next attempt, longer and longer (15 minutes at most), per account and per address. A session lasts **90 days after its last use**: the tablet stays signed in as long as it is used.

## Account page

![Account page: language, theme and page-turn direction](/screens/en/ecran_compte.jpg)

- **Preferences**: language, theme and page-turn direction for this account, on all its devices.
- **Password**: changing it signs out its other devices.
- **Signed-in devices**: each session with its last use; sign out a lost device.
- **Two-factor authentication**: on top of the password, a 6-digit code from an authenticator app (Aegis, Google Authenticator, 2FAS…). Turning it on asks for the password, shows a QR code (or a key to type), checks a first code and gives **10 recovery codes**, shown only once, each replacing the phone's code once. Recommended if Shiori is open to the Internet.
- **API tokens**: so that another program reads the account's libraries and saves its progress without the password. Your password is asked to create one. A token is shown only once, outlives a password change (delete it, or "sign out all devices"), can expire (30 days, 90 days, 1 year or never) and only allows reading and progress. See [the API](/en/api/).
- **OPDS catalog**: the address to give to [another reading app](/en/guide/other-apps); just below, the one for the **reading position with KOReader** and the one to **read in Mihon**.
- **Sign out**: closes this device's session and clears the cached pages; also offers to delete downloaded volumes.
- At the bottom of the page, the installed Shiori **version** (to give when reporting a problem).

## Forgotten and lost

- **Forgotten password**: the administrator gives a new one in **Administration → Accounts**. For the administrator themselves: `shiori user password <name>`.
- **Lost phone**: a recovery code, otherwise an administrator removes two-factor authentication (**Administration → Accounts**, or `shiori user totp-reset <name>`).
