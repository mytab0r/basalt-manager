#!/bin/bash
# Setup development environment for basalt-manager
# Installs skills, plugins, and configures git hooks

set -e

echo "=== Basalt Manager Dev Environment Setup ==="

# Check prerequisites
command -v node >/dev/null 2>&1 || { echo "Error: node required"; exit 1; }
command -v npm >/dev/null 2>&1 || { echo "Error: npm required"; exit 1; }
command -v cargo >/dev/null 2>&1 || { echo "Error: cargo required (rustup)"; exit 1; }
command -v gh >/dev/null 2>&1 || { echo "Warning: gh CLI not found (optional for Projects integration)"; }

echo "✓ Prerequisites check passed"

# Install frontend dependencies
echo "→ Installing npm dependencies..."
npm ci

# Install Rust dependencies (check only)
echo "→ Checking Rust dependencies..."
cd src-tauri && cargo check && cd ..

echo "✓ Dependencies installed"

# Setup git hooks
echo "→ Installing git hooks..."
mkdir -p .git/hooks
cat > .git/hooks/pre-commit << 'HOOK'
#!/bin/bash
# Pre-commit hook: run design lint
python scripts/lint_hardcodes.py src/ 2>&1 | grep -q "FAIL" && {
  echo "✗ Design lint failed. Fix hardcoded values or add ds-allow-hardcode comments."
  exit 1
}
python scripts/check_no_emoji.py src/ 2>&1 | grep -q "FAIL" && {
  echo "✗ Emoji check failed. Remove emoji from UI code."
  exit 1
}
echo "✓ Pre-commit checks passed"
HOOK
chmod +x .git/hooks/pre-commit

echo "✓ Git hooks installed"

# Install Claude Code skills (if claude CLI available)
if command -v claude >/dev/null 2>&1; then
  echo "→ Installing Claude Code skills..."
  # ui-craft skill (custom)
  mkdir -p ~/.claude/skills/ui-craft 2>/dev/null || true
  # design-doctrine from plugin87/ux-ui-agent-skills
  npx -y ux-ui-agent-skills@latest init --agent claude 2>&1 | grep -q "Done" && echo "✓ Design skills installed"
else
  echo "⚠ Claude CLI not found, skipping skills installation"
fi

# Initialize GitHub Projects (if gh available and repo exists)
if command -v gh >/dev/null 2>&1 && gh repo view >/dev/null 2>&1; then
  echo "→ GitHub repo detected"
  echo "  To create Projects board manually:"
  echo "  1. Go to https://github.com/$(gh repo view --json nameWithOwner -q .nameWithOwner)/projects"
  echo "  2. Create new project with Board layout"
  echo "  3. Add columns: Backlog, Spec, In Progress, Review, Done"
  echo "  4. Link to this repo"
else
  echo "⚠ Not in a git repo or gh not authenticated, skipping Projects setup"
fi

echo ""
echo "=== Setup complete ==="
echo ""
echo "Next steps:"
echo "1. Review docs/spec-flow.md for spec-driven workflow"
echo "2. Create first Issue using template in .github/ISSUE_TEMPLATE/"
echo "3. Set up GitHub Projects board (instructions above)"
echo "4. Start development: npm run tauri dev"
