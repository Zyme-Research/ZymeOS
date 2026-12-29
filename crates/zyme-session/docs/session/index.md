# Session logs and crashes

The session is everything you see after logging in: the windows, the bars and the apps. It keeps a log of each login, so a crash can be looked into after logging in again.

## Where the logs are

The last 5 logins are kept in `~/.local/state/zyme`:

- `session.log` is the current one.
- `session.log.1` is the one before it, and so on to `session.log.4`, the oldest.

The first line has the time of the login, the versions, and the connected displays with the mode and scale they were set to. The last line says how the session ended.

## After a crash

If Wayfire, which manages the windows, crashes, the screen returns to the console. Log in again there (or type `exit` if you're still logged in). One line on the console names the log of the session that crashed, for 3 seconds, and then the session starts.

To read that log in a [Terminal](terminal):

```
less ~/.local/state/zyme/session.log.1
```

A session that was cut off, by a power cut for example, says in its log that its end wasn't recorded. Nothing is shown on the console for it.

## Core dumps

A program that crashes leaves a core dump: a copy of its memory at that moment. In a [Terminal](terminal):

- `coredumpctl list` lists them, the newest last.
- `coredumpctl info wayfire` shows Wayfire's newest one, with the signal that ended it and what each of its threads was doing. Use another program's name for its own: `coredumpctl info zyme-shell`.
- `coredumpctl dump wayfire -o wayfire.core` saves it to a file, to send with a report. It holds whatever the program had in memory, so send it only to someone you trust.

Old core dumps are removed automatically.

A Zyme app that stops because of an error it found itself leaves no core dump. The shell's error is in the session's log.
