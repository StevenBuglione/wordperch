import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/arrival.dart';
import '../../kit.dart';
import '../../ui/shimmer.dart';
import '../../ui/wp_glyph.dart';
import '../collection_chrome.dart';
import '../components.dart';
import '../front/group_parts.dart';
import '../front/parts.dart';
import '../front/pushed_page.dart';
import '../front/seated_cover.dart';
import '../i18n/language.dart';
import '../page_top.dart';
import '../phone_chrome.dart';
import 'ai_offer.dart';
import 'card.dart';
import 'desk.dart';
import 'pieces.dart';
import 'question.dart';
import 'stop.dart';
import 'words.dart';

String _title(ReaderStrings words, ArrivalGroup batch) {
  final all = batch.items.length, shelved = batch.shelved;
  if (!batch.done) return words.addingBatchAdding(all, all);
  return shelved == 0
      ? words.addingBatchNone
      : words.addingBatchAdded(shelved, shelved);
}

String _rest(ReaderStrings words, ArrivalGroup batch) => batch.shelved == 0
    ? words.addingBatchFirst
    : words.addingBatchRest(batch.shelved);

String stopLabel(ReaderStrings words, ArrivalGroup batch) =>
    batch.items.every((item) => item.stoppable || item.failed)
    ? words.addingStop
    : words.addingStopRest;

class BatchCard extends StatelessWidget {
  const BatchCard(this.desk, this.batch, {super.key});
  final AddingDesk desk;
  final ArrivalGroup batch;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final asks = batch.asking.length, refused = batch.refused.length;
    final stopped = batch.stopped.length;
    final note = [
      if (!batch.done) _rest(words, batch),
      if (stopped > 0) words.addingBatchStopped(stopped, stopped),
      if (batch.done && asks > 0) words.addingBatchQuestions(asks, asks),
      if (batch.done && refused > 0) words.addingBatchRefused(refused, refused),
      if (batch.settled) words.addingBatchReady,
    ].join('  ·  ');
    final tones = Tones.of(context),
        face = Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(
                  child: text(
                    _title(words, batch),
                    PhoneText.lead.size,
                    weight: FontWeight.w700,
                    tracking: -.5,
                  ),
                ),
                WpGlyph(
                  Icons.chevron_right,
                  size: 17,
                  color: quietOnTint(context),
                ),
              ],
            ),
            gap(2),
            text(
              note,
              PhoneText.second.size,
              color: quietOnTint(context),
              tracking: -.2,
            ),
            gap(16),
            ExcludeSemantics(
              child: BatchWall(desk, batch.items, across: 10, space: 7),
            ),
          ],
        );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: StopHold(
        stopLabel(words, batch),
        batch.stoppable ? () => desk.stop(batch.items) : null,
        ground: Color.alphaBlend(tabFill(tones), tones.canvas),
        lifted: (_) => Padding(padding: const EdgeInsets.all(16), child: face),
        child: FrontPanel(
          [words.addingBatch, _title(words, batch), note].join(', '),
          () => unawaited(
            showPage<void>(
              context,
              CollectionDock.browse(context, BatchPage(desk, batch.id)),
              location: ReaderLocation(const [
                'library',
                'adding',
              ], words.addingBatch),
            ),
          ),
          padding: const EdgeInsets.all(16),
          child: face,
        ),
      ),
    );
  }
}

class BatchWall extends StatelessWidget {
  const BatchWall(
    this.desk,
    this.items, {
    this.across = 5,
    this.space = 14,
    this.open,
    super.key,
  });
  final AddingDesk desk;
  final List<Arrival> items;
  final int across;
  final double space;
  final ValueChanged<Arrival>? open;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final wide = (box.maxWidth - space * (across - 1)) / across;
      return Wrap(
        spacing: space - .01,
        runSpacing: space,
        children: [
          for (final item in items)
            if (open case final run? when item.readable)
              Press(
                item.book!.title,
                () => run(item),
                _Spot(desk, item, wide),
                radius: 4,
                grow: false,
              )
            else
              _Spot(desk, item, wide),
        ],
      );
    },
  );
}

class _Spot extends StatelessWidget {
  const _Spot(this.desk, this.item, this.width);
  final AddingDesk desk;
  final Arrival item;
  final double width;

  @override
  Widget build(BuildContext context) {
    final height = width * 1.5, ink = Tones.of(context).ink;
    final coming =
        item.stage == ArrivalStage.sending ||
        item.stage == ArrivalStage.checking;
    final blank = Container(
      width: width,
      height: height,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(3),
        color: ink.withValues(alpha: coming ? .22 : .07),
      ),
      child: item.failed
          ? WpGlyph(
              item.problem == ArrivalProblem.protected
                  ? Icons.lock_outline
                  : Icons.article_outlined,
              size: width * .36,
              color: ink.withValues(alpha: .55),
            )
          : null,
    );
    final face = switch (item.book) {
      final book? when item.readable => SeatedCover(
        desk.session,
        coverOf(book),
        height,
        widest: width,
      ),
      _ => coming ? Shimmer(blank) : blank,
    };
    return SizedBox(
      width: width,
      height: height,
      child: Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(
            child: Align(alignment: Alignment.bottomCenter, child: face),
          ),
          if (item.asks)
            PositionedDirectional(top: -5, end: -5, child: _Asks(width * .34)),
        ],
      ),
    );
  }
}

class _Asks extends StatelessWidget {
  const _Asks(this.size);
  final double size;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context), side = size.clamp(14.0, 22.0);
    return ExcludeSemantics(
      child: MediaQuery.withNoTextScaling(
        child: Container(
          width: side,
          height: side,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: tones.ink,
            shape: BoxShape.circle,
            border: Border.all(color: tones.canvas, width: 1.5),
          ),
          child: Text(
            '?',
            style: type(
              side * .62,
              weight: FontWeight.w700,
              color: tones.canvas,
              height: 1.1,
            ),
          ),
        ),
      ),
    );
  }
}

class BatchPage extends StatelessWidget {
  const BatchPage(this.desk, this.id, {super.key});
  final AddingDesk desk;
  final String id;

  @override
  Widget build(BuildContext context) => PushedPage(
    ListenableBuilder(
      listenable: desk.queue,
      builder: (context, _) =>
          _page(context, desk.queue.group(id) ?? ArrivalGroup(id, const [])),
    ),
  );

  Widget _page(BuildContext context, ArrivalGroup batch) {
    final words = context.words, title = _title(words, batch);
    final asking = batch.asking;
    final refused = batch.refused, stopped = batch.stopped;
    return ReachTop(
      heading: GroupTop(title),
      (context, status) => ListView(
        clipBehavior: Clip.none,
        padding: EdgeInsets.only(
          top: status,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: [
          ListTitle(
            title,
            batch.done
                ? batch.shelved == 0
                      ? null
                      : words.addingBatchReady
                : _rest(words, batch),
          ),
          if (batch.offersAi > 0) ...[
            AiOfferPanel(desk, books: batch.offersAi),
            gap(30),
          ],
          if (stopped.isNotEmpty)
            ..._needs(
              words.addingBatchStopped(stopped.length, stopped.length),
              stopped,
            ),
          if (asking.isNotEmpty)
            ..._needs(
              words.addingBatchQuestions(asking.length, asking.length),
              asking,
            ),
          if (refused.isNotEmpty)
            ..._needs(
              words.addingBatchRefused(refused.length, refused.length),
              refused,
            ),
          if (batch.done && batch.shelved > 0)
            FrontHeading(words.addingBatchOnShelf),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
            child: BatchWall(
              desk,
              [
                for (final item in batch.items)
                  if (!batch.done || item.readable) item,
              ],
              across: largeText(context) ? 4 : 5,
              open: (item) => desk.details(context, item),
            ),
          ),
        ],
      ),
    );
  }

  List<Widget> _needs(String title, List<Arrival> items) => [
    FrontHeading(title),
    for (final (i, item) in items.indexed)
      _NeedRow(desk, item, () => items.sublist(i), last: i == items.length - 1),
    gap(30),
  ];
}

class _NeedRow extends StatelessWidget {
  const _NeedRow(this.desk, this.item, this.rest, {required this.last});
  final AddingDesk desk;
  final Arrival item;
  final List<Arrival> Function() rest;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final words = context.words;
    final question = item.asks ? item.question : null;
    final ask = question == null ? null : asked(words, item, question);
    final row = Padding(
      padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
      child: BesideOrBelow(
        ArrivingCover(desk.session, item, 66),
        gap: 14,
        child: Container(
          constraints: const BoxConstraints(minHeight: 86),
          decoration: BoxDecoration(
            border: last ? null : Border(bottom: hairline(context)),
          ),
          child: Row(
            spacing: 10,
            children: [
              Expanded(child: _words(context, ask)),
              if (ask != null)
                WpGlyph(Icons.chevron_right, size: 16, color: quiet(context)),
            ],
          ),
        ),
      ),
    );
    return ask == null
        ? row
        : Press(
            '${ask.ask} ${ask.clue}',
            () => unawaited(askSheet(context, desk, rest())),
            row,
            radius: 12,
            grow: false,
          );
  }

  Widget _words(BuildContext context, Asked? ask) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 10),
    child: Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          ask?.ask ?? item.name,
          PhoneText.body.size,
          lines: 2,
          tracking: -.35,
          height: 1.2,
        ),
        gap(2),
        text(
          ask?.clue ??
              said(context, item, desk.queue.limits)?.whole ??
              item.file,
          PhoneText.second.size,
          color: quiet(context),
          tracking: -.2,
        ),
        if (ask == null) ArrivalActions(desk, item),
      ],
    ),
  );
}
