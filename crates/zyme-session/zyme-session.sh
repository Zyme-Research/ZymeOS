# Logging in on the first console starts the Zyme session; the live ISO logs
# in there by itself. Other consoles and SSH keep a plain shell, and quitting
# the session returns to this one. Installed as /etc/profile.d/zyme-session.sh.
if [ -z "$WAYLAND_DISPLAY" ] && [ "$(tty)" = /dev/tty1 ] && command -v zyme-session >/dev/null; then
    # In a subshell, so the session may leave core dumps (coredumpctl) and this
    # shell's own limit stays as it was. zyme-session becomes Wayfire, so how
    # Wayfire ended is known only here: the second call writes it to the log.
    (
        ulimit -S -c unlimited 2>/dev/null
        zyme-session
        zyme-session --ended "$?"
    )
fi
