import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../data/watching.dart';
import '../../kit.dart';
import '../../ui/couch/standing.dart';
import '../../ui/wp_symbol.dart' show WpSymbol;
import '../corners/icons.dart';
import '../i18n/language.dart';
import '../tv/panel.dart';
import '../tv/pause/cards.dart';
import '../tv/pause/desk.dart';
import 'couch_cards.dart';
import 'film_screen.dart';
import 'scene_card.dart';
import 'words.dart';

enum FilmPanel { info, scenes, going }

enum FilmExit { book, page }

class FilmPanels {
  const FilmPanels(this.context, this.watching, this.leave, this.chosen);
  final BuildContext context;
  final Watching watching;
  final ValueChanged<FilmExit> leave;
  final VoidCallback chosen;

  ReaderStrings get words => context.words;
  FilmPlayer get player => watching.player;

  List<PauseButton> get buttons {
    final subtitles = player.subtitles, sounds = player.sounds;
    return [
      if (subtitles.isNotEmpty)
        (
          name: words.watchSubtitles,
          value: _now(subtitles, player.subtitle) ?? words.watchSubtitlesOff,
          icon: Icons.closed_caption_outlined,
          symbol: null,
          run: () =>
              unawaited(chooseSubtitles(context, player).whenComplete(chosen)),
        ),
      if (sounds.length > 1)
        (
          name: words.watchSound,
          value: _now(sounds, player.sound),
          icon: Icons.volume_up_outlined,
          symbol: null,
          run: () =>
              unawaited(chooseSound(context, player).whenComplete(chosen)),
        ),
    ];
  }

  String? _now(List<FilmTrack> tracks, String? id) {
    final at = tracks.indexWhere((one) => one.id == id);
    return at < 0 ? null : trackNames(words, tracks)[at];
  }

  List<PausePanel> get all {
    final about = watching.about;
    final others = [
      for (final one in watching.films.going)
        if (one.work != watching.card?.work) one,
    ];
    return [
      if (about != null) _info(about),
      if (about != null && about.marks.length > 1) _scenes(about),
      if (others.isNotEmpty) _going(others),
    ];
  }

  PauseCard _tool(
    String name,
    VoidCallback run, {
    IconData? icon,
    WpSymbol? symbol,
  }) => (
    name: name,
    run: run,
    face: (_, lit) => PauseToolCard(name, icon: icon, symbol: symbol, lit: lit),
  );

  Future<void> _go(Duration at) async {
    await watching.goTo(at);
    await watching.resume();
  }

  PausePanel _info(VideoWork about) => PausePanel(
    FilmPanel.info,
    words.tvPauseInfo,
    width: PauseToolCard.width,
    beside: _About(about),
    cards: [
      _tool(
        words.watchBeginning,
        () => unawaited(_go(Duration.zero)),
        icon: Icons.replay,
      ),
      if (about.books.isNotEmpty)
        _tool(
          words.watchTheBook,
          () => leave(FilmExit.book),
          icon: Icons.menu_book,
        ),
      _tool(
        about.card.within == null ? words.watchFilmPage : words.watchSeriesPage,
        () => leave(FilmExit.page),
        icon: CornerIcons.about,
      ),
    ],
  );

  PausePanel _scenes(VideoWork about) {
    final scenes = Scenes.of(about, now: watching.at);
    final now = scenes.hereAt(watching.at);
    return PausePanel(
      FilmPanel.scenes,
      words.watchScenes,
      width: WideCard.scene.width,
      first: now,
      cards: [
        for (var i = 0; i < scenes.count; i++)
          (
            name: scenes.spoken(words, i),
            run: () => unawaited(_go(scenes.at(i))),
            face: (_, lit) => Standing(
              lit,
              child: SceneCard(watching.films, about.card, scenes, i, now: now),
            ),
          ),
      ],
    );
  }

  PausePanel _going(List<VideoCard> others) => PausePanel(
    FilmPanel.going,
    words.watchContinue,
    width: WideCard.scene.width,
    cards: [
      for (final one in others)
        (
          name: filmSpoken(words, one),
          run: () => unawaited(watching.start(one)),
          face: (context, lit) => Standing(
            lit,
            child: watchingCard(
              context,
              watching.films,
              one,
              size: WideCard.scene,
            ),
          ),
        ),
    ],
  );
}

class _About extends StatelessWidget {
  const _About(this.about);
  final VideoWork about;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      gap(6),
      FittedWords(
        filmFacts(context.words, about).join('  ·  '),
        27,
        weight: FontWeight.w600,
        height: 1.25,
        lines: 1,
        book: false,
      ),
      gap(14),
      if (about.summary case final summary?)
        Expanded(
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.15,
            child: text(
              summary,
              29,
              height: 1.4,
              color: white.withValues(alpha: .86),
              lines: 4,
            ),
          ),
        ),
    ],
  );
}

Future<void> chooseSubtitles(BuildContext context, FilmPlayer player) async {
  final words = context.words;
  final chosen = await _choose(context, words.watchSubtitles, [
    (id: '', name: words.watchSubtitlesOff),
    for (final (i, name) in trackNames(words, player.subtitles).indexed)
      (id: player.subtitles[i].id, name: name),
  ], player.subtitle ?? '');
  if (chosen == null) return;
  await player.chooseSubtitles(chosen.isEmpty ? null : chosen);
}

Future<void> chooseSound(BuildContext context, FilmPlayer player) async {
  final words = context.words;
  final chosen = await _choose(context, words.watchSound, [
    for (final (i, name) in trackNames(words, player.sounds).indexed)
      (id: player.sounds[i].id, name: name),
  ], player.sound);
  if (chosen != null) await player.chooseSound(chosen);
}

Future<String?> _choose(
  BuildContext context,
  String title,
  List<({String id, String name})> all,
  String? now,
) => showTvPanel<String>(
  context,
  (context) => TvPanel(
    title,
    ListView(
      shrinkWrap: true,
      padding: const EdgeInsets.fromLTRB(12, 0, 12, 30),
      children: [
        for (final (i, one) in all.indexed)
          TvLine(
            one.name,
            icon: one.id == now ? Icons.check : null,
            inset: one.id == now ? 0 : 52,
            first: one.id == now || now == null && i == 0,
            run: () => Navigator.pop(context, one.id),
          ),
      ],
    ),
  ),
  dims: false,
);
