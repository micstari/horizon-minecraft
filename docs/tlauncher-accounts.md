# TLauncher accounts

Beside Microsoft accounts ([microsoft-account.md](microsoft-account.md)), the launcher signs in
TLauncher accounts (tlauncher.org). A TLauncher account plays singleplayer and LAN; it never joins
online-mode servers.

## Signing in

- **Window:** Settings → Account → **Sign in with TLauncher** (both looks), or **Sign in with
  TLauncher** on the screen that asks for an account before Play. Enter the TLauncher username (or
  email) and password. The password field is masked and can't be copied out.
- **Terminal:** `horizon-launcher account tlauncher` asks for the username, then the password with
  the terminal's echo off. The password is never an argument or a flag.
- **MCP:** `account_sign_in_tlauncher` always refuses: the sign-in needs the password, and MCP calls
  must never carry one.

The password goes to `https://auth.tlauncher.org/skin/authentication/authenticate` once, in the
request that signs in, and is kept nowhere: not in the keychain, the state shown to the window or
MCP, a log or an error. Its requests follow no redirects (one would replay the password to another
host) and go through the player's proxy like every sign-in.

## What it does and doesn't do

- **No session service.** TLauncher's token is the launcher's only: it renews the sign-in once a
  day (`…/refresh`, with the token and client token, never the password) and is never written to
  the game's session file, put on a command line, sent to any game server, Mojang or Microsoft, or
  logged. The game gets `{"name", "uuid", "user_type": "tlauncher"}`: who plays, no token.
- **Plays and downloads without Microsoft.** While the TLauncher sign-in holds, the account passes
  the owner gate and authorizes downloading the game, its assets, libraries and Java from Mojang,
  as TLauncher itself does, with no Microsoft request. When TLauncher doesn't answer, an account
  already signed in keeps playing on what it kept (a download then waits for an answer); only a
  refusal, or a token now for another profile, asks for a new sign-in.
- **Worlds keep the account's UUID.** Singleplayer worlds, also when opened to the LAN, belong to
  the TLauncher account's own UUID, as in TLauncher, so a world copied from there keeps its player,
  pets, advancements and stats.
- **LAN in offline mode.** A TLauncher host opens its world to the LAN in offline mode; its own
  name is still refused to anyone else there.
- **No online-mode servers, Realms, chat signing, reports or friends.** The game asks no Mojang or
  Microsoft service for a TLauncher account; an online-mode server says it needs a Microsoft
  account. Offline-mode servers work as for any offline player.
- **Not for Java instances.** Mojang's own game takes a Microsoft session; a Java instance plays as
  a Microsoft account signed in beside it, or says to sign one in.
- Accounts are kept under `tl<uuid>` in the keychain, so a TLauncher and a Microsoft account of
  the same UUID never share secrets. `accounts.json` entries saved before this have no `provider`
  and stay Microsoft.

## Importing TLauncher worlds

Home → Worlds → **Import world folder…** or **Import backup zip…**, or
`horizon-launcher worlds import <path> [--instance …]`, copies a world into the instance's
`saves/`: a world folder (TLauncher's `.minecraft/saves/<world>`, or a folder holding exactly one
world), or a zip of one (TLauncher's and the game's own backups). The source is only read, never
locked, moved or changed, and `~/.minecraft` is never written. The copy is named after the source
folder, `<name> (1)`… when that name is taken. From a zip, entries that would land outside the new
folder, links and the world's `session.lock` are left out, and a zip that unpacks to more than a
world holds is refused.

## Updates

This build of the launcher never replaces itself: the official launcher it would update to has no
TLauncher sign-in. It still says when a newer launcher is out. Set `HORIZON_LAUNCHER_SELF_UPDATE=1`
to let it update itself anyway.

TLauncher's API is undocumented and may change.
