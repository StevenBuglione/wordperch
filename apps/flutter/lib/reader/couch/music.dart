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
import '../tv/panel.dart';

Future<void> openCouchMusic(BuildContext context, ReadingMusic music) =>
    showTvPanel<void>(context, (_) => CouchMusic(music));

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
      final words = context.words, due = music.due;
      final now = plays(due) ? due : null;
      final trouble = _trouble(words);
      return TvPanel(
        words.musicTitle,
        ListView(
          shrinkWrap: true,
          padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
          children: [
            if (trouble != null)
              Padding(
                padding: const EdgeInsets.fromLTRB(36, 0, 36, 18),
                child: Semantics(
                  liveRegion: true,
                  child: text(trouble, 27, height: 1.4),
                ),
              ),
            if (now != null) ..._acts(words),
            if (now == null && plays(music.choices.music?.book))
              TvLine(
                words.musicPlay,
                under: music.choices.music?.book?.title,
                icon: Icons.play_arrow_rounded,
                first: true,
                run: () => unawaited(_turn(on: true)),
              ),
            Pending(
              _shelves,
              (shelves) => _choices(words, shelves, first: now == null),
              retry: () => setState(() => _shelves = _load()),
            ),
          ],
        ),
        below: now == null ? null : _now(words, now),
      );
    },
  );

  Widget _now(ReaderStrings words, MusicChoice due) {
    final track = music.player?.track?.title;
    final place = music.elsewhere ? music.places?.name : null;
    final quiet = Tones.of(context).secondary;
    return Padding(
      padding: const EdgeInsets.fromLTRB(48, 0, 48, 26),
      child: Row(
        spacing: 30,
        children: [
          MusicCover.of(desk, due, 156, lifted: true, key: ValueKey(due.item)),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: 6,
              children: [
                text(
                  track ?? due.title ?? '',
                  33,
                  weight: FontWeight.w600,
                  lines: 2,
                ),
                if (track != null && due.title != null)
                  text(due.title!, 26, color: quiet, lines: 1),
                if (place != null)
                  text(
                    '${words.musicPlayingOn} $place',
                    26,
                    color: quiet,
                    lines: 1,
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  List<Widget> _acts(ReaderStrings words) => [
    TvLine(
      music.playing ? words.musicPause : words.musicPlay,
      icon: music.playing ? Icons.pause_rounded : Icons.play_arrow_rounded,
      first: true,
      run: music.toggle,
    ),
    if (music.player?.skips ?? false)
      TvLine(words.musicNext, icon: Icons.skip_next_rounded, run: music.next),
    if (music.player?.volume case final level?)
      TvLine(
        words.couchMusicVolume,
        icon: Icons.volume_up_outlined,
        value: words.readerPercent((level * 100).round()),
        less: () => _louder(level - .1),
        more: () => _louder(level + .1),
        ends: (level <= 0, level >= 1),
        run: null,
      ),
    TvLine(
      words.musicTurnOff,
      icon: Icons.close,
      run: () => unawaited(_turn(on: false)),
    ),
  ];

  void _louder(double level) {
    final next = level.clamp(0.0, 1.0);
    music
      ..setVolume(next)
      ..keepVolume(next);
  }

  Widget _choices(
    ReaderStrings words,
    List<_Shelf> shelves, {
    required bool first,
  }) {
    if (shelves.isEmpty) {
      return Padding(
        padding: const EdgeInsets.all(36),
        child: text(words.couchMusicNone, 29, height: 1.4),
      );
    }
    final now = music.choices.music?.book;
    final several = desk.sources.length > 1;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (i, shelf) in shelves.indexed) ...[
          Padding(
            padding: const EdgeInsets.fromLTRB(36, 26, 36, 12),
            child: Semantics(
              header: true,
              child: text(
                [
                  if (shelf.kind == MusicItemKind.playlist)
                    words.musicPlaylists
                  else
                    words.musicAlbums,
                  if (several) shelf.source.name_,
                ].join('  ·  '),
                26,
                weight: FontWeight.w600,
                color: Tones.of(context).secondary,
                lines: 1,
              ),
            ),
          ),
          for (final (n, item) in shelf.page.items.indexed)
            TvLine(
              item.title,
              lead: MusicCover(desk, shelf.source.id, item.id, item.title, 72),
              under: item.details?.artist,
              marked: now?.source == shelf.source.id && now?.item == item.id,
              first: first && now == null && i == 0 && n == 0,
              run: () => unawaited(_use(shelf.source, item)),
            ),
        ],
      ],
    );
  }
}
