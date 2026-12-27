import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../data/films.dart';
import '../../domain/cover_title.dart';
import '../../kit.dart';
import '../../ui/book_cloth.dart';
import '../../ui/haptics.dart';
import '../../ui/worded_end.dart';
import '../../ui/wp_glyph.dart';
import '../artwork.dart';
import '../front/parts.dart';
import '../i18n/language.dart';
import 'picture.dart';
import 'words.dart';

class StillCard extends StatelessWidget {
  const StillCard({
    required this.name,
    required this.open,
    required this.width,
    required this.child,
    this.over,
    this.title,
    this.note,
    this.share,
    this.tick = false,
    this.hold,
    super.key,
  });
  final String name;
  final VoidCallback open;
  final ValueChanged<BuildContext>? hold;
  final double width;
  final Widget child;
  final String? over, title, note;
  final double? share;
  final bool tick;

  static const _soft = Color(0xdbffffff);

  static double roomy(BuildContext context, double width) => stacksRows(context)
      ? math.max(width, math.min(pageRoom(context), 420))
      : width;

  static double tall(BuildContext context, double width) {
    final scaler = MediaQuery.textScalerOf(context);
    final lines = scaler.scale(12) * 2.6 + scaler.scale(15) * 1.3 + 26;
    final still = width * 9 / 16;
    return lines > still ? lines : still;
  }

  @override
  Widget build(BuildContext context) => Builder(
    builder: (cell) => Press(
      name,
      open,
      stacksRows(context)
          ? _above(context)
          : SizedBox(
              width: width,
              height: tall(context, width),
              child: ClipRRect(
                borderRadius: BorderRadius.circular(UiCorner.small),
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    const ColoredBox(color: Color(0xff1c1c20)),
                    child,
                    if (title != null || note != null) const FilmShade(),
                    if (tick)
                      const PositionedDirectional(
                        top: 10,
                        end: 10,
                        child: WpGlyph(
                          Icons.check,
                          size: 18,
                          color: Colors.white,
                        ),
                      ),
                    Positioned(
                      left: 12,
                      right: 12,
                      bottom: 10,
                      child: _words(lines: 1),
                    ),
                  ],
                ),
              ),
            ),
      radius: UiCorner.small,
      grow: false,
      onLongPress: switch (hold) {
        final run? => () {
          Haptics.open();
          run(cell);
        },
        null => null,
      },
    ),
  );

  Widget _above(BuildContext context) {
    final tones = Tones.of(context);
    return SizedBox(
      width: width,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          ClipRRect(
            borderRadius: BorderRadius.circular(UiCorner.small),
            child: SizedBox(
              height: width * 9 / 16,
              child: Stack(
                fit: StackFit.expand,
                children: [
                  const ColoredBox(color: Color(0xff1c1c20)),
                  child,
                  if (tick)
                    const PositionedDirectional(
                      top: 10,
                      end: 10,
                      child: WpGlyph(
                        Icons.check,
                        size: 18,
                        color: Colors.white,
                      ),
                    ),
                ],
              ),
            ),
          ),
          if (over != null || title != null || note != null) gap(10),
          _words(ink: tones.ink, soft: tones.secondary),
        ],
      ),
    );
  }

  Widget _words({Color ink = Colors.white, Color soft = _soft, int? lines}) =>
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (over case final line?)
            text(
              line,
              PhoneText.note.size,
              weight: FontWeight.w600,
              color: soft,
              lines: lines,
            ),
          if (title case final line?)
            text(
              line,
              15,
              weight: FontWeight.w600,
              tracking: -.2,
              color: ink,
              lines: lines,
            ),
          if (share != null || note != null)
            Padding(
              padding: const EdgeInsets.only(top: 2),
              child: Row(
                spacing: 8,
                children: [
                  if (share case final part?)
                    FilmBar(part, width: 44, ink: ink),
                  if (note case final line?)
                    Flexible(
                      child: text(
                        line,
                        PhoneText.note.size,
                        color: soft,
                        lines: lines,
                      ),
                    ),
                ],
              ),
            ),
        ],
      );
}

Widget filmFace(Films films, VideoCard card, double width) => FilmPicture.wide(
  films,
  card,
  width: width,
  missing: DecoratedBox(
    decoration: BoxDecoration(
      gradient: BookCloth.of(coverTitle(card.title)).face,
    ),
    child: const SizedBox.expand(),
  ),
);

StillCard filmStill(
  BuildContext context,
  Films films,
  VideoCard card, {
  required double width,
  required VoidCallback open,
  ValueChanged<BuildContext>? hold,
  bool within = false,
}) {
  final words = context.words;
  final number = card.within?.episode;
  return StillCard(
    name: filmSpoken(words, card),
    open: open,
    hold: hold,
    width: width,
    over: within
        ? number == null
              ? null
              : words.watchEpisode(number)
        : card.within?.long(words),
    title: within ? card.title : filmName(words, card),
    share: card.share,
    note: within ? card.left(words) ?? card.length(words) : card.note(words),
    tick: within && card.seen,
    child: filmFace(films, card, width),
  );
}

class PhoneLane extends StatefulWidget {
  const PhoneLane(
    this.title, {
    required this.width,
    required this.count,
    required this.cell,
    this.all,
    this.start = 0,
    this.space = 12,
    super.key,
  });
  final String? title;
  final double width, space;
  final int count, start;
  final VoidCallback? all;
  final IndexedWidgetBuilder cell;

  @override
  State<PhoneLane> createState() => _PhoneLaneState();
}

class _PhoneLaneState extends State<PhoneLane> {
  late final _scroll = ScrollController(
    initialScrollOffset: widget.start <= 0
        ? 0
        : widget.start * (widget.width + widget.space) - widget.space * 2,
  );

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      if (widget.title case final line?) FrontHeading(line, open: widget.all),
      SingleChildScrollView(
        controller: _scroll,
        scrollDirection: Axis.horizontal,
        clipBehavior: Clip.none,
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: widget.space,
          children: [
            for (var i = 0; i < widget.count; i++) widget.cell(context, i),
          ],
        ),
      ),
    ],
  );
}

class PhonePoster extends StatelessWidget {
  const PhonePoster(
    this.films,
    this.card,
    this.width, {
    required this.open,
    required this.hold,
    super.key,
  });
  final Films films;
  final VideoCard card;
  final double width;
  final VoidCallback open;
  final ValueChanged<BuildContext> hold;

  @override
  Widget build(BuildContext context) => Builder(
    builder: (cell) => Press(
      filmSpoken(context.words, card),
      open,
      ClipRRect(
        borderRadius: BorderRadius.circular(UiCorner.small),
        child: SizedBox(
          width: width,
          height: width * 1.5,
          child: Stack(
            fit: StackFit.expand,
            children: [
              FilmPicture(
                films,
                card.work,
                card.pictures,
                kinds: FilmPicture.posters,
                width: width,
                missing: PlainCover(coverTitle(card.title), width),
              ),
              if (card.share case final part?)
                Positioned(left: 8, right: 8, bottom: 8, child: FilmBar(part)),
            ],
          ),
        ),
      ),
      radius: UiCorner.small,
      grow: false,
      onLongPress: () {
        Haptics.open();
        hold(cell);
      },
    ),
  );
}
