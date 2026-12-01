#!/usr/bin/env bash
# PostToolUse (Bash): registra todo comando executado pelo Claude em .claude/logs/auditoria.jsonl
set -uo pipefail
DIR="${CLAUDE_PROJECT_DIR:-$(pwd)}/.claude/logs"
mkdir -p "$DIR"
jq -c --arg ts "$(date -Is)" --arg user "$USER" '{
  ts: $ts,
  user: $user,
  session: .session_id,
  command: .tool_input.command,
  description: .tool_input.description,
  interrupted: (.tool_response.interrupted // false)
}' >> "$DIR/auditoria.jsonl" 2>/dev/null
exit 0
