@id("a-tv-reads")
forbid (principal, action, resource)
when { context.through == "tv" }
unless {
  action in
    [WordPerch::Action::"ReadLibrary",
     WordPerch::Action::"ReadOwn",
     WordPerch::Action::"ChangeOwn",
     WordPerch::Action::"UsePlugins",
     WordPerch::Action::"UseAi"]
};

@id("a-reading-app-fetches-books")
forbid (principal, action, resource)
when { context.through == "reading-app" }
unless {
  action in
    [WordPerch::Action::"ReadLibrary", WordPerch::Action::"Download"]
};

@id("an-agent-uses-ai")
forbid (principal, action, resource)
when { context.through == "agent" }
unless { action == WordPerch::Action::"UseAi" };

@id("a-key-needs-the-scope")
forbid (principal, action, resource)
when { context.through == "key" }
unless { context.scopes.contains(context.scope) };

@id("a-scope-opens-only-its-permission")
forbid (principal, action, resource)
when { context.through == "key" }
unless
{
  (context.scope == "library:read" &&
   action == WordPerch::Action::"ReadLibrary") ||
  (["notes:read", "progress:read"].contains(context.scope) &&
   action == WordPerch::Action::"ReadOwn") ||
  (context.scope == "notes:write" &&
   action == WordPerch::Action::"ChangeOwn") ||
  (context.scope == "admin" &&
   principal is WordPerch::Program &&
   action in WordPerch::Action::"Administration")
};
