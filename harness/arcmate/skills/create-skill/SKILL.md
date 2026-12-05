---
name: create-skill
description: Author a new reusable skill (SKILL.md) from a workflow the user wants repeated. Load when the user says 'remember how to do this', 'make a skill', or teaches a procedure.
---

# Create a skill

1. Ask (or infer) the trigger: when should this skill load? That becomes `description`.
2. Write steps as short imperative lines; include exact commands, paths, required output markers.
3. Call `create_skill` with name (kebab-case), description and body. It lands in the user's skill folder (highest priority) and is listed for every future session.
4. Test it: load it with `load_skill` and follow it once.
