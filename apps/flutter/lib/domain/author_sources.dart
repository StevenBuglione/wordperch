import '../data/api/models.g.dart' show OutsideProgress, OutsideSources;
import 'marketplace.dart';

class AuthorSource {
  const AuthorSource(
    this.id,
    this.name, {
    this.on = false,
    this.hosts = const [],
    this.item,
  });

  factory AuthorSource.missing(MarketplaceItem item) =>
      AuthorSource(item.id, item.name_, hosts: _hosts(item), item: item);

  static const _reaches = 'network:';

  static List<String> _hosts(MarketplaceItem item) => [
    for (final asked in item.permissions)
      if (asked.startsWith(_reaches)) asked.substring(_reaches.length),
  ];

  final String id, name;
  final bool on;
  final List<String> hosts;
  final MarketplaceItem? item;

  bool get installing => item?.isInstalling ?? false;

  bool stuck(PluginPowers powers) => switch (item) {
    null => false,
    MarketplaceItem(
      state: MarketplaceState.off || MarketplaceState.installing,
    ) =>
      false,
    MarketplaceItem(state: MarketplaceState.get || MarketplaceState.stopped) =>
      !powers.install,
    _ => true,
  };
}

class AuthorSources {
  const AuthorSources(this.all, this.progress);

  factory AuthorSources.of(OutsideSources known, Marketplace? shop) =>
      AuthorSources([
        for (final one in known.people)
          AuthorSource(
            one.id,
            one.name_,
            on: one.on,
            hosts: one.hosts ?? const [],
          ),
        for (final id in missing(known).toList().reversed)
          for (final item in shop?.items ?? const <MarketplaceItem>[])
            if (item.id == id) AuthorSource.missing(item),
      ], known.authors);

  static const shipped = ['openlibrary', 'wikipedia'];

  static Iterable<String> missing(OutsideSources known) =>
      shipped.where((id) => !known.people.any((one) => one.id == id));

  final List<AuthorSource> all;
  final OutsideProgress progress;

  bool get on => all.any((one) => one.on);
  bool get busy => all.any((one) => one.installing);

  Iterable<AuthorSource> startable(PluginPowers powers) {
    final able = all.where((one) => !one.on && !one.stuck(powers));
    return [
      for (final id in shipped) ...able.where((one) => one.id == id),
      ...able.where((one) => !shipped.contains(one.id)),
    ];
  }
}
