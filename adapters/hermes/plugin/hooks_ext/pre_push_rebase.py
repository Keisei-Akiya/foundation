"""Rebase onto the origin base branch before `git push` (issue #195)."""

GUARDED_PROFILE = "default"
GUARDED_TOOL = "terminal"
SUBCOMMAND_TIMEOUT_SECONDS = 25


def _block(message):
    return {"action": "block", "message": message}


def _profile():
    from hermes_cli.profiles import current_profile_name

    profile = current_profile_name(default=GUARDED_PROFILE)
    if not isinstance(profile, str) or not profile:
        raise ValueError("could not determine active Hermes profile")
    return profile


def _interpret(result):
    """Map the subcommand's JSON reply to a hook result (None = allow)."""
    if result is None:
        return _block("foundation push-rebase returned no output; terminal command blocked")
    action = result.get("action")
    if action == "block":
        message = result.get("message")
        return _block(message if isinstance(message, str) and message else "blocked by foundation push-rebase")
    if action == "modify" and isinstance(result.get("args"), dict):
        return {"action": "modify", "args": result["args"]}
    if result == {}:
        return None
    return _block("foundation push-rebase returned an invalid response; terminal command blocked")


def _command(kwargs):
    args = kwargs.get("args")
    command = args.get("command") if isinstance(args, dict) else None
    return command if isinstance(command, str) else ""


def _guard(core, kwargs):
    if kwargs.get("tool_name") != GUARDED_TOOL or "push" not in _command(kwargs):
        return None
    try:
        profile = _profile()
    except Exception as error:  # noqa: BLE001 - fail closed when profile identity is unavailable
        return _block(f"foundation push-rebase failed ({error}); terminal command blocked")
    if profile != GUARDED_PROFILE:
        return None
    payload = {**core.payload("pre_tool_call", kwargs), "profile": profile}
    try:
        result = core.run_subcommand(
            "push-rebase", payload, strict=True, timeout=SUBCOMMAND_TIMEOUT_SECONDS
        )
    except core.HookFailure as error:
        return _block(f"foundation push-rebase failed ({error}); terminal command blocked")
    return _interpret(result)


def register(ctx, core):
    ctx.register_hook("pre_tool_call", lambda **kwargs: _guard(core, kwargs))
