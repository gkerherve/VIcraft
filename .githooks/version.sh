# LabCraft — GPL-3.0-or-later. See LICENSE.
# Shared by the hooks: the version the commit being made should carry.
# LabCraft's version is its commit count: the commit being made is number
# `git rev-list --count HEAD` + 1, plus LABCRAFT_BASE. Sourced, not run.

LABCRAFT_BASE=0
LABCRAFT_BASE_FROM=1

# The number of the commit that is the Cth of the branch.
labcraft_number() {
  if [ "$1" -ge "$LABCRAFT_BASE_FROM" ]; then echo $(($1 + LABCRAFT_BASE)); else echo "$1"; fi
}

labcraft_git_dir() { git rev-parse --git-dir; }

# The command line of the git process that runs this hook (macOS / Linux
# `ps`; Git for Windows has /proc).
labcraft_parent_args() {
  ps -o args= -p "$PPID" 2>/dev/null || tr '\0' ' ' < "/proc/$PPID/cmdline" 2>/dev/null
}

# `git commit --amend` replaces HEAD instead of adding a commit.
labcraft_is_amend() {
  case " $(labcraft_parent_args) " in *" --amend "*|*" --amend="*) return 0 ;; esac
  return 1
}

labcraft_in_rebase() {
  d=$(labcraft_git_dir)
  [ -d "$d/rebase-merge" ] || [ -d "$d/rebase-apply" ]
}

labcraft_next_version() {
  if ! git rev-parse -q --verify HEAD >/dev/null; then labcraft_number 1; return; fi
  if labcraft_is_amend; then
    # The amended commit takes HEAD's place, so it keeps HEAD's number.
    labcraft_number "$(git rev-list --count HEAD)"
    return
  fi
  d=$(labcraft_git_dir)
  if [ -f "$d/MERGE_HEAD" ]; then
    # A merge commit counts the merged branch's commits too.
    n=$(git rev-list --count HEAD $(cat "$d/MERGE_HEAD"))
  else
    n=$(git rev-list --count HEAD)
  fi
  labcraft_number $((n + 1))
}
