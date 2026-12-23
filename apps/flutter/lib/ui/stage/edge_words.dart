import 'package:material_ui/material_ui.dart';

import '../../domain/edge_layout.dart';
import 'look.dart';
import 'passage.dart';

class EdgeHeading extends StatelessWidget {
  const EdgeHeading({
    required this.layout,
    required this.people,
    this.title,
    this.chapter,
    super.key,
  });
  final EdgeLayout layout;
  final List<EdgePerson> people;
  final String? title, chapter;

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
      [final a, final b, ...] => switch (layout.meeting(a, b)) {
        (Meeting.unknown, _) => '',
        (Meeting.never, _) => scope.copy.never,
        (Meeting.chapters, final shared) => scope.copy.both(shared),
        (Meeting.pages, final shared) => scope.copy.together(shared),
      },
    };
    Widget name(EdgePerson person, Color color, {bool end = false}) =>
        Semantics(
          button: scope.asks,
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: !scope.asks
                ? null
                : () => scope.touch(
                    person.id,
                    null,
                    scope.copy.tellMe(person.name),
                  ),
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
            AnimatedSwitcher(
              duration: still ? Duration.zero : StageLook.arriving,
              switchInCurve: const Interval(.4, 1),
              switchOutCurve: const Interval(.6, 1),
              layoutBuilder: (current, previous) => Stack(
                alignment: Alignment.topLeft,
                children: [...previous, ?current],
              ),
              child: SizedBox(
                key: ValueKey(chapter ?? detail),
                width: double.infinity,
                child: Text(chapter ?? detail, style: look.detail()),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

typedef EdgeSaying = ({String words, bool quoted});

typedef EdgeSet = ({String words, double size, double wide, double tall});

EdgeSet setSaying(
  EdgeSaying saying,
  Size room,
  StageLook look,
  TextScaler scaler,
) {
  final words = saying.quoted ? '“${saying.words}”' : saying.words;
  double tall(double size, double wide) {
    final painter = TextPainter(
      text: TextSpan(text: words, style: look.spoken(size)),
      textDirection: TextDirection.ltr,
      textScaler: scaler,
    )..layout(maxWidth: wide);
    final height = painter.height;
    painter.dispose();
    return height;
  }

  final size = fitted(
    quoteSize(words.length),
    room.height,
    (size) => tall(size, room.width),
  );
  final wide = balanced(room.width, (wide) => tall(size, wide));
  return (words: words, size: size, wide: wide, tall: tall(size, wide));
}

class EdgeSlot extends StatelessWidget {
  const EdgeSlot(this.set, {super.key});
  final EdgeSet? set;

  @override
  Widget build(BuildContext context) {
    final scope = StageScope.of(context);
    final set = this.set;
    return AnimatedSwitcher(
      duration: scope.still ? Duration.zero : StageLook.moving,
      switchInCurve: const Interval(.42, 1, curve: Curves.easeOut),
      switchOutCurve: const Interval(.62, 1),
      layoutBuilder: (current, previous) => Stack(
        alignment: Alignment.topLeft,
        children: [...previous, ?current],
      ),
      child: Padding(
        key: ValueKey(set?.words),
        padding: const EdgeInsets.symmetric(horizontal: StageLook.margin),
        child: SizedBox(
          width: set == null ? 0 : set.wide + 1,
          child: set == null
              ? null
              : Text(set.words, style: scope.look.spoken(set.size)),
        ),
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
        child: LayoutBuilder(
          builder: (context, box) {
            final style = scope.look.kept();
            final painter = TextPainter(
              text: TextSpan(text: words, style: style),
              textDirection: TextDirection.ltr,
              textScaler: MediaQuery.textScalerOf(context),
            );
            final wide = balanced(box.maxWidth, (wide) {
              painter.layout(maxWidth: wide);
              return painter.height;
            });
            painter.dispose();
            return Align(
              alignment: AlignmentDirectional.centerStart,
              child: SizedBox(
                width: wide + 1,
                child: AnchorText('quote', words, style),
              ),
            );
          },
        ),
      ),
    );
  }
}
