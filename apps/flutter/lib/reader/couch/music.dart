import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../music/cover.dart';
import '../music/desk.dart';
import '../music/player.dart';
import '../music/reading_music.dart';
import 'rows.dart';
import 'side.dart';
import 'xray.dart' show couchSidePadding;

Future<void> openCouchMusic(BuildContext context, ReadingMusic music) =>
    showCouchSide<void>(context, CouchMusic(music));

class CouchMusic extends StatefulWidget {
  const CouchMusic(this.music, {super.key});
  final ReadingMusic music;

  @override
  State<CouchMusic> createState() => _CouchMusicState();
}

typedef _Shelf = ({MusicSource source, MusicItemKind kind, MusicPage page});

class _CouchMusicState extends State<CouchMusic> {
  late Future<List<_Shelf>> _shelves = _load();
  bool _choosing = false;

  ReadingMusic get music => widget.music;
  MusicDesk get desk => music.desk;

  Future<List<_Shelf>> _load() async {
    final shelves = await Future.wait([
      for (final source in desk.sources)
        for (final kind in [MusicItemKind.playlist, MusicItemKind.album])
          if (listed(source.can, kind))
            desk.shelf
                .of(source.id, kind)
                .then((page) => (source: source, kind: kind, page: page)),
    ]);
    return [
      for (final shelf in shelves)
        if (shelf.page.items.isNotEmpty) shelf,
    ];
  }

  Future<void> _use(MusicSource source, MusicItem item) async {
    if (_choosing) return;
    _choosing = true;
    try {
      await music.choices.use(source, item);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    } finally {
      _choosing = false;
    }
  }

  Future<void> _turn({required bool on}) async {
    try {
      await music.choices.turn(on: on);
    } on Object catch (e) {
      if (mounted) toast(context, humanError(e));
    }
  }

  String? _trouble(ReaderStrings words) => switch (music.trouble) {
    null => null,
    MusicTrouble.missing || MusicTrouble.gone => words.musicMissing,
    MusicTrouble.cannotPlay => words.couchMusicCannotPlay,
    MusicTrouble.signIn => words.musicNeedsSignIn(music.source?.name_ ?? ''),
    MusicTrouble.needsPlace || MusicTrouble.lostPlace => words.couchMusicPlace,
    MusicTrouble.busyPlace => words.musicBusyPlace,
    MusicTrouble.silent => words.musicSilent,
  };

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: music,
    builder: (context, _) {
      final words = context.words;
      final due = music.due;
      return ListView(
        padding: couchSidePadding(context),
        children: [
          Padding(
            padding: const EdgeInsets.only(left: CouchRow.inset, bottom: 22),
            child: couchTitle(words.musicTitle),
          ),
          if (plays(due)) ..._playing(words, due!),
          if (!plays(due) && plays(music.choices.music?.book))
            CouchRow(
              words.musicPlay,
              () => unawaited(_turn(on: true)),
              detail: music.choices.music?.book?.title,
              icon: Icons.play_arrow_rounded,
              first: true,
            ),
          Pending(
            _shelves,
            (shelves) => _choices(words, shelves, first: !plays(due)),
            retry: () => setState(() => _shelves = _load()),
          ),
        ],
      );
    },
  );

  List<Widget> _playing(ReaderStrings words, MusicChoice due) {
    final track = music.player?.track?.title;
    final trouble = _trouble(words);
    final place = music.elsewhere ? music.places?.name : null;
    return [
      Padding(
        padding: const EdgeInsets.fromLTRB(
          CouchRow.inset,
          0,
          CouchRow.inset,
          22,
        ),
        child: Row(
          spacing: 28,
          children: [
            MusicCover.of(desk, due, 150, key: ValueKey(due.item)),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 6,
                children: [
                  text(
                    track ?? due.title ?? '',
                    CouchText.name,
                    bold: true,
                    lines: 2,
                  ),
                  if (track != null && due.title != null)
                    text(due.title!, CouchText.small, color: muted, lines: 1),
                  if (place != null)
                    text(
                      '${words.musicPlayingOn} $place',
                      CouchText.small,
                      color: muted,
                      lines: 1,
                    ),
                ],
              ),
            ),
          ],
        ),
      ),
      if (trouble != null)
        Padding(
          padding: const EdgeInsets.fromLTRB(
            CouchRow.inset,
            0,
            CouchRow.inset,
            18,
          ),
          child: Semantics(
            liveRegion: true,
            child: text(trouble, CouchText.small, height: 1.4),
          ),
        ),
      CouchRow(
        music.playing ? words.musicPause : words.musicPlay,
        music.toggle,
        icon: music.playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
        first: true,
      ),
      if (music.player?.skips ?? false)
        CouchRow(words.musicNext, music.next, icon: Icons.skip_next_rounded),
      CouchRow(
        words.musicTurnOff,
        () => unawaited(_turn(on: false)),
        icon: Icons.close,
      ),
    ];
  }

  Widget _choices(
    ReaderStrings words,
    List<_Shelf> shelves, {
    required bool first,
  }) {
    if (shelves.isEmpty) {
      return Padding(
        padding: const EdgeInsets.all(CouchRow.inset),
        child: text(words.couchMusicNone, CouchText.body, height: 1.4),
      );
    }
    final now = music.choices.music?.book;
    final several = desk.sources.length > 1;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, shelf) in shelves.indexed) ...[
          couchLabel(
            [
              if (shelf.kind == MusicItemKind.playlist)
                words.musicPlaylists
              else
                words.musicAlbums,
              if (several) shelf.source.name_,
            ].join('  ·  '),
          ),
          for (final (n, item) in shelf.page.items.indexed)
            CouchRow(
              item.title,
              () => unawaited(_use(shelf.source, item)),
              chosen: now?.source == shelf.source.id && now?.item == item.id,
              first: first && now == null && i == 0 && n == 0,
              lines: 1,
            ),
        ],
      ],
    );
  }
}
