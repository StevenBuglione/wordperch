import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../domain/notebook/journal.dart';
import '../../domain/notebook/note_page.dart';
import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/cover_tint.dart';
import '../chapter_name.dart' show chapterSpoken;
import '../i18n/language.dart';
import 'titles.dart';

sealed class ThreadItem {
  const ThreadItem(this.over);
  final String? over;
}

class PageItem extends ThreadItem {
  const PageItem(this.page, super.over);
  final PageCard page;
}

class QuestionItem extends ThreadItem {
  const QuestionItem(this.question, super.over);
  final OpenQuestion question;
}

class ScrapItem extends ThreadItem {
  const ScrapItem(this.scrap, super.over, this.turn);
  final Scrap scrap;
  final int turn;
}

class RestItem extends ThreadItem {
  const RestItem(this.place, this.count) : super(null);
  final JournalPlace place;
  final int count;
}

class HereItem extends ThreadItem {
  const HereItem(this.chapter) : super(null);
  final int chapter;
}

class ClosedItem extends ThreadItem {
  const ClosedItem() : super(null);
}

const shownScraps = 3;

List<ThreadItem> threadItems(
  ReaderStrings w,
  JournalThread thread, {
  required int? here,
  required Set<JournalPlace> spread,
}) {
  var turn = 0;
  Iterable<ThreadItem> stretch(JournalStretch part, String? label) sync* {
    var over = label;
    String? once() {
      final said = over;
      over = null;
      return said;
    }

    for (final page in part.pages) {
      yield PageItem(page, once());
    }
    for (final question in part.questions) {
      yield QuestionItem(question, once());
    }
    final all =
        spread.contains(part.place) || part.scraps.length <= shownScraps + 1;
    for (final scrap in all ? part.scraps : part.scraps.take(shownScraps)) {
      yield ScrapItem(scrap, once(), turn++);
    }
    if (!all) yield RestItem(part.place, part.scraps.length - shownScraps);
  }

  final loose = thread.loose;
  return [
    for (final part in thread.read)
      ...stretch(part, chapterSpoken(w, part.chapter, part.title)),
    if (here != null) HereItem(here),
    for (final part in thread.later)
      ...stretch(part, chapterSpoken(w, part.chapter, part.title)),
    if (here != null && thread.later.isEmpty) const ClosedItem(),
    if (loose != null) ...stretch(loose, w.pagesNoPlace),
  ];
}

enum _Dot { ring, question, here, none }

class ThreadLine extends StatelessWidget {
  const ThreadLine(
    this.item, {
    required this.tint,
    required this.from,
    required this.to,
    required this.last,
    required this.page,
    required this.scrap,
    required this.rest,
    this.hold,
    this.straight = false,
    super.key,
  });
  final ThreadItem item;
  final CoverTint tint;
  final double from, to;
  final bool last, straight;
  final ValueChanged<String> page;
  final ValueChanged<Scrap> scrap;
  final void Function(BuildContext anchor, Scrap scrap)? hold;
  final ValueChanged<JournalPlace> rest;

  @override
  Widget build(BuildContext context) {
    final tone = Tones.of(context);
    final flat = tone == Tones.contrast;
    final a = flat ? tone.accent : tint.start;
    final b = flat ? tone.ink : tint.end;
    final item = this.item;
    final dot = switch (item) {
      PageItem() => _Dot.ring,
      QuestionItem() => _Dot.question,
      HereItem() => _Dot.here,
      ScrapItem(over: _?) => _Dot.ring,
      _ => _Dot.none,
    };
    final small = MediaQuery.textScalerOf(context).scale(14) * 1.3;
    final mid = switch (item) {
      HereItem() => MediaQuery.textScalerOf(context).scale(17) * 1.3 / 2,
      _ => small / 2,
    };
    return CustomPaint(
      painter: _ThreadPainter(
        top: Color.lerp(b, a, from)!,
        bottom: Color.lerp(b, a, to)!,
        mark: a,
        ground: tone.navigationCanvas,
        dot: dot,
        mid: mid,
        first: from == 0,
        last: last,
        rtl: Directionality.of(context) == TextDirection.rtl,
      ),
      child: Padding(
        padding: EdgeInsetsDirectional.only(
          start: 34,
          bottom: last ? 0 : (item is ScrapItem ? 14 : 26),
        ),
        child: _body(context, tone, item),
      ),
    );
  }

  Widget _over(BuildContext context, String label) => Padding(
    padding: const EdgeInsets.only(bottom: 3),
    child: text(label, 15, height: 1.3, color: Tones.of(context).coverCaption),
  );

  Widget _body(BuildContext context, Tones tone, ThreadItem item) {
    final w = context.words;
    Widget entry(String title, String caption, VoidCallback run) => Press(
      [?item.over, title, if (caption.isNotEmpty) caption].join('. '),
      run,
      SizedBox(
        width: double.infinity,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (item.over case final over?) _over(context, over),
            Text(
              title,
              style: type(
                22,
                book: !displayOf(context).mobile,
                weight: displayOf(context).mobile ? FontWeight.w700 : null,
                height: 1.16,
                tracking: -.3,
                color: tone.ink,
                optical: true,
              ),
            ),
            if (caption.isNotEmpty)
              Padding(
                padding: const EdgeInsets.only(top: 6),
                child: text(
                  caption,
                  15,
                  height: 1.36,
                  color: tone.coverCaption,
                  lines: 2,
                ),
              ),
          ],
        ),
      ),
      grow: false,
      radius: UiCorner.cell,
    );
    return switch (item) {
      PageItem(page: final card) => entry(
        pageTitle(w, card),
        card.title.trim().isEmpty
            ? ''
            : card.preview.replaceAll(RegExp(r'\s+'), ' ').trim(),
        () => page(card.id),
      ),
      QuestionItem(:final question) => entry(
        question.text,
        w.pagesWondering,
        () => page(question.page),
      ),
      ScrapItem() => _scrap(context, tone, item),
      RestItem(:final place, :final count) => Press(
        w.pagesMoreScraps(count),
        () => rest(place),
        ConstrainedBox(
          constraints: const BoxConstraints(minHeight: 44),
          child: Align(
            alignment: AlignmentDirectional.centerStart,
            widthFactor: 1,
            child: text(
              w.pagesMoreScraps(count),
              15,
              weight: FontWeight.w600,
              color: tone == Tones.contrast ? tone.accent : tint.start,
            ),
          ),
        ),
        grow: false,
        radius: UiCorner.cell,
      ),
      HereItem(:final chapter) => text(
        w.pagesHere(chapter),
        17,
        height: 1.3,
        weight: FontWeight.w600,
      ),
      ClosedItem() => text(
        w.pagesClosed,
        15,
        height: 1.4,
        color: tone.coverCaption,
      ),
    };
  }

  Widget _scrap(BuildContext context, Tones tone, ScrapItem item) {
    final w = context.words;
    final scrap = item.scrap;
    final light = scrap.kind == ScrapKind.highlight;
    final said = light || scrap.text.trim().isEmpty ? scrap.quote : scrap.text;
    final how = switch (scrap.kind) {
      ScrapKind.highlight => w.pagesHighlighted,
      ScrapKind.note => w.pagesNoted,
      ScrapKind.question => w.pagesAsked,
    };
    final hold = this.hold;
    final side = straight || item.turn.isEven
        ? AlignmentDirectional.centerStart
        : AlignmentDirectional.centerEnd;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (item.over case final over?) _over(context, over),
        Align(
          alignment: side,
          child: FractionallySizedBox(
            widthFactor: straight ? 1 : .92,
            child: Align(
              alignment: side,
              child: Builder(
                builder: (anchor) => Semantics(
                  customSemanticsActions: hold == null
                      ? null
                      : {
                          CustomSemanticsAction(label: w.pagesMore): () =>
                              hold(anchor, scrap),
                        },
                  child: Press(
                    '$said. $how',
                    () => this.scrap(scrap),
                    DecoratedBox(
                      decoration: BoxDecoration(
                        borderRadius: BorderRadius.circular(20),
                        color: tone.ink.withValues(
                          alpha: tone == Tones.paper ? .06 : .085,
                        ),
                        border: Border.all(
                          color: tone.ink.withValues(alpha: .09),
                        ),
                      ),
                      child: Padding(
                        padding: const EdgeInsets.fromLTRB(16, 12, 16, 13),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          spacing: 6,
                          children: [
                            if (straight)
                              const SizedBox(width: double.infinity),
                            Text(
                              said.trim().replaceAll(RegExp(r'\n\s*\n'), '\n'),
                              maxLines: 5,
                              overflow: TextOverflow.ellipsis,
                              style: light
                                  ? type(
                                      20,
                                      book: true,
                                      height: 1.24,
                                      color: tone.ink,
                                      optical: true,
                                    ).copyWith(fontStyle: FontStyle.italic)
                                  : type(17, height: 1.34, color: tone.ink),
                            ),
                            text(how, 15, color: tone.coverCaption),
                          ],
                        ),
                      ),
                    ),
                    grow: false,
                    radius: 20,
                    onLongPress: hold == null
                        ? null
                        : () => hold(anchor, scrap),
                  ),
                ),
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _ThreadPainter extends CustomPainter {
  const _ThreadPainter({
    required this.top,
    required this.bottom,
    required this.mark,
    required this.ground,
    required this.dot,
    required this.mid,
    required this.first,
    required this.last,
    required this.rtl,
  });
  final Color top, bottom, mark, ground;
  final _Dot dot;
  final double mid;
  final bool first, last, rtl;

  @override
  void paint(Canvas canvas, Size size) {
    final x = rtl ? size.width - 9 : 9.0;
    final centre = Offset(x, mid);
    final reach = last && dot != _Dot.none ? mid : size.height;
    final begin = first ? mid : 0.0;
    if (reach > begin) {
      final box = Rect.fromLTRB(x - 1, begin, x + 1, reach);
      canvas.drawRect(
        box,
        Paint()
          ..shader = LinearGradient(
            begin: Alignment.topCenter,
            end: Alignment.bottomCenter,
            colors: [top, bottom],
          ).createShader(box),
      );
    }
    final here = Color.lerp(top, bottom, .2)!;
    switch (dot) {
      case _Dot.none:
        break;
      case _Dot.ring:
        canvas
          ..drawCircle(centre, 7, Paint()..color = here)
          ..drawCircle(centre, 5, Paint()..color = ground);
      case _Dot.question:
        canvas.drawCircle(centre, 9, Paint()..color = mark);
        final letter = TextPainter(
          textDirection: TextDirection.ltr,
          text: TextSpan(
            text: '?',
            style: type(13, weight: FontWeight.w800, color: ground),
          ),
        )..layout();
        letter
          ..paint(canvas, centre - Offset(letter.width / 2, letter.height / 2))
          ..dispose();
      case _Dot.here:
        canvas
          ..drawCircle(
            centre,
            16,
            Paint()
              ..color = mark.withValues(alpha: .5)
              ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 9),
          )
          ..drawCircle(centre, 9, Paint()..color = mark);
    }
  }

  @override
  bool shouldRepaint(_ThreadPainter old) =>
      old.top != top ||
      old.bottom != bottom ||
      old.mark != mark ||
      old.ground != ground ||
      old.dot != dot ||
      old.mid != mid ||
      old.first != first ||
      old.last != last ||
      old.rtl != rtl;
}
