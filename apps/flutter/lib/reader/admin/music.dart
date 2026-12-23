import 'package:material_ui/material_ui.dart';

import '../../data/api/calls.g.dart';
import '../../data/music_shelf.dart' show AdminMusic, MusicFolder;
import '../../ui/glass_menu.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import '../settings/route.dart';
import 'common.dart';

const _ownFiles = 'server';

class OwnerMusic extends StatefulWidget {
  const OwnerMusic(this.api, {super.key});
  final Api api;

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

  Future<void> add(
    BuildContext context,
    AdminMusic music,
    OwnerSectionState page,
  ) async {
    final directory = await showReaderSheet<String>(
      context: context,
      backgroundColor: Colors.transparent,
      constraints: const BoxConstraints(),
      timing: SheetMotion.form,
      builder: (_) => settingsBounds(MusicFolderChooser(music)),
    );
    if (directory == null || !mounted) return;
    await page.change(() async {
      await page.api.call(
        Operation.addAdminMusicFolder,
        body: {'directory': directory},
      );
      final me = (await people).me, readers = _readers(music, _ownFiles);
      if (me != null && !readers.contains(me)) {
        await _allow(page, _ownFiles, {...readers, me});
      }
    });
  }

  Set<String> _readers(AdminMusic music, String source) => {
    for (final known in music.sources)
      if (known.id == source) ...known.readers,
  };

  Future<void> _allow(
    OwnerSectionState page,
    String source,
    Set<String> readers,
  ) => page.api.call(
    Operation.setAdminMusicReaders,
    path: {'source': source},
    body: {'readers': readers.toList()},
  );

  Future<void> manage(
    BuildContext anchor,
    MusicFolder folder,
    OwnerSectionState page,
  ) async {
    final w = anchor.words;
    final remove = await showGlassMenu<bool>(
      anchor,
      dismiss: MaterialLocalizations.of(anchor).modalBarrierDismissLabel,
      width: 270,
      items: [
        GlassMenuItem(false, w.musicLookAgain, Icons.refresh),
        GlassMenuItem(true, w.musicRemoveFolder, Icons.delete_outline),
      ],
    );
    if (remove == null || !mounted) return;
    if (!remove) {
      await page.send(Operation.scanAdminMusic);
      return;
    }
    final name = _name(w, folder.directory);
    if (await confirm(
          context,
          w.musicRemoveQuestion(name),
          w.musicRemoveNote,
          w.commonRemove,
        ) &&
        mounted) {
      await page.send(
        Operation.removeAdminMusicFolder,
        path: {'folder': folder.id},
      );
    }
  }

  static String _name(ReaderStrings w, String directory) =>
      directory.isEmpty ? w.musicWholeFolder : directory;

  static bool _working(MusicFolder folder) =>
      folder.failure == null &&
      (folder.scannedAt == null || folder.waiting > 0);

  static String _state(BuildContext context, MusicFolder folder) {
    final w = context.words;
    String number(int n) => MaterialLocalizations.of(context).formatDecimal(n);
    if (folder.failure != null) return w.musicFolderMissing;
    if (_working(folder)) {
      return folder.waiting == 0
          ? w.musicReadingTracks
          : w.musicReadingSome(
              number(folder.tracks),
              number(folder.tracks + folder.waiting),
            );
    }
    if (folder.tracks == 0 && folder.unplayable == 0) return w.musicFolderEmpty;
    return [
      w.musicTrackCount(folder.tracks, number(folder.tracks)),
      if (folder.unplayable > 0)
        w.musicFolderUnplayable(folder.unplayable, number(folder.unplayable)),
    ].join(' · ');
  }

  @override
  Widget build(BuildContext context) => OwnerSection(
    widget.api,
    Operation.getAdminMusic,
    poll: const Duration(seconds: 2),
    pollWhile: (data) => AdminMusic.fromJson(data).folders.any(_working),
    (context, data, page) {
      final w = context.words, tones = Tones.of(context);
      final music = AdminMusic.fromJson(data);
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PhoneGroup(
            [
              for (final folder in music.folders)
                Builder(
                  builder: (anchor) => PhoneRow(
                    _name(w, folder.directory),
                    subtitle: _state(context, folder),
                    leading: WpGlyph(
                      folder.failure != null
                          ? Icons.error_outline
                          : Icons.folder_outlined,
                      size: 23,
                      color: folder.failure != null
                          ? Theme.of(context).colorScheme.error
                          : tones.secondary,
                    ),
                    onTap: () => manage(anchor, folder, page),
                  ),
                ),
              if (music.reachable)
                PhoneRow(
                  w.musicAddFolder,
                  leading: WpGlyph(Icons.add, size: 23, color: tones.accent),
                  tint: tones.accent,
                  onTap: () => add(context, music, page),
                  disclosure: false,
                )
              else if (music.folders.isEmpty)
                Padding(
                  padding: const EdgeInsets.fromLTRB(20, 16, 18, 16),
                  child: text(
                    w.musicNotGiven,
                    PhoneType.row,
                    height: 1.3,
                    tracking: -.12,
                  ),
                ),
            ],
            title: w.musicFolders,
            footer: w.musicFoldersNote,
            indent: 58,
          ),
          FutureBuilder<_People>(
            future: people,
            builder: (context, found) => switch (found.data) {
              final people? => Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  if (music.folders.isNotEmpty)
                    _who(music, _ownFiles, w.musicWho, people, page),
                  for (final source in music.sources)
                    if (source.id != _ownFiles)
                      _who(
                        music,
                        source.id,
                        w.musicWhoUses(source.name_),
                        people,
                        page,
                      ),
                ],
              ),
              null when found.hasError => Notice(humanError(found.error!)),
              null => const SizedBox.shrink(),
            },
          ),
        ],
      );
    },
  );

  Widget _who(
    AdminMusic music,
    String source,
    String title,
    _People people,
    OwnerSectionState page,
  ) {
    final readers = _readers(music, source);
    final always = source == _ownFiles && readers.contains(people.me);
    final rows = [
      for (final MapEntry(key: id, value: name) in people.names.entries)
        if (!always || id != people.me)
          PhoneToggle(
            name,
            readers.contains(id),
            (on) => page.change(
              () => _allow(
                page,
                source,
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

class MusicFolderChooser extends StatefulWidget {
  const MusicFolderChooser(this.music, {super.key});
  final AdminMusic music;
  @override
  State<MusicFolderChooser> createState() => _MusicFolderChooserState();
}

class _MusicFolderChooserState extends State<MusicFolderChooser> {
  String? chosen;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context), w = context.words;
    final added = [
      for (final folder in widget.music.folders)
        if (folder.directory.isNotEmpty) folder.directory,
    ];
    final free = widget.music.available;
    final names = [...added, ...free]
      ..sort((a, b) => a.toLowerCase().compareTo(b.toLowerCase()));
    final none = widget.music.folders.isEmpty;
    Widget row(String directory, String name) {
      final taken = added.contains(directory);
      return Opacity(
        opacity: taken ? .5 : 1,
        child: PhoneRow(
          name,
          subtitle: taken ? w.musicAdded : null,
          leading: WpGlyph(
            Icons.folder_outlined,
            size: 23,
            color: tones.secondary,
          ),
          trailing: PhoneCheck(directory == chosen),
          disclosure: false,
          selected: directory == chosen,
          onTap: taken ? null : () => setState(() => chosen = directory),
        ),
      );
    }

    final picked = chosen;
    return Scaffold(
      backgroundColor: preferenceBackground(context, sheet: true),
      body: Stack(
        fit: StackFit.expand,
        children: [
          PhoneSettingsPage(w.musicAddFolder, sheet: true, [
            if (none) PhoneGroup([row('', w.musicWholeFolder)], elevated: true),
            if (names.isNotEmpty)
              PhoneGroup(
                [for (final name in names) row(name, name)],
                title: w.musicTitle,
                footer: free.isEmpty ? w.musicNoFoldersLeft : w.musicGiven,
                indent: 58,
                elevated: true,
              ),
            gap(76),
          ]),
          if (picked != null)
            Positioned(
              left: 20,
              right: 20,
              bottom: 20 + MediaQuery.paddingOf(context).bottom,
              child: Center(
                child: action(
                  picked.isEmpty ? w.musicAddWhole : w.musicAddNamed(picked),
                  null,
                  () => Navigator.pop(context, picked),
                  primary: true,
                  prominent: true,
                  size: 50,
                ),
              ),
            ),
        ],
      ),
    );
  }
}
