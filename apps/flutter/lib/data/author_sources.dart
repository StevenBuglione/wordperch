import '../domain/author_sources.dart';
import 'api.dart';
import 'api/calls.g.dart';
import 'api/models.g.dart' show OutsideSourceSwitch;
import 'marketplace.dart';

export '../domain/author_sources.dart';

class AuthorLookups {
  const AuthorLookups(this.api);
  final Api api;

  static const _pause = Duration(seconds: 1);

  PluginShop get shop => PluginShop(api);

  Future<AuthorSources> load() async {
    final known = await ApiCalls(api).adminSources();
    return AuthorSources.of(
      known,
      AuthorSources.missing(known).isEmpty ? null : await shop.browseAsAdmin(),
    );
  }

  Future<AuthorSources> choose(
    AuthorSources sources, {
    required bool on,
  }) async {
    if (on) {
      for (final source in [...sources.startable(api.powers)]) {
        await _make(source);
        await _tell(source.id, on: true);
      }
    } else {
      for (final source in sources.all.where((one) => one.on)) {
        await _tell(source.id, on: false);
      }
    }
    return load();
  }

  Future<void> _tell(String id, {required bool on}) =>
      ApiCalls(api).adminSourceSwitch(
        id: id,
        body: OutsideSourceSwitch(on: on),
      );

  Future<void> _make(AuthorSource source) async {
    final item = source.item;
    if (item == null) return;
    if (item.state == MarketplaceState.off) {
      await api.call(Operation.adminPluginEnable, path: {'id': item.id});
      return;
    }
    if (!source.installing) await shop.get(item);
    while (await _installing(item.id)) {
      await Future<void>.delayed(_pause);
    }
  }

  Future<bool> _installing(String id) async => (await shop.browse()).items.any(
    (one) => one.id == id && one.isInstalling,
  );
}
