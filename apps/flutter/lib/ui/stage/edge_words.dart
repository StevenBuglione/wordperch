import 'package:material_ui/material_ui.dart';

import '../../domain/edge_layout.dart';
import 'edge_painter.dart';
import 'look.dart';

class EdgeHeading extends StatelessWidget {
  const EdgeHeading({
    required this.layout,
    required this.people,
    this.title,
    super.key,
  });
  final EdgeLayout layout;
  final List<EdgePerson> people;
  final String? title;

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final look = scope.look;
    final still = scope.still;
    final read = layout.chapters.length;
    final detail = switch (people) {
      [] => scope.copy.read(read),
      [final one] => switch (layout.chaptersOf(one).length) {
        0 => scope.copy.barely,
        final all when all == read => scope.copy.always,
        final some => scope.copy.some(some, read),
      },
      [final a, final b, ...] => switch (layout.together(a, b).length) {
        0 => scope.copy.never,
        final shared => scope.copy.together(shared),
      },
    };
    Widget name(EdgePerson person, Color color, {bool end = false}) =>
        Semantics(
          button: true,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () =>
                scope.touch(person.id, null, scope.copy.tellMe(person.name)),
            child: Opacity(
              opacity: scope.carried == person.id ? 0 : 1,
              child: AnchorText(
                person.id,
                person.name,
                look.title(color),
                end: end,
              ),
            ),
          ),
        );
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
      child: AnimatedSwitcher(
        duration: still ? Duration.zero : StageLook.arriving,
        switchInCurve: const Interval(.35, 1, curve: Curves.easeOut),
        switchOutCurve: const Interval(.5, 1),
        layoutBuilder: (current, previous) => Stack(
          alignment: Alignment.topLeft,
          children: [...previous, ?current],
        ),
        child: Column(
          key: ValueKey(people.map((p) => p.id).join('+')),
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: 5,
          children: [
            if (people.isEmpty)
              Text(title ?? '', maxLines: 1, style: look.title())
            else
              Row(
                children: [
                  Expanded(child: name(people.first, look.first)),
                  if (people.length > 1)
                    Expanded(child: name(people[1], look.second, end: true)),
                ],
              ),
            Text(
              detail,
              textAlign: people.length > 1 ? TextAlign.center : null,
              style: look.detail(),
            ),
          ],
        ),
      ),
    );
  }
}

class EdgeQuote extends StatelessWidget {
  const EdgeQuote(this.moment, this.geometry, this.open, {super.key});
  final EdgeMoment moment;
  final EdgeGeometry geometry;
  final double open;

  @override
  Widget build(BuildContext context) {
    final look = StageScope.of(context).look;
    final shown = ((open - .35) / .65).clamp(0.0, 1.0);
    return Positioned(
      top: geometry.gapTop,
      left: StageLook.margin + EdgeGeometry.inset,
      right: StageLook.margin,
      height: geometry.parted * open,
      child: ClipRect(
        child: OverflowBox(
          minHeight: geometry.parted,
          maxHeight: geometry.parted,
          child: Opacity(
            opacity: shown,
            child: Align(
              alignment: Alignment.centerLeft,
              child: FittedBox(
                fit: BoxFit.scaleDown,
                alignment: Alignment.centerLeft,
                child: SizedBox(
                  width:
                      geometry.size.width -
                      StageLook.margin * 2 -
                      EdgeGeometry.inset,
                  child: Text('“${moment.quote}”', style: look.spoken(26)),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class EdgeLens extends StatelessWidget {
  const EdgeLens(this.layout, this.slice, this.geometry, {super.key});
  final EdgeLayout layout;
  final int slice;
  final EdgeGeometry geometry;

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final look = scope.look;
    final number = layout.slices[slice].chapter;
    final chapter = layout.chapters.firstWhere((c) => c.number == number);
    return Positioned(
      top: geometry.gapTop,
      left: StageLook.margin + EdgeGeometry.inset,
      right: StageLook.margin,
      height: EdgeGeometry.lensed,
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            chapter.title.isEmpty ? scope.copy.chapter(number) : chapter.title,
            maxLines: 1,
            overflow: TextOverflow.ellipsis,
            style: look.name(),
          ),
          if (chapter.title.isNotEmpty)
            Text(scope.copy.chapter(number), style: look.small()),
        ],
      ),
    );
  }
}

class AnchorText extends StatelessWidget {
  const AnchorText(
    this.thing,
    this.words,
    this.style, {
    this.end = false,
    super.key,
  });
  final String thing, words;
  final TextStyle style;
  final bool end;

  @override
  Widget build(BuildContext context) {
    final anchors = StageScope.of(context).anchors;
    return LayoutBuilder(
      builder: (context, box) {
        WidgetsBinding.instance.addPostFrameCallback((_) {
          if (!context.mounted) return;
          final own = context.findRenderObject();
          final stage = context
              .findAncestorStateOfType<StageAreaState>()
              ?.context
              .findRenderObject();
          if (own is! RenderBox || stage is! RenderBox || !own.hasSize) return;
          final painter = TextPainter(
            text: TextSpan(text: words, style: style),
            textDirection: TextDirection.ltr,
            textScaler: MediaQuery.textScalerOf(context),
          )..layout(maxWidth: box.maxWidth);
          final at = own.localToGlobal(Offset.zero, ancestor: stage);
          anchors.put(thing, (
            box:
                at.translate(end ? own.size.width - painter.width : 0, 0) &
                painter.size,
            text: words,
            style: style,
            wide: box.maxWidth,
          ));
          painter.dispose();
        });
        return Text(
          words,
          textAlign: end ? TextAlign.end : TextAlign.start,
          style: style,
        );
      },
    );
  }
}

class StageArea extends StatefulWidget {
  const StageArea(this.child, {super.key});
  final Widget child;

  @override
  State<StageArea> createState() => StageAreaState();
}

class StageAreaState extends State<StageArea> {
  @override
  Widget build(BuildContext context) => widget.child;
}

class KeptLine extends StatelessWidget {
  const KeptLine(this.words, {super.key});
  final String words;

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
      child: Opacity(
        opacity: scope.carried == 'quote' ? 0 : 1,
        child: AnchorText('quote', words, scope.look.kept()),
      ),
    );
  }
}
