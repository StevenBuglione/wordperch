import 'package:material_ui/material_ui.dart';

import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../artwork.dart';
import '../../corners/icons.dart';
import '../../i18n/language.dart';
import '../../library_session.dart';
import '../side.dart';
import 'cards.dart';
import 'flight.dart';
import 'keys.dart';
import 'line.dart';

enum PausePart { line, buttons, pills, cards }

enum PausePanel { info, chapter, chapters, reading }

typedef PauseStand = ({PausePart part, int at, PausePanel? panel});

typedef PauseTime = ({double place, double at, Duration gone, Duration left});

class PauseView extends StatelessWidget {
  const PauseView(
    this.session,
    this.book, {
    required this.open,
    required this.scene,
    required this.stand,
    required this.time,
    required this.lead,
    required this.panels,
    this.flight,
    this.stepping = false,
    this.chapters = const [],
    this.people = const [],
    super.key,
  });
  final LibrarySession session;
  final CatalogBook book;
  final Animation<double> open;
  final PauseScene scene;
  final PausedFlight? flight;
  final PauseStand stand;
  final PauseTime time;
  final String lead;
  final List<PausePanel> panels;
  final bool stepping;
  final List<PauseChapter> chapters;
  final List<PausePerson> people;

  static const area = Rect.fromLTRB(TvSide.edge, 92, 1306, 664);
  static const _cover = 560.0;
  static const _title = 750.0, _line = 868.0, _pills = 960.0;
  static const _raised = 696.0, _panel = 800.0;

  @override
  Widget build(BuildContext context) => ToneScope(
    Tones.of(context) == Tones.contrast ? Tones.contrast : Tones.couch,
    child: Stack(
      fit: StackFit.expand,
      children: [
        _arriving(
          from: const Offset(70, 0),
          after: .2,
          child: Align(
            alignment: Alignment.topRight,
            child: Padding(
              padding: const EdgeInsets.only(top: 92, right: TvSide.edge),
              child: BookCover(
                session,
                book,
                _cover,
                lifted: true,
                alignment: Alignment.topRight,
              ),
            ),
          ),
        ),
        _picture(context),
        _arriving(
          from: const Offset(0, 46),
          after: .34,
          child: _controls(context),
        ),
      ],
    ),
  );

  Widget _picture(BuildContext context) => TweenAnimationBuilder<double>(
    key: ValueKey(scene.index),
    tween: Tween(begin: stepping ? 1 : 0, end: 0),
    duration: motion(context, 320),
    curve: Curves.easeOutCubic,
    builder: (_, value, child) =>
        Transform.translate(offset: Offset(0, 40 * value), child: child),
    child: RepaintBoundary(
      child: CustomPaint(
        size: Size.infinite,
        painter: PausePainter(scene, flight, open),
      ),
    ),
  );

  Widget _arriving({
    required Offset from,
    required double after,
    required Widget child,
  }) => AnimatedBuilder(
    animation: open,
    child: child,
    builder: (_, child) {
      final part = ((open.value - after) / (1 - after)).clamp(0.0, 1.0);
      final shown = Curves.easeOutCubic.transform(part);
      return IgnorePointer(
        ignoring: shown < 1,
        child: Opacity(
          opacity: shown,
          child: Transform.translate(offset: from * (1 - shown), child: child),
        ),
      );
    },
  );

  Widget _controls(BuildContext context) {
    final words = context.words;
    final panel = stand.panel;
    Widget here(double top, double height, Widget child) => AnimatedPositioned(
      duration: motion(context, 320),
      curve: Curves.easeOutCubic,
      left: TvSide.edge,
      right: TvSide.edge,
      top: top,
      height: height,
      child: child,
    );
    Widget seen(Widget child, {required bool on}) => AnimatedOpacity(
      opacity: on ? 1 : 0,
      duration: motion(context, on ? 260 : 160),
      child: child,
    );
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.3,
      child: Stack(
        children: [
          here(
            panel == null ? _title : _title - 60,
            100,
            seen(_heading(context), on: panel == null),
          ),
          here(
            panel == null ? _line : _line - 60,
            PauseLine.tall,
            seen(
              PauseLine(
                place: time.place,
                at: time.at,
                gone: time.gone,
                left: time.left,
                lit: stand.part == PausePart.line,
              ),
              on: panel == null,
            ),
          ),
          here(
            panel == null ? _pills : _raised,
            PausePill.tall,
            seen(
              Row(
                spacing: 18,
                children: [
                  for (final (i, one) in panels.indexed)
                    PausePill(
                      _name(words, one),
                      lit: stand.part == PausePart.pills && stand.at == i,
                      chosen: one == panel,
                    ),
                ],
              ),
              on: !stepping,
            ),
          ),
          here(_pills, PausePill.tall, seen(_hint(context), on: stepping)),
          here(
            panel == null ? 1080 : _panel,
            PauseStrip.tall,
            seen(_open(context), on: panel != null),
          ),
        ],
      ),
    );
  }

  Widget _heading(BuildContext context) {
    final words = context.words;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: 20,
      children: [
        Expanded(
          child: Column(
            mainAxisAlignment: MainAxisAlignment.end,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              text(lead, 27, weight: FontWeight.w500, lines: 1),
              gap(2),
              text(
                book.title,
                54,
                weight: FontWeight.w700,
                tracking: -1.4,
                height: 1.12,
                lines: 1,
              ),
            ],
          ),
        ),
        if (!stepping)
          for (final (i, (name, icon)) in [
            (words.tvPauseListenHere, CornerIcons.aloud),
            (words.settingsSpeed, Icons.speed),
            (words.tvPauseMusic, CornerIcons.music),
          ].indexed)
            PauseRound(
              name,
              icon,
              lit: stand.part == PausePart.buttons && stand.at == i,
            ),
      ],
    );
  }

  Widget _hint(BuildContext context) {
    final words = context.words;
    Widget key(String name, String does) => Row(
      spacing: 14,
      children: [
        Container(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 6),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(12),
            border: Border.all(
              color: Colors.white.withValues(alpha: .5),
              width: 2,
            ),
          ),
          child: text(name, 24, weight: FontWeight.w600),
        ),
        text(does, 27),
      ],
    );
    return Row(
      spacing: 46,
      children: [
        key(words.tvPauseKeyOk, words.tvPauseReadHere),
        key(words.tvPauseKeyBack, words.tvPauseGoBack),
      ],
    );
  }

  Widget _open(BuildContext context) {
    final lit = stand.part == PausePart.cards ? stand.at : -1;
    return switch (stand.panel) {
      PausePanel.chapters => PauseStrip(
        width: PauseChapterCard.width,
        from: lit < 0 ? chapters.indexWhere((one) => one.here) : lit,
        children: [
          for (final (i, one) in chapters.indexed)
            PauseChapterCard(one, lit: i == lit),
        ],
      ),
      PausePanel.chapter => PauseStrip(
        width: PausePersonCard.width,
        from: 0,
        children: [
          for (final (i, one) in people.indexed)
            PausePersonCard(one, lit: i == lit),
        ],
      ),
      _ => const SizedBox.shrink(),
    };
  }

  String _name(ReaderStrings words, PausePanel panel) => switch (panel) {
    PausePanel.info => words.tvPauseInfo,
    PausePanel.chapter => words.tvPauseInChapter,
    PausePanel.chapters => words.libraryBookChapters,
    PausePanel.reading => words.couchContinueReading,
  };
}
