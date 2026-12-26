# VIcraft — GPL-3.0-or-later. See LICENSE.
# Shared by the hooks: the version the commit being made should carry.
# VIcraft's version is its commit count: the commit being made is number
# `git rev-list --count HEAD` + 1, plus VICRAFT_BASE. Sourced, not run.

VICRAFT_BASE=0
VICRAFT_BASE_FROM=1

# The number of the commit that is the Cth of the branch.
vicraft_number() {
  if [ "$1" -ge "$VICRAFT_BASE_FROM" ]; then echo $(($1 + VICRAFT_BASE)); else echo "$1"; fi
}

vicraft_git_dir() { git rev-parse --git-dir; }

# The command line of the git process that runs this hook (macOS / Linux
# `ps`; Git for Windows has /proc).
vicraft_parent_args() {
  ps -o args= -p "$PPID" 2>/dev/null || tr '\0' ' ' < "/proc/$PPID/cmdline" 2>/dev/null
}

# `git commit --amend` replaces HEAD instead of adding a commit.
vicraft_is_amend() {
  case " $(vicraft_parent_args) " in *" --amend "*|*" --amend="*) return 0 ;; esac
  return 1
}

vicraft_in_rebase() {
  d=$(vicraft_git_dir)
  [ -d "$d/rebase-merge" ] || [ -d "$d/rebase-apply" ]
}

vicraft_next_version() {
  if ! git rev-parse -q --verify HEAD >/dev/null; then vicraft_number 1; return; fi
  if vicraft_is_amend; then
    # The amended commit takes HEAD's place, so it keeps HEAD's number.
    vicraft_number "$(git rev-list --count HEAD)"
    return
  fi
  d=$(vicraft_git_dir)
  if [ -f "$d/MERGE_HEAD" ]; then
    # A merge commit counts the merged branch's commits too.
    n=$(git rev-list --count HEAD $(cat "$d/MERGE_HEAD"))
  else
    n=$(git rev-list --count HEAD)
  fi
  vicraft_number $((n + 1))
}
