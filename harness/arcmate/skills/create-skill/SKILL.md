---
name: create-skill
description: Author a new reusable skill (SKILL.md) from a workflow the user wants repeated. Load when the user says 'remember how to do this', 'make a skill', or teaches a procedure.
---

# Create a skill

Turn a workflow the user wants repeated into a skill that loads when relevant.

## When
"Remember how to do this", "make this a skill", the user teaches a procedure, or you did the same multi-step task twice.

## Steps
1. Name: kebab-case, 2-4 words, the task not the tool (`weekly-sales-report`).
2. Description (one sentence; it decides when the skill loads): what it does plus trigger phrases ("Load when the user asks for the weekly sales report or sales.csv summaries").
3. Body (Markdown, under ~80 lines):
   - Inputs: where data comes from (paths, connector ids (from `connector_discovery`), credential handles by name, never secret values).
   - Steps: numbered, concrete and checkable, with real tool names and arguments.
   - Output: file names, format, where it is shared, message style.
   - Checks before delivering (validate_files, numbers reconcile, citations).
   - Gotchas the user corrected before.
4. Save with `create_skill` {name, description, body}; it is listed from the next turn. Check it with `skill_check` (deferred) when available.
5. Tell the user the skill name and one line on when it will be used.

## Updating
The same name overwrites: keep what still holds, add the new correction. Never put credentials, unrequested personal data or one-off details in a skill.
