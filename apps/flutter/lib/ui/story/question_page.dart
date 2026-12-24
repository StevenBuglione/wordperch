import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../../domain/story_question.dart';
import '../haptics.dart';
import '../motion.dart';
import '../typography.dart';
import 'balanced.dart';
import 'bits.dart';
import 'look.dart';
import 'question_explain.dart';
import 'question_order.dart';
import 'question_pairs.dart';
import 'question_pick.dart';
import 'question_place.dart';
import 'recap_page.dart';

typedef Given = List<String>;

abstract class QuestionBody extends StatelessWidget {
  const QuestionBody(this.at, {super.key});
  final QuestionPageState at;

  StoryQuestion get q => at.widget.question;
  Given get given => at.given;
  bool get settled => at.settled;
}

class QuestionPage extends StatefulWidget {
  const QuestionPage({
    required this.book,
    required this.people,
    required this.question,
    required this.number,
    required this.total,
    required this.answered,
    required this.next,
    required this.doors,
    this.given = const [],
    this.settled = false,
    super.key,
  });
  final StoryBook book;
  final List<StoryPerson> people;
  final StoryQuestion question;
  final int number, total;
  final void Function(Given given, {required bool right}) answered;
  final VoidCallback next;
  final StoryDoors doors;
  final Given given;
  final bool settled;

  @override
  State<QuestionPage> createState() => QuestionPageState();
}

class QuestionPageState extends State<QuestionPage> {
  late Given given = _start();
  late bool settled = widget.settled;

  Given _start() => widget.given.isNotEmpty
      ? [...widget.given]
      : switch (widget.question.kind) {
          QuestionKind.order => [for (final c in widget.question.choices) c.id],
          QuestionKind.pairs => [for (final _ in widget.question.choices) ''],
          _ => [],
        };

  bool get right => widget.question.kind == QuestionKind.place
      ? placedAt == widget.question.chapter
      : widget.question.right(given);
  int? get placedAt => given.isEmpty ? null : int.tryParse(given.first);

  bool get ready => switch (widget.question.kind) {
    QuestionKind.order => true,
    QuestionKind.pairs => given.every((id) => id.isNotEmpty),
    _ => given.isNotEmpty,
  };
  bool get instant =>
      widget.question.kind == QuestionKind.voice ||
      widget.question.kind == QuestionKind.gap;

  @override
  void didUpdateWidget(QuestionPage oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.question.id != widget.question.id) {
      given = _start();
      settled = widget.settled;
    }
  }

  void put(Given next) {
    if (settled) return;
    setState(() => given = next);
    if (instant || widget.question.kind == QuestionKind.explain) settle();
  }

  void settle() {
    if (settled || !ready) return;
    setState(() => settled = true);
    right ? Haptics.success() : Haptics.press();
    widget.answered(given, right: right);
  }

  Widget get body => switch (widget.question.kind) {
    QuestionKind.order => OrderBody(this),
    QuestionKind.voice => VoiceBody(this),
    QuestionKind.gap => GapBody(this),
    QuestionKind.place => PlaceBody(this),
    QuestionKind.pairs => PairsBody(this),
    QuestionKind.explain => ExplainBody(this),
  };

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), safe = MediaQuery.paddingOf(context);
    final waiting = widget.question.kind == QuestionKind.explain && !settled;
    return StoryGround(
      lean: widget.number / (widget.total + 1),
      child: Stack(
        children: [
          SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              24,
              safe.top + 74,
              24,
              safe.bottom + 90,
            ),
            child: AnimatedSwitcher(
              duration: motion(context, 320),
              switchInCurve: curve,
              child: Column(
                key: ValueKey(widget.question.id),
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Semantics(
                    header: true,
                    child: Balanced(
                      widget.question.prompt,
                      type(
                        26,
                        weight: FontWeight.w700,
                        color: look.ink,
                        height: 1.16,
                        tracking: -.7,
                        optical: true,
                      ),
                    ),
                  ),
                  const SizedBox(height: 22),
                  body,
                  Grow(
                    420,
                    child: settled
                        ? _Feedback(this)
                        : const SizedBox(width: double.infinity),
                  ),
                ],
              ),
            ),
          ),
          Positioned(
            top: safe.top + 8,
            left: 20,
            right: 20,
            child: Row(
              children: [
                StoryRound(Icons.close, look.words.close, widget.doors.close),
                Expanded(child: _Steps(widget.number, widget.total)),
                const SizedBox(width: 44),
              ],
            ),
          ),
          if (settled || (!waiting && !instant && ready))
            Positioned(
              left: 20,
              right: 20,
              bottom: safe.bottom + 6,
              child: StoryPill(
                settled
                    ? widget.number == widget.total
                          ? look.words.done
                          : look.words.next
                    : look.words.check,
                settled ? widget.next : settle,
              ),
            ),
        ],
      ),
    );
  }
}

class _Steps extends StatelessWidget {
  const _Steps(this.number, this.total);
  final int number, total;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Semantics(
      label: look.words.of(number, total),
      child: Row(
        mainAxisAlignment: MainAxisAlignment.center,
        spacing: 7,
        children: [
          for (var i = 1; i <= total; i++)
            AnimatedContainer(
              duration: motion(context, 260),
              curve: curve,
              width: i == number ? 22 : 7,
              height: 7,
              decoration: BoxDecoration(
                color: i <= number ? look.ink : look.faint,
                borderRadius: BorderRadius.circular(4),
              ),
            ),
        ],
      ),
    );
  }
}

class _Feedback extends StatelessWidget {
  const _Feedback(this.at);
  final QuestionPageState at;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), q = at.widget.question;
    final right = at.right, color = right ? look.yes : look.no;
    final explain = q.kind == QuestionKind.explain;
    return Padding(
      padding: const EdgeInsets.only(top: 18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!explain)
            Semantics(
              liveRegion: true,
              child: Text.rich(
                TextSpan(
                  children: [
                    TextSpan(
                      text: '${right ? look.words.yes : look.words.no}. ',
                      style: type(
                        17,
                        weight: FontWeight.w700,
                        color: color,
                        height: 1.38,
                        tracking: -.25,
                      ),
                    ),
                    TextSpan(
                      text: q.note,
                      style: type(
                        17,
                        color: look.told,
                        height: 1.38,
                        tracking: -.25,
                      ),
                    ),
                  ],
                ),
              ),
            ),
          const SizedBox(height: 14),
          StoryPassage(
            passage: q.passage,
            lit: q.lit,
            chapter: q.chapter,
            open: () => at.widget.doors.passage(q.chapter, q.at),
          ),
        ],
      ),
    );
  }
}
