# Security

## Reporting a vulnerability

Please report it privately through GitHub: the **Security** tab of this repository, then **Report a vulnerability**. Don't open a public issue for it. This is a one-person project, so expect a reply in days rather than hours.

## The deliberate posture

Zyme OS is a dedicated single-user studio machine, not a hardened multi-user server. These are choices, not bugs, so please don't report them:

- **One person per machine.** There is no log-out, user switching or Users settings. The only account is `user`.
- **Autologin on tty1.** The machine boots straight to the desktop.
- **`user` has passwordless `sudo`.**
- **No account password by default.**
- **Releases are signed by hand**, with a key that is never in CI. CI builds and checks; it can't sign.
- **LAN games are for trusted networks.** Impress (a party game) listens on TCP port 47277 and broadcasts on UDP 47278 so rounds can be found. It's meant for a home or studio network you trust, not the open internet.

Anything beyond this is in scope: a bug that lets a file, a network peer or a web page run code or reach outside what the app is meant to do, a flaw in how we build or distribute packages and ISOs, and so on.
