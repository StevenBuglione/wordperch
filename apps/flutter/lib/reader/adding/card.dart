import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/arrival.dart';
import '../../kit.dart';
import '../../ui/glass_menu.dart';
import '../../ui/menu_button.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../collections/membership.dart';
import '../components.dart' show showPage;
import '../front/cover_faces.dart';
import '../front/parts.dart';
import '../front/series_place.dart';
import '../i18n/language.dart';
import 'ai_offer.dart';
import 'desk.dart';
import 'pieces.dart';
import 'question.dart';
import 'stop.dart';
import 'words.dart';

class ArrivalCard extends StatelessWidget {
  const ArrivalCard(this.desk, this.arrival, {super.key});
  final AddingDesk desk;
  final Arrival arrival;

  @override
  Widget build(BuildContext context) {
    final question = arrival.asks ? arrival.question : null;
    final book = question == null ? arrival.book : null;
    return CoverTinted(desk.session, book == null ? null : coverOf(book), (
      context,
      tint,
    ) {
      final ground = Color.alphaBlend(tint, Tones.of(context).canvas);
      return Padding(
        padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
        child: StopHold(
          context.words.addingStop,
          arrival.stoppable || arrival.retry
              ? () => desk.stop([arrival])
              : null,
          ground: ground,
          lifted: (_) => Padding(
            padding: const EdgeInsets.all(16),
            child: ListenableBuilder(
              listenable: desk.queue,
              builder: (_, _) =>
                  _Story(desk, desk.queue[arrival.key] ?? arrival),
            ),
          ),
          child: Container(
            padding: const EdgeInsets.all(16),
            decoration: BoxDecoration(
              color: ground,
              borderRadius: BorderRadius.circular(UiCorner.group),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                if (question == null)
                  _Story(desk, arrival)
                else
                  QuestionBody(
                    desk,
                    arrival,
                    question,
                    key: ValueKey(question.id),
                  ),
                if (arrival.offersAi && desk.queue.offer == arrival.place.group)
                  AiOffer(desk, under: true),
              ],
            ),
          ),
        ),
      );
    });
  }
}

class _Story extends StatefulWidget {
  const _Story(this.desk, this.arrival);
  final AddingDesk desk;
  final Arrival arrival;

  @override
  State<_Story> createState() => _StoryState();
}

class _StoryState extends State<_Story> {
  final _cover = GlobalKey();
  AddingDesk get desk => widget.desk;
  Arrival get arrival => widget.arrival;

  void _follow(Said line) => desk.follow(
    context,
    line,
    book: arrival.book,
    from: switch (_cover.currentContext) {
      final cover? => SeriesPlace.rectOf(cover),
      null => null,
    },
  );

  @override
  Widget build(BuildContext context) {
    final high = arrival.failed ? 96.0 : 144.0;
    return BesideOrBelow(
      SizedBox(
        width: high * 2 / 3,
        height: high,
        child: Align(
          alignment: AlignmentDirectional.topStart,
          child: AwaitedCover(
            arrival.book?.id,
            ArrivingCover(desk.session, arrival, high, key: _cover),
          ),
        ),
      ),
      gap: 16,
      alignment: CrossAxisAlignment.start,
      child: ConstrainedBox(
        constraints: BoxConstraints(minHeight: high),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisAlignment: MainAxisAlignment.spaceBetween,
          children: [
            _words(context),
            if (!arrival.moving && arrival.stage != ArrivalStage.checking)
              ArrivalActions(desk, arrival),
          ],
        ),
      ),
    );
  }

  Widget _words(BuildContext context) {
    final book = arrival.book;
    final line = said(context, arrival, desk.queue.limits);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          book?.title ?? arrival.name,
          book == null ? PhoneText.body.size : PhoneText.lead.size,
          weight: book == null ? FontWeight.w500 : FontWeight.w700,
          tracking: book == null ? -.35 : -.5,
          height: 1.16,
          lines: book == null ? 1 : 2,
        ),
        if (book != null && (book.author.isNotEmpty || arrival.private)) ...[
          gap(2),
          Wrap(
            spacing: 10,
            children: [
              if (book.author.isNotEmpty)
                text(
                  book.author,
                  PhoneText.second.size,
                  lines: 1,
                  color: quietOnTint(context),
                  tracking: -.2,
                ),
              if (arrival.private) const OnlyYou(),
            ],
          ),
        ],
        if (arrival.moving) ...[
          gap(12),
          SentLine(arrival.part, still: arrival.stage == ArrivalStage.paused),
          gap(7),
          text(
            context.words.addingSentOf(
              context.words.figures(megabytes(arrival.sent)),
              context.words.figures(megabytes(arrival.bytes)),
            ),
            PhoneText.note.size,
            color: quietOnTint(context),
          ),
        ],
        if (line != null) ...[gap(10), SaidLine(line, () => _follow(line))],
      ],
    );
  }
}

class SaidLine extends StatelessWidget {
  const SaidLine(this.line, this.open, {super.key});
  final Said line;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final leads = line.leads != null;
    TextStyle style(FontWeight weight) => type(
      PhoneText.second.size,
      color: ink.withValues(alpha: .9),
      tracking: -.2,
      height: 1.32,
      weight: weight,
      optical: true,
    );
    final words = Text.rich(
      TextSpan(
        style: style(FontWeight.w400),
        children: [
          TextSpan(text: line.before),
          TextSpan(text: line.place, style: style(FontWeight.w600)),
          TextSpan(text: line.after),
          if (leads && !largeText(context)) ...[
            const TextSpan(text: '\u2060'),
            WidgetSpan(
              alignment: PlaceholderAlignment.middle,
              child: Padding(
                padding: const EdgeInsetsDirectional.only(start: 2),
                child: WpGlyph(
                  Icons.chevron_right,
                  size: 14,
                  color: ink.withValues(alpha: .7),
                ),
              ),
            ),
          ],
        ],
      ),
    );
    return Semantics(
      liveRegion: true,
      child: leads
          ? Press(line.whole, open, words, radius: 8, grow: false)
          : words,
    );
  }
}

class ArrivalActions extends StatelessWidget {
  const ArrivalActions(this.desk, this.arrival, {super.key});
  final AddingDesk desk;
  final Arrival arrival;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return Padding(
      padding: const EdgeInsets.only(top: 12),
      child: PillRow([
        if (arrival.book case final book? when arrival.readable)
          Pill(
            words.libraryVolumeRead,
            () => desk.readBook(context, book),
            strong: true,
          ),
        if (arrival.stage == ArrivalStage.added && arrival.fit?.undo == true)
          Pill(words.readerUndo, () => desk.undo(context, arrival)),
        if (arrival.stage == ArrivalStage.needsFile)
          Pill(words.addingChooseFile, () => desk.goOn(context, arrival)),
        if (arrival.failed)
          arrival.retry
              ? Pill(
                  words.commonTryAgain,
                  () => desk.tryAgain(context, arrival),
                )
              : Pill(
                  words.addingOk,
                  () => unawaited(desk.queue.forget(arrival.key)),
                ),
        if (arrival.stage == ArrivalStage.added) _More(desk, arrival),
      ]),
    );
  }
}

class _More extends StatelessWidget {
  const _More(this.desk, this.arrival);
  final AddingDesk desk;
  final Arrival arrival;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    return GlassMenuButton<VoidCallback>(
      label: words.libraryMore,
      choose: (run) => run(),
      items: [
        if (arrival.private && arrival.mayShare)
          GlassMenuItem(
            () => desk.share(context, arrival, everyone: true),
            words.addingShare,
            Icons.people_outline,
          ),
        GlassMenuItem(
          () => desk.details(context, arrival),
          words.addingDetails,
          Icons.info_outline,
        ),
        GlassMenuItem(
          () => unawaited(
            showPage<void>(
              context,
              CollectionDock.beside(
                context,
                Membership(desk.session, arrival.book!.id, lists: false),
              ),
            ),
          ),
          words.libraryMenuAddToCollection,
          Icons.add_circle_outline,
        ),
        null,
        GlassMenuItem(
          () => unawaited(desk.remove(context, arrival)),
          words.addingRemove,
          Icons.delete_outline,
          destructive: true,
        ),
      ],
      child: Container(
        width: withText(context, 36),
        height: withText(context, 36),
        alignment: Alignment.center,
        decoration: BoxDecoration(
          color: Tones.of(context).ink.withValues(alpha: .13),
          shape: BoxShape.circle,
        ),
        child: WpGlyph(
          Icons.more_horiz,
          size: withText(context, 19),
          color: Tones.of(context).ink,
        ),
      ),
    );
  }
}
