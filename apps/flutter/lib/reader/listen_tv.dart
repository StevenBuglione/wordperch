import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../data/catalog.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'artwork.dart';
import 'chapter_name.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'listen_controller.dart';
import 'listen_passage.dart';
import 'tv/go.dart';
import 'tv/pages.dart';

class TvListen extends StatelessWidget {
  const TvListen(this.session, this.book, this.player, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ListenController player;

  static const _cover = 443.0, _between = 104.0;

  @override
  Widget build(BuildContext context) => BookLight(
    session,
    book,
    Padding(
      padding: const EdgeInsets.fromLTRB(96, TvPages.head, 96, TvPages.foot),
      child: Row(
        children: [
          SizedBox(width: _cover, child: _side(context)),
          const SizedBox(width: _between),
          Expanded(child: _words(context)),
        ],
      ),
    ),
    immersive: true,
    dim: .25,
    ceiling: TvPages.lightBehindWords,
  );

  Widget _side(BuildContext context) {
    final words = context.words, r = player.r;
    final minutes = math.max(1, player.chapterMinutes.round());
    return MediaQuery.withClampedTextScaling(
      maxScaleFactor: 1.3,
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Flexible(
            child: LayoutBuilder(
              builder: (context, box) => BookCover(
                session,
                book,
                math.min(_cover / .704, box.maxHeight),
                lifted: true,
                alignment: Alignment.centerLeft,
              ),
            ),
          ),
          gap(34),
          text(
            chapterLine(words, r) ?? words.readerOpeningPages,
            31,
            weight: FontWeight.w600,
            lines: 2,
          ),
          gap(6),
          text(book.title, 26, color: muted, lines: 1),
          gap(26),
          Semantics(
            label: words.clientChapterProgress,
            value: words.libraryPercentRead((player.position * 100).round()),
            child: ClipRRect(
              borderRadius: BorderRadius.circular(4),
              child: SizedBox(
                height: 7,
                width: double.infinity,
                child: ColoredBox(
                  color: const Color(0x3dffffff),
                  child: FractionallySizedBox(
                    alignment: AlignmentDirectional.centerStart,
                    widthFactor: player.position.clamp(0.0, 1.0),
                    child: const ColoredBox(color: Colors.white),
                  ),
                ),
              ),
            ),
          ),
          gap(16),
          Row(
            children: [
              if (!player.canPause) ...[
                const WpGlyph(Icons.pause, size: 26, color: muted),
                gap(12),
              ],
              Expanded(
                child: text(
                  words.readerMinutesLeftInChapter(minutes),
                  26,
                  color: muted,
                  lines: 1,
                ),
              ),
            ],
          ),
        ],
      ),
    );
  }

  Widget _words(BuildContext context) {
    final words = context.words, r = player.r;
    if (player.remaining > 0) {
      return _notice(
        words.tvListenStartsIn(player.remaining),
        chapterLine(words, r, (r.section + 1, 0)) ?? words.readerChapterNext,
        words.readerChapterContinue,
      );
    }
    if (player.ended) {
      return _notice(book.title, words.focusTurnEnd, words.readerFinishBook);
    }
    if (player.error != null) {
      return Center(
        child: text(words.readerListenTvNoVoice, 40, align: TextAlign.center),
      );
    }
    return RepaintBoundary(
      child: ShaderMask(
        blendMode: BlendMode.dstIn,
        shaderCallback: (box) => const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: [
            Color(0x00000000),
            Color(0xff000000),
            Color(0xff000000),
            Color(0x00000000),
          ],
          stops: [0, .16, .84, 1],
        ).createShader(box),
        child: ListenPassage(player, true),
      ),
    );
  }

  Widget _notice(String above, String title, String doing) => Column(
    mainAxisAlignment: MainAxisAlignment.center,
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(above, 29, color: muted, lines: 1),
      gap(14),
      text(title, 57, book: true, weight: FontWeight.w500, lines: 3),
      gap(38),
      TvGo(doing),
    ],
  );
}
