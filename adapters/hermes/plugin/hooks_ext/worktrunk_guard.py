"""Fail-closed guard for direct Git branch and worktree creation."""

GUARDED_PROFILE = "default"
GUARDED_TOOL = "terminal"
SUBCOMMAND_TIMEOUT_SECONDS = 5


def _block(message):
    return {"action": "block", "message": message}


def _failed(error):
    return _block(f"foundation worktrunk-guard failed ({error}); terminal command blocked")


def _profile():
    from hermes_cli.profiles import current_profile_name

    profile = current_profile_name(default=GUARDED_PROFILE)
    if not isinstance(profile, str) or not profile:
        raise ValueError("could not determine active Hermes profile")
    return profile


def _interpret(result):
    """Map the subcommand's JSON reply to a hook result (None = allow).

    Only `{}` allows and only `{"action": "block", ...}` blocks with its own
    message. Anything else (missing, malformed) is blocked.
    """
    if result is None:
        return _block("foundation worktrunk-guard returned no output; terminal command blocked")
    if result.get("action") == "block":
        message = result.get("message")
        usable = isinstance(message, str) and message
        return _block(message if usable else "blocked by foundation worktrunk-guard")
    if result == {}:
        return None
    return _block("foundation worktrunk-guard returned an invalid response; terminal command blocked")


def _check(core, kwargs, profile):
    """Ask the Rust subcommand about this tool call; a failure to ask blocks."""
    payload = {**core.payload("pre_tool_call", kwargs), "profile": profile}
    try:
        result = core.run_subcommand(
            "worktrunk-guard", payload, strict=True, timeout=SUBCOMMAND_TIMEOUT_SECONDS
        )
    except core.HookFailure as error:
        return _failed(error)
    return _interpret(result)


def _guard(core, kwargs):
    if kwargs.get("tool_name") != GUARDED_TOOL:
        return None
    try:
        profile = _profile()
    except Exception as error:  # noqa: BLE001 - fail closed when profile identity is unavailable
        return _failed(error)
    if profile != GUARDED_PROFILE:
        return None
    return _check(core, kwargs, profile)


def register(ctx, core):
    ctx.register_hook("pre_tool_call", lambda **kwargs: _guard(core, kwargs))
