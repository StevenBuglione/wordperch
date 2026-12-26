@id("readers-read-the-library")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"ReadLibrary",
  resource is WordPerch::Server
);

@id("readers-read-the-libraries-they-were-given")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"ReadLibrary",
  resource is WordPerch::Library
)
when { principal.everyLibrary || principal.libraries.contains(resource) };

@id("readers-keep-what-is-their-own")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action in WordPerch::Action::"Own",
  resource is WordPerch::Person
)
when { resource == principal };

@id("readers-use-plugins")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"UsePlugins",
  resource is WordPerch::Server
);

@id("readers-download")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"Download",
  resource is WordPerch::Server
)
when { principal.download };

@id("readers-upload")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"Upload",
  resource is WordPerch::Server
)
when { principal.upload };

@id("readers-edit-book-details")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"EditDetails",
  resource is WordPerch::Server
)
when { principal.details };

@id("readers-share-books")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"ShareBooks",
  resource is WordPerch::Server
)
when { principal.upload && principal.details };

@id("readers-use-ai")
permit (
  principal is WordPerch::Person in WordPerch::Role::"reader",
  action == WordPerch::Action::"UseAi",
  resource is WordPerch::Server
)
when { principal.ai };
