import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/music_shelf.dart' show AdminMusic, AdminMusicSource;
import '../../domain/owner_place.dart';
import '../i18n/language.dart';
import '../settings/phone_rows.dart';
import 'common.dart';
import 'plugin_folders.dart';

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

typedef _People = ({String? me, Map<String, String> names});

class _OwnerMusicState extends State<OwnerMusic> {
  late final people = _find();

  Future<_People> _find() async {
    final readers = await widget.api.get(Operation.adminReaders);
    String? me;
    try {
      me = (await widget.api.get(Operation.currentOwner))['id'] as String?;
    } on ApiFailure catch (_) {}
    return (
      me: me,
      names: {
        for (final reader in items(readers, 'readers'))
          if (reader['active'] != false)
            reader['id'] as String: reader['name'] as String,
      },
    );
  }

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
      return FutureBuilder<_People>(
        future: people,
        builder: (context, found) => Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            for (final source in music.sources) ...[
              if (source.folders case final folders?)
                PluginFolderGroup(
                  source.id,
                  folders,
                  page,
                  title: only ? null : source.name_,
                ),
              if (source.folders?.folders.isEmpty != true)
                if (found.data case final people?)
                  _who(
                    source,
                    only ? w.musicWho : w.musicWhoUses(source.name_),
                    people,
                    page,
                  ),
            ],
            if (found.hasError) Notice(humanError(found.error!)),
          ],
        ),
      );
    },
  );

  Widget _who(
    AdminMusicSource source,
    String title,
    _People people,
    OwnerSectionState page,
  ) {
    final readers = source.readers.toSet();
    final always = source.folders != null && readers.contains(people.me);
    final rows = [
      for (final MapEntry(key: id, value: name) in people.names.entries)
        if (!always || id != people.me)
          PhoneToggle(
            name,
            readers.contains(id),
            (on) => page.change(
              () => _allow(
                page,
                source.id,
                on ? {...readers, id} : readers.difference({id}),
              ),
            ),
          ),
    ];
    final footer = always ? context.words.musicYouCan : null;
    if (rows.isEmpty) {
      return footer == null
          ? const SizedBox.shrink()
          : PhoneGroup([
              Padding(
                padding: const EdgeInsets.fromLTRB(20, 16, 18, 16),
                child: text(footer, PhoneType.row, tracking: -.12),
              ),
            ], title: title);
    }
    return PhoneGroup(rows, title: title, footer: footer);
  }
}
