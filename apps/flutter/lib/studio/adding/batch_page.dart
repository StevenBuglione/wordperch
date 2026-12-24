import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../reader/page_top.dart';
import '../../reader/phone_chrome.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/shimmer.dart';
import '../../ui/wp_glyph.dart';
import '../front/group_parts.dart';
import '../front/jackets.dart';
import '../front/pieces.dart';
import 'arrival.dart';
import 'arrival_card.dart';
import 'batch.dart';
import 'question_card.dart';

String questions(int count) =>
    count == 1 ? '1 has a question' : '$count have a question';

class BatchWall extends StatelessWidget {
  const BatchWall(this.batch, {this.across = 5, this.space = 14, super.key});
  final Batch batch;
  final int across;
  final double space;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final wide = (box.maxWidth - space * (across - 1)) / across;
      return Wrap(
        spacing: space - .01,
        runSpacing: space,
        children: [for (final item in batch.items) _Spot(item, wide)],
      );
    },
  );
}

class _Spot extends StatelessWidget {
  const _Spot(this.item, this.width);
  final BatchItem item;
  final double width;

  @override
  Widget build(BuildContext context) {
    final height = width * 1.5;
    final ink = Tones.of(context).ink;
    final blank = Container(
      width: width,
      height: height,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(3),
        color: ink.withValues(alpha: item.slot == Slot.coming ? .22 : .07),
      ),
      child: item.slot == Slot.refused
          ? WpGlyph(
              Icons.lock_outline,
              size: width * .36,
              color: ink.withValues(alpha: .55),
            )
          : null,
    );
    final book = item.book;
    final face = switch (item.slot) {
      Slot.coming => Shimmer(blank),
      Slot.waiting || Slot.refused => blank,
      _ => SeatedCover(book!, height, widest: width),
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
          if (item.slot == Slot.asks)
            Positioned(top: -5, right: -5, child: _Asks(width * .34)),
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
    final tones = Tones.of(context);
    final side = size.clamp(14.0, 22.0);
    return MediaQuery.withNoTextScaling(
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
    );
  }
}

class BatchCard extends StatelessWidget {
  const BatchCard(this.batch, {this.open, super.key});
  final Batch batch;
  final VoidCallback? open;

  @override
  Widget build(BuildContext context) {
    final all = batch.items.length, asks = batch.asking.length;
    return Press(
      'Books you’re adding',
      open ?? () {},
      Container(
        margin: const EdgeInsets.symmetric(horizontal: pageEdge),
        padding: const EdgeInsets.all(16),
        decoration: BoxDecoration(
          color: tabFill(Tones.of(context)),
          borderRadius: BorderRadius.circular(24),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Expanded(
                  child: text(
                    batch.done
                        ? '${batch.shelved} books added'
                        : 'Adding $all books',
                    20,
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
              batch.done
                  ? [
                      if (asks > 0) questions(asks),
                      if (batch.refused.isNotEmpty)
                        '${batch.refused.length} couldn’t be added',
                    ].join('  ·  ')
                  : '${batch.shelved} on your shelf. You can leave.',
              15,
              color: quietOnTint(context),
              tracking: -.2,
            ),
            gap(16),
            BatchWall(batch, across: 10, space: 7),
          ],
        ),
      ),
      radius: 24,
      grow: false,
    );
  }
}

class BatchPage extends StatelessWidget {
  const BatchPage(this.batch, {this.scroll, super.key});
  final Batch batch;
  final ScrollController? scroll;

  @override
  Widget build(BuildContext context) {
    final asking = batch.asking, refused = batch.refused;
    final title = batch.done
        ? '${batch.shelved} books added'
        : 'Adding ${batch.items.length} books';
    return ReachTop(
      heading: GroupTop(title),
      (context, status) => ListView(
        controller: scroll,
        clipBehavior: Clip.none,
        padding: EdgeInsets.only(
          top: status,
          bottom: PhoneChrome.clearanceOf(context) + 24,
        ),
        children: [
          ListTitle(
            title,
            batch.done
                ? 'All of them can be read now.'
                : '${batch.shelved} on your shelf. The rest go on if you leave.',
          ),
          if (asking.isNotEmpty) ...[
            Heading(questions(asking.length)),
            for (final (i, one) in asking.indexed)
              NeedRow(one, last: i == asking.length - 1),
            gap(30),
          ],
          if (refused.isNotEmpty) ...[
            Heading(
              refused.length == 1
                  ? '1 couldn’t be added'
                  : '${refused.length} couldn’t be added',
            ),
            for (final one in refused) NeedRow(one, last: true),
            gap(30),
          ],
          if (batch.done) const Heading('On your shelf'),
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: pageEdge),
            child: BatchWall(batch),
          ),
        ],
      ),
    );
  }
}

class NeedRow extends StatelessWidget {
  const NeedRow(this.arrival, {this.last = false, super.key});
  final Arrival arrival;
  final bool last;

  @override
  Widget build(BuildContext context) {
    final question = arrival.question;
    final row = Padding(
      padding: const EdgeInsets.symmetric(horizontal: pageEdge),
      child: Row(
        children: [
          ArrivingCover(arrival, 66),
          gap(14),
          Expanded(
            child: Container(
              constraints: const BoxConstraints(minHeight: 86),
              decoration: BoxDecoration(
                border: last
                    ? null
                    : Border(
                        bottom: BorderSide(
                          width: .5,
                          color: Tones.of(context).ink.withValues(alpha: .16),
                        ),
                      ),
              ),
              child: Row(
                spacing: 10,
                children: [
                  Expanded(child: _words(context)),
                  if (question != null)
                    WpGlyph(
                      Icons.chevron_right,
                      size: 16,
                      color: quiet(context),
                    ),
                ],
              ),
            ),
          ),
        ],
      ),
    );
    return question == null
        ? row
        : Press(
            question.ask,
            () => askSheet(context, [arrival]),
            row,
            radius: 12,
            grow: false,
          );
  }

  Widget _words(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(vertical: 10),
    child: Column(
      mainAxisAlignment: MainAxisAlignment.center,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          arrival.question?.ask ?? arrival.file,
          17,
          lines: 2,
          tracking: -.35,
          height: 1.2,
        ),
        gap(2),
        text(
          arrival.question?.clue ?? arrival.told!.whole,
          15,
          color: quiet(context),
          tracking: -.2,
        ),
      ],
    ),
  );
}

Future<void> askSheet(BuildContext context, List<Arrival> all) =>
    showReaderSheet<void>(
      context: context,
      rounded: true,
      backgroundColor: Tones.of(context).raised,
      builder: (_) => QuestionSheet(all),
    );

class QuestionSheet extends StatefulWidget {
  const QuestionSheet(this.all, {super.key});
  final List<Arrival> all;

  @override
  State<QuestionSheet> createState() => _QuestionSheetState();
}

class _QuestionSheetState extends State<QuestionSheet> {
  int at = 0;

  void _answer(Choice? _) {
    if (at + 1 == widget.all.length) {
      Navigator.pop(context);
    } else {
      setState(() => at++);
    }
  }

  @override
  Widget build(BuildContext context) {
    final one = widget.all[at];
    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        const SheetGrip(),
        if (widget.all.length > 1) ...[
          gap(10),
          text(
            '${at + 1} of ${widget.all.length}',
            13,
            color: quiet(context),
            weight: FontWeight.w500,
          ),
        ],
        Flexible(
          child: SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              24,
              16,
              24,
              24 + MediaQuery.viewPaddingOf(context).bottom,
            ),
            child: AnimatedSwitcher(
              duration: motion(context, 260),
              child: QuestionBody(
                one,
                one.question!,
                answer: _answer,
                key: ObjectKey(one),
              ),
            ),
          ),
        ),
      ],
    );
  }
}
