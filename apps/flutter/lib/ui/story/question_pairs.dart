import 'package:material_ui/material_ui.dart';

import '../haptics.dart';
import '../motion.dart';
import '../press.dart';
import '../typography.dart';
import 'bits.dart';
import 'look.dart';
import 'question_page.dart';

class PairsBody extends QuestionBody {
  const PairsBody(super.at, {super.key});

  @override
  Widget build(BuildContext context) => _Pairs(this);
}

class _Pairs extends StatefulWidget {
  const _Pairs(this.body);
  final PairsBody body;

  @override
  State<_Pairs> createState() => _PairsState();
}

class _PairsState extends State<_Pairs> {
  int slot = 0;
  PairsBody get body => widget.body;

  void _choose(String id) {
    if (body.settled) return;
    final next = [...body.given];
    final before = next.indexOf(id);
    if (before >= 0) next[before] = '';
    next[slot] = id;
    Haptics.press();
    body.at.put(next);
    final empty = next.indexOf('');
    setState(() => slot = empty < 0 ? slot : empty);
  }

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), q = body.q;
    final left = [
      for (final c in q.others)
        if (!body.given.contains(c.id)) c,
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: 10,
      children: [
        for (final (i, c) in q.choices.indexed) _pair(look, i, c.id, c.text),
        Grow(
          260,
          child: body.settled || left.isEmpty
              ? const SizedBox(width: double.infinity)
              : Padding(
                  padding: const EdgeInsets.only(top: 10),
                  child: Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: [
                      for (final c in left)
                        Press(
                          c.text,
                          () => _choose(c.id),
                          Container(
                            padding: const EdgeInsets.symmetric(
                              horizontal: 16,
                              vertical: 12,
                            ),
                            decoration: BoxDecoration(
                              color: look.button,
                              borderRadius: BorderRadius.circular(24),
                            ),
                            child: Text(
                              c.text,
                              style: type(
                                15,
                                weight: FontWeight.w600,
                                color: look.onButton,
                                tracking: -.2,
                                height: 1.2,
                              ),
                            ),
                          ),
                        ),
                    ],
                  ),
                ),
        ),
      ],
    );
  }

  Widget _pair(StoryLook look, int i, String id, String words) {
    final q = body.q, given = body.given[i], settled = body.settled;
    final right = settled && given == q.answer[i];
    final shown = settled ? q.answer[i] : given;
    final person = body.at.widget.people.where((p) => p.id == id).firstOrNull;
    final open = !settled && slot == i;
    return Press(
      [words, q.choice(shown)?.text ?? ''].join(', '),
      () {
        if (!settled) setState(() => slot = i);
      },
      radius: 20,
      AnimatedContainer(
        duration: motion(context, 220),
        constraints: const BoxConstraints(minHeight: 72),
        padding: const EdgeInsets.fromLTRB(14, 12, 14, 12),
        decoration: BoxDecoration(
          color: look.raised,
          borderRadius: BorderRadius.circular(20),
          border: Border.all(
            color: open ? look.ink.withValues(alpha: .7) : Colors.transparent,
            width: 1.5,
          ),
        ),
        child: Row(
          spacing: 12,
          children: [
            if (person != null) StoryFace(person, size: 44),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 3,
                children: [
                  Text(
                    words,
                    style: type(
                      16,
                      weight: FontWeight.w600,
                      color: look.ink,
                      height: 1.22,
                      tracking: -.25,
                    ),
                  ),
                  if (shown.isEmpty)
                    Container(
                      width: 132,
                      height: 18,
                      margin: const EdgeInsets.only(top: 3),
                      decoration: BoxDecoration(
                        color: look.faint.withValues(alpha: open ? .3 : .16),
                        borderRadius: BorderRadius.circular(9),
                      ),
                    )
                  else
                    Text(
                      q.choice(shown)?.text ?? '',
                      style: type(
                        16,
                        color: look.told,
                        height: 1.25,
                        tracking: -.2,
                      ),
                    ),
                  if (settled && !right)
                    Text(
                      look.words.chose(q.choice(given)?.text ?? ''),
                      style: type(
                        14,
                        color: look.no,
                        height: 1.25,
                        tracking: -.1,
                      ),
                    ),
                ],
              ),
            ),
            if (settled) StoryTick(right: right),
          ],
        ),
      ),
    );
  }
}
