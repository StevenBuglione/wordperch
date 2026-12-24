import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../../kit.dart';
import '../../reader/library_notice.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/adaptive.dart';
import '../../ui/story/look.dart';
import '../../ui/wp_glyph.dart';
import '../a2ui/story/home.dart';
import '../front/home_sections.dart';
import '../front/pieces.dart';
import 'edition.dart';
import 'talk_menu.dart';

class ReturnHome extends StatelessWidget {
  const ReturnHome(
    this.book,
    this.size,
    this.cover, {
    this.talk,
    this.tryFirst,
    this.resume,
    this.scroll,
    this.told = false,
    super.key,
  });
  final CatchUpBook book;
  final CatchUpSize size;
  final StoryCover cover;
  final VoidCallback? talk, tryFirst, resume;
  final ScrollController? scroll;
  final bool told;

  @override
  Widget build(BuildContext context) => ReachTop(
    heading: const PhoneHomeTitle(),
    (context, status) => ListView(
      controller: scroll,
      clipBehavior: Clip.none,
      padding: EdgeInsets.only(
        top: status,
        bottom: PhoneChrome.clearanceOf(context) + 24,
      ),
      children: [
        gap(12),
        Center(
          child: StoryJacket(
            cover,
            book.title,
            book.author,
            wide: _tall(context) / 1.49,
          ),
        ),
        gap(20),
        _line(context, book.title, 28, bold: true),
        gap(5),
        _line(context, '${_place()}  ·  ${book.left}', 17),
        gap(18),
        Center(
          child: SizedBox(
            width: 210,
            child: Column(
              spacing: 14,
              children: [
                PlaceLine(book.percent),
                const ResumeButton('Resume', width: double.infinity),
              ],
            ),
          ),
        ),
        gap(30),
        if (size == CatchUpSize.leaf) ...[
          ReturnCard(
            told ? book.story.now : const CatchUpWords().stopped(book.chapter),
            ago: told ? null : const CatchUpWords().ago(book.story.away),
            fill: StoryLook(
              colors: cover.colors,
              tones: Tones.of(context),
              child: const SizedBox.shrink(),
            ).card,
            open: resume ?? () {},
            talk: talk,
            tryFirst: tryFirst,
          ),
          gap(46),
        ],
        const NextInSeries(),
        gap(46),
        const FinishTonight(),
      ],
    ),
  );

  double _tall(BuildContext context) =>
      (displayOf(context).h * .355).clamp(220.0, 330.0);
  String _place() => const CatchUpWords().chapter(book.chapter);

  Widget _line(
    BuildContext context,
    String words,
    double size, {
    bool bold = false,
  }) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 32),
    child: text(
      words,
      size,
      weight: bold ? FontWeight.w700 : FontWeight.w400,
      tracking: bold ? -.85 : -.35,
      height: bold ? 1.09 : 1.2,
      color: bold ? Tones.of(context).ink : Tones.of(context).coverCaption,
      align: TextAlign.center,
    ),
  );
}

class ReturnCard extends StatelessWidget {
  const ReturnCard(
    this.now, {
    required this.fill,
    required this.open,
    this.ago,
    this.talk,
    this.tryFirst,
    super.key,
  });
  final String now;
  final String? ago;
  final Color fill;
  final VoidCallback open;
  final VoidCallback? talk, tryFirst;

  VoidCallback? _held(BuildContext card) => switch ((talk, tryFirst)) {
    (final talk?, final tryFirst?) => () => unawaited(
      chooseTalk(
        card,
        talk: talk,
        tryFirst: tryFirst,
        origin: AlignmentDirectional.bottomStart,
      ),
    ),
    _ => null,
  };

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: pageEdge),
      child: Builder(
        builder: (card) => DecoratedBox(
          decoration: BoxDecoration(
            color: fill,
            borderRadius: BorderRadius.circular(24),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Press(
                now,
                open,
                Padding(
                  padding: EdgeInsets.fromLTRB(
                    20,
                    18,
                    20,
                    talk == null ? 18 : 4,
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      text(now, 20, weight: FontWeight.w600),
                      if (ago case final ago?)
                        text(ago, 16, color: Tones.of(context).coverCaption),
                    ],
                  ),
                ),
                onLongPress: _held(card),
                radius: 24,
                grow: false,
              ),
              if (talk case final talk?)
                Press(
                  const CatchUpWords().talk,
                  talk,
                  Padding(
                    padding: const EdgeInsets.fromLTRB(20, 10, 20, 18),
                    child: Row(
                      spacing: 9,
                      children: [
                        WpGlyph(Icons.graphic_eq, size: 22, color: ink),
                        Flexible(
                          child: text(
                            const CatchUpWords().talk,
                            17,
                            weight: FontWeight.w600,
                            tracking: -.3,
                          ),
                        ),
                      ],
                    ),
                  ),
                  onLongPress: _held(card),
                  radius: 24,
                  grow: false,
                ),
            ],
          ),
        ),
      ),
    );
  }
}
