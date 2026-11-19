# zyme-tools: the interactive-shell set-up for the image's command-line tools.
#
# A login shell (the console, SSH) reads this from /etc/profile. Terminal starts a
# non-login shell, which never reads profile.d, so /etc/bash_completion.d/zyme-tools
# sources this file too: ~/.bashrc (from /etc/skel) loads bash-completion,
# which reads that directory. The guard keeps a login shell from doing it twice.

# Interactive bash only: sh, dash and scripts have no use for any of it.
[ -n "${BASH_VERSION:-}" ] || return 0
case $- in *i*) ;; *) return 0 ;; esac
[ -z "${ZYME_TOOLS_SH:-}" ] || return 0
ZYME_TOOLS_SH=1

# z: jump to a directory by a word of its name, ranked by how often it's used.
command -v zoxide >/dev/null && eval "$(zoxide init bash)"

# fzf's key bindings (Ctrl+R history, Ctrl+T files, Alt+C directories) and its
# ** completion. fzf 0.48 and later print both for bash.
command -v fzf >/dev/null && eval "$(fzf --bash)"

# Debian renames these two (fd and bat were taken by other packages); give
# them their usual names unless something already answers to them.
command -v fdfind >/dev/null && ! type fd >/dev/null 2>&1 && alias fd=fdfind
command -v batcat >/dev/null && ! type bat >/dev/null 2>&1 && alias bat=batcat
