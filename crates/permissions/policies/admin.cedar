@id("admins-share-books")
permit (
  principal is WordPerch::Person in WordPerch::Role::"admin",
  action == WordPerch::Action::"ShareBooks",
  resource is WordPerch::Server
);

@id("admins-may-open-administration")
permit (
  principal is WordPerch::Person in WordPerch::Role::"admin",
  action == WordPerch::Action::"OpenAdministration",
  resource is WordPerch::Server
);

@id("admins-manage-the-server-after-confirming")
permit (
  principal is WordPerch::Person in WordPerch::Role::"admin",
  action in WordPerch::Action::"Administration",
  resource is WordPerch::Server
)
when { context.confirmed };

@id("the-servers-code-opens-the-server")
permit (
  principal,
  action in WordPerch::Action::"Administration",
  resource is WordPerch::Server
)
when { context.serverCode };

@id("the-servers-code-shows-plugins")
permit (
  principal is WordPerch::Program,
  action == WordPerch::Action::"UsePlugins",
  resource is WordPerch::Server
)
when { context.serverCode };

@id("a-server-key-manages-the-server")
permit (
  principal is WordPerch::Program,
  action in WordPerch::Action::"Administration",
  resource is WordPerch::Server
)
when { context.through == "key" };
