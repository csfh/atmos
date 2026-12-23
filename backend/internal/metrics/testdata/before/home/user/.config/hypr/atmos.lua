-- Settings changed in Atmos. `atmos reset` takes them back.
hl.workspace_rule({ workspace = "4", monitor = "eDP-1", persistent = true }) -- atmos:workspace.4
hl.env("OMARCHY_SCREENSHOT_DIR", "/home/user/Shots") -- atmos:env.OMARCHY_SCREENSHOT_DIR
hl.gesture({ fingers = 3, direction = "horizontal", action = "workspace" }) -- atmos:workspaces.swipe
