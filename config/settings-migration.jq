def governance_allow: [
  "Bash(./target/release/governance analyze:*)",
  "Bash(./target/release/governance update)",
  "Bash(./target/release/governance help)",
  "Bash(cargo build:*)",
  "Bash(cargo test:*)",
  "Bash(lsusb:*)"
];

def governance_ask: [
  "Bash(./target/release/governance update --apply:*)",
  "Bash(./target/release/governance schedule:*)"
];

def legacy: test("scripts/(analise|atualizar|instalar-timer)\\.sh|^Bash\\(shellcheck:");

def merge_list($additions): ((. // []) | map(select(legacy | not))) as $kept
  | $kept + ($additions - $kept);

def governance_command($legacy_script; $subcommand):
  if (.command // "") | test("\\.claude/hooks/" + $legacy_script + "\\.sh")
  then .command = "\"$CLAUDE_PROJECT_DIR\"/target/release/governance " + $subcommand
  else . end;

def migrate_hooks($event; $legacy_script; $subcommand):
  if .hooks[$event] then
    .hooks[$event] |= map(.hooks |= map(governance_command($legacy_script; $subcommand)))
  else
    .hooks[$event] = [{"matcher": "Bash", "hooks": [{"type": "command",
      "command": ("\"$CLAUDE_PROJECT_DIR\"/target/release/governance " + $subcommand)}]}]
  end
  | if any(.hooks[$event][].hooks[]; (.command // "") | test("governance " + $subcommand + "$"))
    then . else
      .hooks[$event] += [{"matcher": "Bash", "hooks": [{"type": "command",
        "command": ("\"$CLAUDE_PROJECT_DIR\"/target/release/governance " + $subcommand)}]}]
    end;

.permissions.allow |= merge_list(governance_allow)
| .permissions.ask |= merge_list(governance_ask)
| .hooks //= {}
| migrate_hooks("PreToolUse"; "guarda"; "guard")
| migrate_hooks("PostToolUse"; "auditoria"; "audit")
