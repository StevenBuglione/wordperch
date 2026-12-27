import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/api.dart' show ApiFailure;
import '../../data/music_shelf.dart';
import '../../domain/music.dart';
import '../../kit.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/route.dart';
import 'cover.dart';
import 'desk.dart';
import 'mark.dart';
import 'picker.dart';

class MusicLine extends StatelessWidget {
  const MusicLine(
    this.title, {
    required this.leading,
    required this.onTap,
    this.detail,
    this.trailing,
    this.divider = true,
    this.strong = false,
    this.indent = 68,
    super.key,
  });
  final String title;
  final String? detail;
  final Widget leading;
  final Widget? trailing;
  final VoidCallback onTap;
  final bool divider, strong;
  final double indent;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final lines = stacksRows(context) ? null : 2;
    return Press(
      [title, ?detail].join(', '),
      onTap,
      Stack(
        children: [
          Container(
            constraints: const BoxConstraints(minHeight: 68),
            padding: const EdgeInsets.symmetric(vertical: 8),
            child: Row(
              children: [
                leading,
                gap(14),
                Expanded(
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(
                        title,
                        17,
                        lines: lines,
                        tracking: -.2,
                        weight: strong ? FontWeight.w600 : FontWeight.w400,
                      ),
                      if (detail case final line?) ...[
                        gap(2),
                        text(
                          line,
                          14,
                          lines: lines,
                          color: muted,
                          tracking: -.1,
                          phone: PhoneText.second,
                        ),
                      ],
                    ],
                  ),
                ),
                if (trailing case final end?) ...[gap(10), end],
              ],
            ),
          ),
          if (divider)
            PositionedDirectional(
              start: indent,
              end: 0,
              bottom: 0,
              height: .6,
              child: ColoredBox(color: ink.withValues(alpha: .14)),
            ),
        ],
      ),
      grow: false,
      radius: 12,
    );
  }
}

class Forward extends StatelessWidget {
  const Forward({super.key});
  @override
  Widget build(BuildContext context) => WpGlyph(
    Icons.chevron_right,
    size: 18,
    color: Tones.of(context).ink.withValues(alpha: .4),
  );
}

class MusicGlyph extends StatelessWidget {
  const MusicGlyph(this.mark, this.side, {super.key});
  final Mark mark;
  final double side;
  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    return Container(
      width: side,
      height: side,
      alignment: Alignment.center,
      decoration: pane(
        radius: (side * .09).clamp(6.0, 14.0),
        fill: tones.ink.withValues(alpha: .08),
      ),
      child: MarkGlyph(mark, size: side * .44, color: tones.secondary),
    );
  }
}

class BookMusicRow extends StatefulWidget {
  const BookMusicRow(this.session, this.book, {this.heard, super.key});
  final LibrarySession session;
  final String book;
  final List<MusicChapter>? heard;

  @override
  State<BookMusicRow> createState() => _BookMusicRowState();
}

class _BookMusicRowState extends State<BookMusicRow> {
  MusicDesk get desk => widget.session.music;
  late final choices = desk.choices(widget.book);

  @override
  void initState() {
    super.initState();
    final heard = widget.heard;
    if (heard != null && choices.edition == null) {
      choices.reading(widget.book, heard);
    }
    unawaited(load());
  }

  Future<void> load() async {
    await desk.ready();
    if (!mounted || !desk.offered) return;
    try {
      await choices.load();
    } on ApiFailure catch (_) {}
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([desk, choices]),
    builder: (context, _) {
      final music = choices.music;
      if (!desk.offered || music == null) return const SizedBox.shrink();
      final w = context.words, choice = music.book;
      final chosen = plays(choice) ? choice : null;
      Widget line(String? artist) => MusicLine(
        w.musicWhileReading,
        detail: chosen == null
            ? w.musicChooseQuietly
            : [
                chosen.title ?? w.musicTitle,
                if (!chosen.available)
                  w.musicMissing
                else if (music.on)
                  ?artist
                else
                  w.musicOff,
              ].join(' · '),
        leading: chosen == null
            ? const MusicGlyph(Mark.note, 52)
            : MusicCover.of(desk, chosen, 52),
        trailing: const Forward(),
        onTap: () => openMusic(context, widget.session, choices),
        divider: false,
      );
      return chosen == null
          ? line(null)
          : MusicFacts(desk, chosen, (_, item) => line(item?.details?.artist));
    },
  );
}

class MusicFacts extends StatefulWidget {
  const MusicFacts(this.desk, this.choice, this.builder, {super.key});
  final MusicDesk desk;
  final MusicChoice choice;
  final Widget Function(BuildContext context, MusicItem? item) builder;

  @override
  State<MusicFacts> createState() => _MusicFactsState();
}

class _MusicFactsState extends State<MusicFacts> {
  late Future<MusicItem?> facts = _find();
  Future<MusicItem?> _find() => widget.choice.available
      ? widget.desk.shelf.known(widget.choice.source!, widget.choice.item!)
      : Future.value();

  @override
  void didUpdateWidget(MusicFacts old) {
    super.didUpdateWidget(old);
    if (!sameMusic(old.choice, widget.choice)) facts = _find();
  }

  @override
  Widget build(BuildContext context) => FutureBuilder(
    future: facts,
    builder: (context, found) => widget.builder(context, found.data),
  );
}

String musicError(BuildContext context, Object error) {
  final w = context.words;
  return switch (error is ApiFailure ? error.code : null) {
    'music_destination_busy' => w.musicBusyPlace,
    'music_destination_needed' => w.musicNeedsPlace,
    'music_destination_gone' ||
    'music_destination_not_found' ||
    'music_unreachable' ||
    'music_failed' ||
    'music_busy' => w.musicSilent,
    'music_not_found' => w.musicMissing,
    'music_cannot_play' => w.musicCannotPlay,
    _ => humanError(error),
  };
}

Future<T?> openInside<T>(BuildContext context, Widget page) =>
    Navigator.of(context).push<T>(
      SettingsDetail<T>(
        builder: (_) => page,
        sheet: false,
        reduced: MediaQuery.disableAnimationsOf(context),
      ),
    );
