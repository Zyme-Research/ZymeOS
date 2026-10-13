# Logging in on the first console starts the Zyme session; the live ISO logs
# in there by itself. Other consoles and SSH keep a plain shell, and quitting
# the session returns to this one. Installed as /etc/profile.d/zyme-session.sh.
if [ -z "$WAYLAND_DISPLAY" ] && [ "$(tty)" = /dev/tty1 ] && command -v zyme-session >/dev/null; then
    zyme-session
fi
