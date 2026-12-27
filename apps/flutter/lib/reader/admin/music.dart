import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/music_shelf.dart' show AdminMusic, AdminMusicSource;
import '../../domain/owner_place.dart';
import '../i18n/language.dart';
import '../settings/pane.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'plugin_folders.dart';
import 'who.dart';

class OwnerMusic extends StatefulWidget {
  const OwnerMusic(this.api, this.open, {super.key});
  final Api api;
  final void Function(OwnerPlace place) open;

  static final _offers = Expando<bool>();
  static bool? known(Api api) => _offers[api];
  static Future<bool> offered(Api api) async {
    try {
      await ApiCalls(api).getAdminMusic();
      return _offers[api] = true;
    } on ApiFailure catch (failure) {
      return failure.status == 404 ? _offers[api] = false : known(api) ?? false;
    }
  }

  @override
  State<OwnerMusic> createState() => _OwnerMusicState();
}

class _OwnerMusicState extends State<OwnerMusic> {
  late final people = findPeople(widget.api);

  Future<void> _allow(
    OwnerSectionState page,
    String source,
    Set<String> readers,
  ) => page.api.call(
    Operation.setAdminMusicReaders,
    path: {'source': source},
    body: {'readers': readers.toList()},
  );

  @override
  Widget build(BuildContext context) => OwnerSection(
    widget.api,
    Operation.getAdminMusic,
    poll: const Duration(seconds: 2),
    pollWhile: (data) => AdminMusic.fromJson(
      data,
    ).sources.any((source) => PluginFolderGroup.reading(source.folders)),
    (context, data, page) {
      final w = context.words;
      final music = AdminMusic.fromJson(data);
      if (music.sources.isEmpty) {
        return PhoneGroup([
          PhoneRow(
            w.musicGetPlugin,
            tint: Tones.of(context).accent,
            onTap: () => widget.open(OwnerPlace.plugins),
          ),
        ], footer: w.musicNoPlugin);
      }
      final only = music.sources.length == 1;
      return FutureBuilder<People>(
        future: people,
        builder: (context, found) {
          final parts = [
            for (final source in music.sources)
              (
                folders: switch (source.folders) {
                  final folders? => PluginFolderGroup(
                    source.id,
                    folders,
                    page,
                    title: only ? null : source.name_,
                  ),
                  null => null,
                },
                who: switch (found.data) {
                  final people? when source.folders?.folders.isEmpty != true =>
                    _who(
                      source,
                      only ? w.musicWho : w.musicWhoUses(source.name_),
                      people,
                      page,
                    ),
                  _ => null,
                },
              ),
          ];
          final notice = found.hasError
              ? Notice(humanError(found.error!))
              : null;
          return PaneFlow(
            [
              for (final part in parts) ...[?part.folders, ?part.who],
              ?notice,
            ],
            head: [?notice],
            first: [for (final part in parts) ?part.folders],
            second: [for (final part in parts) ?part.who],
          );
        },
      );
    },
  );

  Widget _who(
    AdminMusicSource source,
    String title,
    People people,
    OwnerSectionState page,
  ) {
    final always = source.folders != null && source.readers.contains(people.me);
    return WhoGroup(
      title,
      people,
      source.readers.toSet(),
      (readers) => page.change(() => _allow(page, source.id, readers)),
      always: always ? context.words.musicYouCan : null,
    );
  }
}
