import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart' show MusicDestination;
import '../../domain/music.dart';
import '../../kit.dart';
import '../../ui/phone_transport.dart';
import '../../ui/reader_slider.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'cover.dart';
import 'mark.dart';
import 'picker.dart';
import 'player.dart';
import 'reading_music.dart';
import 'rows.dart';

const cardWidth = 354.0;

class MusicCard extends StatefulWidget {
  const MusicCard(this.music, {super.key});
  final ReadingMusic music;

  @override
  State<MusicCard> createState() => _MusicCardState();
}

class _MusicCardState extends State<MusicCard> {
  bool choosing = false, moving = false;
  ReadingMusic get music => widget.music;

  @override
  void initState() {
    super.initState();
    music.watch(on: true);
    unawaited(attempt(() async => await music.places?.load(), quiet: true));
  }

  @override
  void dispose() {
    music.watch(on: false);
    super.dispose();
  }

  Future<void> attempt(
    Future<void> Function() work, {
    bool quiet = false,
  }) async {
    try {
      await work();
    } on ApiFailure catch (e) {
      if (mounted && !quiet) toast(context, musicError(context, e));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([music, ?music.places]),
    builder: (context, _) => AnimatedSize(
      duration: motion(context, 240),
      alignment: Alignment.bottomCenter,
      curve: curve,
      child: choosing ? _places(context) : _playing(context),
    ),
  );

  String? _problem(BuildContext context) {
    final w = context.words;
    return switch (music.trouble) {
      null || MusicTrouble.gone => null,
      MusicTrouble.lostPlace => w.musicLost(music.places?.name ?? ''),
      MusicTrouble.needsPlace => w.musicNeedsPlace,
      MusicTrouble.busyPlace => w.musicBusyPlace,
      MusicTrouble.signIn => w.musicNeedsSignIn(music.source?.name_ ?? ''),
      MusicTrouble.missing => w.musicMissing,
      MusicTrouble.cannotPlay => w.musicCannotPlay,
      MusicTrouble.silent => w.musicSilent,
    };
  }

  Widget _playing(BuildContext context) {
    final w = context.words;
    final due = music.due, player = music.player, source = music.source;
    final track = player?.track;
    final problem = _problem(context);
    final placed = music.places;
    final stuck = switch (music.trouble) {
      MusicTrouble.lostPlace ||
      MusicTrouble.needsPlace ||
      MusicTrouble.busyPlace => true,
      _ => false,
    };
    final large = MediaQuery.textScalerOf(context).scale(1) > 1.4;
    final buttons = [
      if (due != null && !stuck)
        PhoneTransport(
          music.playing ? w.musicPause : w.musicPlay,
          music.playing ? TransportMark.pause : TransportMark.play,
          music.toggle,
          mini: true,
          size: 25,
        ),
      if (due != null && !stuck && (player?.skips ?? false))
        PhoneTransport(
          w.musicNext,
          TransportMark.next,
          music.next,
          mini: true,
          size: 25,
        ),
    ];
    final cover = due == null
        ? const MusicGlyph(Mark.noNote, 58)
        : track != null && source != null
        ? MusicCover(music.desk, source.id, track.id, track.title, 58)
        : MusicCover.of(music.desk, due, 58);
    final under = music.waiting
        ? w.musicWaiting
        : track?.details?.artist ?? track?.details?.album;
    final names = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      mainAxisSize: MainAxisSize.min,
      children: [
        text(
          due == null
              ? w.musicQuietChapter
              : track?.title ?? due.title ?? w.musicTitle,
          17,
          lines: 2,
          weight: FontWeight.w600,
          tracking: -.25,
          height: 1.18,
        ),
        if (under != null) ...[
          gap(2),
          text(under, 15, lines: 1, color: muted, tracking: -.1),
        ],
      ],
    );
    final volume = player?.volume;
    final rows = [
      if (problem == null && (player?.length ?? 0) > 0) _Place(music),
      if (volume != null && !stuck) _Volume(music, volume),
      if (placed != null && !stuck)
        _CardRow(
          placed.name ??
              (music.elsewhere ? w.musicChoosePlace : w.musicThisPhone),
          music.elsewhere
              ? MarkGlyph(
                  Mark.speaker,
                  size: 20,
                  color: Tones.of(context).accent,
                )
              : const WpGlyph(Icons.smartphone, size: 20),
          () => setState(() => choosing = true),
          hint: w.musicPlayingOn,
          end: const _Go(),
        ),
    ];
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: const EdgeInsetsDirectional.fromSTEB(8, 8, 2, 8),
          child: large
              ? Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Row(children: [cover, const Spacer(), ...buttons]),
                    gap(10),
                    names,
                  ],
                )
              : Row(
                  children: [
                    cover,
                    gap(12),
                    Expanded(child: names),
                    gap(4),
                    ...buttons,
                  ],
                ),
        ),
        if (problem != null)
          _Problem(problem, [
            if (music.trouble == MusicTrouble.lostPlace &&
                (source?.can.streams ?? false))
              (
                w.musicPlayHere,
                () => attempt(() async {
                  await music.playHere();
                  music.play();
                }),
              ),
            if (stuck)
              (
                music.trouble == MusicTrouble.needsPlace
                    ? w.musicChoosePlace
                    : w.musicOtherSpeakers,
                () => setState(() => choosing = true),
              ),
          ]),
        ...rows,
        const _Rule(),
        _CardRow(w.musicOther, const MarkGlyph(Mark.note, size: 20), () {
          final navigator = Navigator.of(context);
          navigator.pop();
          unawaited(openMusic(navigator.context, music.session, music.choices));
        }),
        _CardRow(w.musicTurnOff, const MarkGlyph(Mark.noNote, size: 20), () {
          final navigator = Navigator.of(context);
          final page = navigator.context;
          navigator.pop();
          unawaited(turnOff(page));
        }),
      ],
    );
  }

  Future<void> turnOff(BuildContext page) async {
    try {
      await music.choices.turn(on: false);
    } on ApiFailure catch (e) {
      if (page.mounted) toast(page, musicError(page, e));
    }
  }

  Future<void> go(Future<void> Function() where) async {
    if (moving) return;
    setState(() => moving = true);
    await attempt(where);
    if (mounted) setState(() => moving = false);
  }

  Widget _places(BuildContext context) {
    final w = context.words, places = music.places;
    final known = places?.known, chosen = places?.place;
    final lost = known?.lost;
    final volume = music.player?.volume;
    Widget? tick({required bool on}) => on
        ? WpGlyph(Icons.check, size: 20, color: Tones.of(context).accent)
        : null;
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Row(
          children: [
            circle(
              w.commonBack,
              Icons.arrow_back_ios_new,
              () => setState(() => choosing = false),
              flat: true,
            ),
            gap(2),
            Expanded(
              child: Semantics(
                header: true,
                child: text(
                  w.musicPlayOn,
                  17,
                  weight: FontWeight.w600,
                  tracking: -.2,
                ),
              ),
            ),
          ],
        ),
        if (music.source?.can.streams ?? false)
          _CardRow(
            w.musicThisPhone,
            const WpGlyph(Icons.smartphone, size: 20),
            () => go(music.playHere),
            end: tick(on: places?.name == null),
          ),
        for (final place in known?.destinations ?? const <MusicDestination>[])
          _CardRow(
            place.name_,
            const MarkGlyph(Mark.speaker, size: 20),
            place.busy ? null : () => go(() => music.choosePlace(place)),
            note: place.busy
                ? w.musicInUse
                : lost != null && place.chosen
                ? w.musicNotAnswering
                : null,
            end: tick(on: lost == null && place.chosen),
          ),
        if (lost != null && chosen == null)
          _CardRow(
            lost,
            const MarkGlyph(Mark.speaker, size: 20),
            null,
            note: w.musicNotAnswering,
          ),
        gap(4),
        if (music.elsewhere && lost == null && volume != null) ...[
          const _Rule(),
          _Volume(music, volume),
        ],
      ],
    );
  }
}

class _Rule extends StatelessWidget {
  const _Rule();
  @override
  Widget build(BuildContext context) => Divider(
    indent: 8,
    endIndent: 8,
    height: 13,
    color: Tones.of(context).ink.withValues(alpha: .16),
  );
}

class _Go extends StatelessWidget {
  const _Go();
  @override
  Widget build(BuildContext context) => WpGlyph(
    Icons.chevron_right,
    size: 17,
    color: Tones.of(context).secondary,
  );
}

class _Problem extends StatelessWidget {
  const _Problem(this.words, this.ways);
  final String words;
  final List<(String, VoidCallback)> ways;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(8, 4, 8, 6),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          liveRegion: true,
          child: text(words, 15, color: muted, height: 1.3),
        ),
        if (ways.isNotEmpty) ...[
          gap(12),
          if (MediaQuery.textScalerOf(context).scale(1) > 1.4)
            Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: 8,
              children: [for (final way in ways) _way(context, way)],
            )
          else
            Row(
              spacing: 8,
              children: [
                for (final way in ways) Expanded(child: _way(context, way)),
              ],
            ),
        ],
      ],
    ),
  );

  Widget _way(BuildContext context, (String, VoidCallback) way) => Press(
    way.$1,
    way.$2,
    Container(
      constraints: const BoxConstraints(minHeight: 44),
      alignment: Alignment.center,
      padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 6),
      decoration: pane(fill: Tones.of(context).control),
      child: text(
        way.$1,
        16,
        weight: FontWeight.w500,
        align: TextAlign.center,
        phone: PhoneText.body,
      ),
    ),
  );
}

SliderThemeData _slim(BuildContext context, double thumb) =>
    SliderTheme.of(context).copyWith(
      trackHeight: thumb > 0 ? 5 : 4,
      overlayShape: SliderComponentShape.noOverlay,
      thumbShape: thumb > 0
          ? RoundSliderThumbShape(enabledThumbRadius: thumb, elevation: 2)
          : SliderComponentShape.noThumb,
    );

class _Place extends StatefulWidget {
  const _Place(this.music);
  final ReadingMusic music;

  @override
  State<_Place> createState() => _PlaceState();
}

class _PlaceState extends State<_Place> {
  double? held;

  @override
  Widget build(BuildContext context) {
    final player = widget.music.player!;
    final length = player.length!;
    final at = (held ?? player.seconds ?? 0).clamp(0.0, length);
    final ink = Tones.of(context).ink;
    Widget time(num seconds) => MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.5,
      child: text(clock(seconds), 13, color: muted, lines: 1),
    );
    final said = context.words.musicPlaceInSong(clock(at), clock(length));
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12),
      child: SizedBox(
        height: 40,
        child: Row(
          spacing: 10,
          children: [
            ExcludeSemantics(child: time(at)),
            Expanded(
              child: player.seeks
                  ? SliderTheme(
                      data: _slim(context, 6),
                      child: ReaderSlider(
                        value: at,
                        max: length,
                        activeColor: ink.withValues(alpha: .75),
                        inactiveColor: ink.withValues(alpha: .18),
                        semanticFormatterCallback: (v) => context.words
                            .musicPlaceInSong(clock(v), clock(length)),
                        onChanged: (v) => setState(() => held = v),
                        onChangeEnd: (v) {
                          setState(() => held = null);
                          unawaited(player.seek(v));
                        },
                      ),
                    )
                  : Semantics(
                      label: said,
                      child: ClipRRect(
                        borderRadius: BorderRadius.circular(2),
                        child: LinearProgressIndicator(
                          value: length == 0 ? 0 : at / length,
                          minHeight: 4,
                          color: ink.withValues(alpha: .75),
                          backgroundColor: ink.withValues(alpha: .18),
                        ),
                      ),
                    ),
            ),
            ExcludeSemantics(child: time(length)),
          ],
        ),
      ),
    );
  }
}

class _Volume extends StatelessWidget {
  const _Volume(this.music, this.level);
  final ReadingMusic music;
  final double level;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 12),
      child: SizedBox(
        height: 48,
        child: Row(
          children: [
            MarkGlyph(Mark.soft, size: 18, color: tones.secondary),
            gap(8),
            Expanded(
              child: SliderTheme(
                data: _slim(context, 9),
                child: ReaderSlider(
                  value: level.clamp(0, 1),
                  activeColor: tones.ink,
                  inactiveColor: tones.ink.withValues(alpha: .18),
                  semanticFormatterCallback: (v) =>
                      context.words.musicVolume((v * 100).round()),
                  onChanged: music.setVolume,
                  onChangeEnd: music.keepVolume,
                ),
              ),
            ),
            gap(8),
            MarkGlyph(Mark.loud, size: 18, color: tones.secondary),
          ],
        ),
      ),
    );
  }
}

class _CardRow extends StatelessWidget {
  const _CardRow(
    this.label,
    this.icon,
    this.run, {
    this.hint,
    this.note,
    this.end,
  });
  final String label;
  final String? hint, note;
  final Widget icon;
  final Widget? end;
  final VoidCallback? run;

  @override
  Widget build(BuildContext context) {
    final row = Container(
      constraints: const BoxConstraints(minHeight: 48),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
      child: Row(
        spacing: 12,
        children: [
          icon,
          Expanded(
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (hint case final words?) text(words, 13, color: muted),
                text(label, 17, tracking: -.25),
              ],
            ),
          ),
          if (note case final words?) text(words, 15, color: muted),
          ?end,
        ],
      ),
    );
    final name = [?hint, label, ?note].join(', ');
    return run == null
        ? Semantics(
            label: name,
            excludeSemantics: true,
            child: Opacity(opacity: .55, child: row),
          )
        : Press(name, run!, row, radius: 15);
  }
}
