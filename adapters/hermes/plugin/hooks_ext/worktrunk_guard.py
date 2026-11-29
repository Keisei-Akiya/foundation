"""Fail-closed guard for direct Git branch and worktree creation."""


def _profile():
    from hermes_cli.profiles import current_profile_name

    profile = current_profile_name(default="default")
    if not isinstance(profile, str) or not profile:
        raise ValueError("could not determine active Hermes profile")
    return profile


def register(ctx, core):
    def pre(**kwargs):
        if kwargs.get("tool_name") != "terminal":
            return None

        try:
            profile = _profile()
        except Exception as error:  # noqa: BLE001 - fail closed when profile identity is unavailable
            return {
                "action": "block",
                "message": f"foundation worktrunk-guard failed ({error}); terminal command blocked",
            }
        if profile != "default":
            return None

        payload = core.payload("pre_tool_call", kwargs)
        payload["profile"] = profile
        try:
            result = core.run_subcommand("worktrunk-guard", payload, strict=True, timeout=5)
        except core.HookFailure as error:
            return {
                "action": "block",
                "message": f"foundation worktrunk-guard failed ({error}); terminal command blocked",
            }

        if result is None:
            message = "foundation worktrunk-guard returned no output; terminal command blocked"
            return {"action": "block", "message": message}
        action = result.get("action")
        if action == "block":
            message = result.get("message")
            return {
                "action": "block",
                "message": message if isinstance(message, str) and message else "blocked by foundation worktrunk-guard",
            }
        if result == {}:
            return None
        return {
            "action": "block",
            "message": "foundation worktrunk-guard returned an invalid response; terminal command blocked",
        }

    ctx.register_hook("pre_tool_call", pre)
