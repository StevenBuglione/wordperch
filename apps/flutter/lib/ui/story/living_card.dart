import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../../domain/story_question.dart';
import '../typography.dart';
import 'bits.dart';
import 'look.dart';
import 'rise.dart';
import 'thread.dart';

class LivingCard extends StatefulWidget {
  const LivingCard({
    required this.book,
    required this.moments,
    required this.people,
    required this.words,
    required this.open,
    this.ask,
    super.key,
  });
  final StoryBook book;
  final List<StoryMoment> moments;
  final List<StoryPerson> people;
  final String words;
  final StoryQuestion? ask;
  final ValueChanged<int?> open;

  @override
  State<LivingCard> createState() => _LivingCardState();
}

class _LivingCardState extends State<LivingCard> {
  int? at;

  String get small {
    final words = StoryLook.of(context).words;
    final now = at;
    if (widget.ask case final ask?) return words.askFrom(ask.chapter);
    if (now == null) return words.stopped(widget.book.place, widget.book.away);
    return words.chapter(widget.moments[now].chapter);
  }

  String get line {
    final now = at == null ? null : widget.moments[at!];
    if (widget.ask case final ask?) {
      return [
        ask.prompt,
        if (ask.kind == QuestionKind.voice) quoted(ask.line),
      ].join(' ');
    }
    if (now != null) return now.told ? now.title : quoted(now.line);
    if (widget.words.isNotEmpty) return widget.words;
    return quoted(widget.book.lastLine);
  }

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final large = MediaQuery.textScalerOf(context).scale(20) > 26;
    final faces = widget.ask != null
        ? <StoryPerson>[]
        : [
            for (final person in widget.people)
              if (person.kind == StoryKind.person) person,
          ].take(3).toList();
    return Semantics(
      button: true,
      container: true,
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTap: () => widget.open(at),
        child: Padding(
          padding: const EdgeInsets.fromLTRB(20, 18, 20, 10),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Text(
                small,
                maxLines: large ? null : 1,
                overflow: large ? null : TextOverflow.ellipsis,
                style: type(
                  13,
                  weight: FontWeight.w500,
                  color: look.quiet,
                  tracking: -.05,
                ),
              ),
              const SizedBox(height: 7),
              ConstrainedBox(
                constraints: BoxConstraints(minHeight: large ? 0 : 76),
                child: Arrive(
                  child: Text(
                    line,
                    key: ValueKey(line),
                    maxLines: large ? null : 3,
                    overflow: large ? null : TextOverflow.ellipsis,
                    style: type(
                      20,
                      book: true,
                      optical: true,
                      weight: FontWeight.w500,
                      color: look.ink,
                      height: 1.25,
                      tracking: -.2,
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 4),
              Row(
                spacing: 16,
                children: [
                  Expanded(
                    child: ThreadHero(
                      child: StoryThread(
                        book: widget.book,
                        dots: momentDots(
                          widget.ask == null ? widget.moments : const [],
                        ),
                        at: at,
                        choose: widget.ask != null
                            ? null
                            : (i) => setState(() => at = i),
                      ),
                    ),
                  ),
                  if (faces.length > 1 && widget.people.first == faces.first)
                    FaceStack(faces, ring: look.card),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}

List<ThreadDot> momentDots(List<StoryMoment> moments) => [
  for (final m in moments)
    (
      chapter: m.chapter,
      at: m.at,
      kind: DotKind.moment,
      label: m.told ? m.title : m.line,
    ),
];

class FaceStack extends StatelessWidget {
  const FaceStack(this.people, {this.ring, this.size = 30, super.key});
  final List<StoryPerson> people;
  final Color? ring;
  final double size;

  @override
  Widget build(BuildContext context) => Grow(
    260,
    child: SizedBox(
      width: size + (people.length - 1) * size * .7,
      height: size,
      child: Stack(
        children: [
          for (final (i, person) in people.indexed.toList().reversed)
            Positioned(
              left: i * size * .7,
              child: StoryFace(person, size: size, ring: ring),
            ),
        ],
      ),
    ),
  );
}
