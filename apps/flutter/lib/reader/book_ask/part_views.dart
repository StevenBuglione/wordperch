import 'package:flutter/material.dart';
import '../../data/answer_pins.dart';
import '../../domain/answer_part.dart';
import '../../kit.dart';
import '../components.dart';
import '../i18n/language.dart';
import 'part_content.dart';
import 'part_refine.dart';

class PinnedViews extends StatelessWidget {
  const PinnedViews(this.pins, this.pin, {super.key});
  final AnswerPins pins;
  final ValueChanged<AnswerPart> pin;
  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final count = box.maxWidth >= 1100
          ? 3
          : box.maxWidth >= 700
          ? 2
          : 1;
      return Wrap(
        spacing: 12,
        runSpacing: 12,
        children: [
          for (final p in pins.parts)
            SizedBox(
              key: ValueKey((p.id, p.caption)),
              width: (box.maxWidth - 12 * (count - 1)) / count,
              child: _PartCard(p, pins.pinned(p), pin),
            ),
        ],
      );
    },
  );
}

/// Duplicates are independent widgets and live only until this answer closes.
class AnswerViews extends StatefulWidget {
  const AnswerViews(this.parts, this.pins, this.pin, this.ask, {super.key});
  final List<AnswerPart> parts;
  final AnswerPins? pins;
  final ValueChanged<AnswerPart> pin;
  final ValueChanged<String> ask;
  @override
  State<AnswerViews> createState() => _AnswerViewsState();
}

class _AnswerViewsState extends State<AnswerViews> {
  int key = 0;
  List<(int, AnswerPart)> load() => [for (final p in widget.parts) (key++, p)];
  late List<(int, AnswerPart)> views = load();
  @override
  Widget build(BuildContext context) {
    if (views.isEmpty) {
      return action(
        context.words.studyRestoreViews,
        Icons.restore,
        () => setState(() => views = load()),
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 16,
      children: [
        for (final (i, (id, part)) in views.indexed)
          _PartCard(
            part,
            widget.pins?.pinned(part),
            widget.pin,
            key: ValueKey(id),
            ask: widget.ask,
            duplicate: () => setState(() => views.insert(i + 1, (key++, part))),
            remove: () => setState(() => views.removeAt(i)),
          ),
      ],
    );
  }
}

class _PartCard extends StatefulWidget {
  const _PartCard(
    this.part,
    this.pinned,
    this.pin, {
    this.ask,
    this.duplicate,
    this.remove,
    super.key,
  });
  final AnswerPart part;
  final bool? pinned;
  final ValueChanged<AnswerPart> pin;
  final ValueChanged<String>? ask;
  final VoidCallback? duplicate, remove;
  @override
  State<_PartCard> createState() => _PartCardState();
}

class _PartCardState extends State<_PartCard> {
  bool refine = false, more = false;
  @override
  Widget build(BuildContext context) {
    final p = widget.part;
    final w = context.words;
    final tv = displayOf(context).couch;
    final tone = Tones.of(context);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: tone.raised,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: tone.resolve(muted).withValues(alpha: .18)),
      ),
      child: Padding(
        padding: EdgeInsets.all(tv ? 30 : 18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: tv ? 18 : 12,
          children: [
            Row(
              children: [
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: text(p.title, tv ? 32 : 20, bold: true),
                      ),
                      if (p.caption case final caption?)
                        text(caption, tv ? 18 : 13, color: muted),
                    ],
                  ),
                ),
                if (!tv && widget.pinned != null)
                  circle(
                    widget.pinned! ? w.studyUnpinView : w.studyPinView,
                    widget.pinned!
                        ? Icons.bookmark
                        : Icons.bookmark_add_outlined,
                    () => widget.pin(p),
                    flat: true,
                  ),
              ],
            ),
            PartContent(p),
            if (!tv && widget.ask != null) ...[
              if (refine)
                PartRefine(p, (how) {
                  setState(() => refine = false);
                  widget.ask!('${p.title} $how');
                }),
              Row(
                children: [
                  Expanded(
                    child: Align(
                      alignment: AlignmentDirectional.centerStart,
                      child: action(
                        refine ? w.commonCancel : w.studyRefine,
                        refine ? Icons.close : Icons.auto_awesome_outlined,
                        () => setState(() {
                          refine = !refine;
                          more = false;
                        }),
                      ),
                    ),
                  ),
                  circle(
                    w.studyViewOptions,
                    Icons.more_horiz,
                    () => setState(() {
                      more = !more;
                      refine = false;
                    }),
                    flat: true,
                  ),
                ],
              ),
              if (more)
                Wrap(
                  spacing: 8,
                  children: [
                    TextButton(
                      onPressed: () {
                        setState(() => more = false);
                        widget.duplicate?.call();
                      },
                      child: Text(w.studyDuplicate),
                    ),
                    TextButton(
                      onPressed: widget.remove,
                      child: Text(w.commonRemove),
                    ),
                  ],
                ),
            ],
          ],
        ),
      ),
    );
  }
}
