#!/usr/bin/env bash
# One-time GitHub repository settings (ROADMAP §3.1). Run as a repo admin:
#   gh auth switch -u ifeora-emeka && bash scripts/github-settings.sh
set -euo pipefail
R="${1:-ifeora-emeka/tallo}"

label() { gh label create "$1" --repo "$R" --color "$2" --description "$3" --force; }
label "good first issue" 7057ff "Good for newcomers"
label "help wanted"      008672 "Extra attention is needed"
label "needs-triage"     ededed "Awaiting triage"
label "public-api"       d93f0b "Changes the public API (CONTRIBUTING checklist)"
label "adr"              5319e7 "Architecture decision"
label "stage-0"          fbca04 "Stage 0 foundations and POCs"
label "platform"         c5def5 "OS-specific report"
for p in windows macos linux; do label "platform:$p" 0e8a16 "Platform: $p"; done
for a in core bridge render text a11y react ui tooling docs; do label "area:$a" 1d76db "Area: $a"; done

# Private vulnerability reporting (.github/SECURITY.md) and Dependabot security updates.
gh api -X PUT "repos/$R/private-vulnerability-reporting"
gh api -X PUT "repos/$R/vulnerability-alerts"
gh api -X PUT "repos/$R/automated-security-fixes"

# Squash-only merges, delete merged branches, Discussions off until Developer Preview.
gh api -X PATCH "repos/$R" \
  -F allow_squash_merge=true -F allow_merge_commit=false -F allow_rebase_merge=false \
  -F delete_branch_on_merge=true -f squash_merge_commit_title=PR_TITLE

# Protect main: PRs + green CI on all three OSes; linear history; no force pushes.
gh api -X PUT "repos/$R/branches/main/protection" --input - <<'JSON'
{
  "required_status_checks": {
    "strict": true,
    "contexts": [
      "rust (ubuntu-latest)", "rust (macos-latest)", "rust (windows-latest)",
      "js (ubuntu-latest)", "js (macos-latest)", "js (windows-latest)",
      "cargo-deny", "conventional-title", "dco"
    ]
  },
  "enforce_admins": false,
  "required_pull_request_reviews": { "required_approving_review_count": 0 },
  "restrictions": null,
  "required_linear_history": true,
  "allow_force_pushes": false,
  "allow_deletions": false
}
JSON
echo "GitHub settings applied to $R"
