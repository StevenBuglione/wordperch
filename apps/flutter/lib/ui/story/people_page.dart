import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../domain/story_book.dart';
import '../../domain/story_words.dart';
import '../motion.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'bits.dart';
import 'look.dart';
import 'recap_page.dart';
import 'thread.dart';

class PeoplePage extends StatelessWidget {
  const PeoplePage({
    required this.book,
    required this.people,
    required this.bonds,
    required this.focus,
    required this.choose,
    required this.doors,
    super.key,
  });
  final StoryBook book;
  final List<StoryPerson> people;
  final List<StoryBond> bonds;
  final String focus;
  final ValueChanged<String> choose;
  final StoryDoors doors;

  StoryPerson get now =>
      people.firstWhere((p) => p.id == focus, orElse: () => people.first);

  List<(StoryPerson, String)> get around => [
    for (final bond in bonds)
      if (bond.from == now.id || bond.to == now.id)
        ...people
            .where((p) => p.id == (bond.from == now.id ? bond.to : bond.from))
            .map((p) => (p, bond.from == now.id ? bond.there : bond.back)),
  ].take(6).toList();

  @override
  Widget build(BuildContext context) {
    if (people.isEmpty) return const SizedBox.shrink();
    final look = StoryLook.of(context), safe = MediaQuery.paddingOf(context);
    final large = MediaQuery.textScalerOf(context).scale(14) > 19;
    final ideas =
        people.where((p) => p.kind == StoryKind.idea).length * 2 >
        people.length;
    return StoryGround(
      lean: .35,
      child: Stack(
        children: [
          SingleChildScrollView(
            padding: EdgeInsets.fromLTRB(
              20,
              safe.top + 70,
              20,
              safe.bottom + 20,
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 4),
                  child: Text(
                    ideas ? look.words.ideas : look.words.who,
                    style: type(
                      34,
                      weight: FontWeight.w700,
                      color: look.ink,
                      height: 1.12,
                      tracking: -.95,
                      optical: true,
                    ),
                  ),
                ),
                const SizedBox(height: 3),
                Padding(
                  padding: const EdgeInsets.symmetric(horizontal: 4),
                  child: Text(
                    look.words.asOf(book.place),
                    style: type(15, color: look.quiet, tracking: -.1),
                  ),
                ),
                if (large)
                  _List(around, choose)
                else
                  SizedBox(height: 396, child: _Circle(this)),
                _About(this),
              ],
            ),
          ),
          Positioned(
            top: safe.top + 8,
            left: 20,
            child: StoryRound(Icons.close, look.words.close, doors.close),
          ),
        ],
      ),
    );
  }
}

class _List extends StatelessWidget {
  const _List(this.around, this.choose);
  final List<(StoryPerson, String)> around;
  final ValueChanged<String> choose;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 14,
        children: [
          for (final (person, tie) in around)
            Press(
              '${person.name}, $tie',
              () => choose(person.id),
              radius: 20,
              Row(
                spacing: 14,
                children: [
                  StoryFace(person, size: 52),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Text(
                          person.short,
                          style: type(
                            16,
                            weight: FontWeight.w600,
                            color: look.ink,
                          ),
                        ),
                        Text(tie, style: type(15, color: look.quiet)),
                      ],
                    ),
                  ),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _Circle extends StatelessWidget {
  const _Circle(this.page);
  final PeoplePage page;

  static Map<String, Offset> places(PeoplePage page, Size size) {
    final around = page.around;
    final middle = Offset(size.width / 2, size.height / 2 - 14);
    return {
      page.now.id: middle,
      for (final (i, (person, _)) in around.indexed)
        person.id:
            middle +
            Offset(
              math.cos(-math.pi / 2 + i * math.pi * 2 / around.length) *
                  (size.width / 2 - 50),
              math.sin(-math.pi / 2 + i * math.pi * 2 / around.length) *
                  (size.height / 2 - 54),
            ),
    };
  }

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final at = places(page, box.biggest);
      final ties = {for (final (p, tie) in page.around) p.id: tie};
      return Stack(
        clipBehavior: Clip.none,
        children: [
          Positioned.fill(
            child: TweenAnimationBuilder<double>(
              key: ValueKey(page.now.id),
              tween: Tween(begin: 0, end: 1),
              duration: motion(context, 420),
              curve: curve,
              builder: (context, shown, _) => CustomPaint(
                painter: _Lines(
                  [
                    for (final (p, _) in page.around)
                      (at[page.now.id]!, at[p.id]!),
                  ],
                  shown,
                  StoryLook.of(context).faint,
                ),
              ),
            ),
          ),
          for (final person in page.people)
            if (at[person.id] case final place?)
              _Node(
                key: ValueKey(person.id),
                person: person,
                tie: ties[person.id],
                place: place,
                run: () => page.choose(person.id),
              ),
        ],
      );
    },
  );
}

class _Node extends StatelessWidget {
  const _Node({
    required this.person,
    required this.tie,
    required this.place,
    required this.run,
    super.key,
  });
  final StoryPerson person;
  final String? tie;
  final Offset place;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), middle = tie == null;
    final idea = person.kind == StoryKind.idea;
    final face = idea ? (middle ? 64.0 : 44.0) : (middle ? 88.0 : 56.0);
    final wide = idea && middle ? 126.0 : 112.0;
    return AnimatedPositioned(
      duration: motion(context, 420),
      curve: curve,
      left: place.dx - wide / 2,
      top: place.dy - face / 2,
      width: wide,
      child: Press(
        [person.name, ?tie].join(', '),
        run,
        radius: 24,
        feel: true,
        Column(
          children: [
            if (idea)
              _Idea(person, tall: face, middle: middle)
            else ...[
              Grow(420, child: StoryFace(person, size: face)),
              const SizedBox(height: 6),
            ],
            if (!idea)
              Text(
                person.short,
                textAlign: TextAlign.center,
                maxLines: 2,
                style: type(
                  middle ? 16 : 14,
                  weight: FontWeight.w600,
                  color: look.ink,
                  height: 1.12,
                  tracking: -.2,
                ),
              ),
            if (tie case final tie? when tie.isNotEmpty)
              Padding(
                padding: EdgeInsets.only(top: idea ? 6 : 2),
                child: Text(
                  tie,
                  textAlign: TextAlign.center,
                  maxLines: 2,
                  style: type(
                    13,
                    color: look.quiet,
                    height: 1.16,
                    tracking: -.05,
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class _Idea extends StatelessWidget {
  const _Idea(this.person, {required this.tall, required this.middle});
  final StoryPerson person;
  final double tall;
  final bool middle;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return AnimatedContainer(
      duration: motion(context, 420),
      curve: curve,
      height: tall,
      padding: const EdgeInsets.symmetric(horizontal: 12),
      decoration: BoxDecoration(
        color: middle ? look.button : look.card,
        borderRadius: BorderRadius.circular(tall / 2),
        border: middle ? null : Border.all(color: look.faint),
      ),
      child: Center(
        child: Text(
          person.short,
          textAlign: TextAlign.center,
          maxLines: 2,
          style: type(
            middle ? 18 : 14,
            weight: FontWeight.w600,
            color: middle ? look.onButton : look.ink,
            height: 1.08,
            tracking: middle ? -.5 : -.2,
          ),
        ),
      ),
    );
  }
}

class _Lines extends CustomPainter {
  _Lines(this.lines, this.shown, this.color);
  final List<(Offset, Offset)> lines;
  final double shown;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    for (final (from, to) in lines) {
      final way = to - from, long = way.distance;
      if (long < 90) continue;
      final step = way / long;
      final below = way.dy > 60 && way.dx.abs() < 40;
      final start = from + step * (below ? 80 : 52);
      final end = to - step * (way.dy < -60 && way.dx.abs() < 40 ? 76 : 36);
      if ((end - from).distance < (start - from).distance) continue;
      canvas.drawLine(
        start,
        Offset.lerp(start, end, shown)!,
        Paint()
          ..color = color
          ..strokeWidth = 2
          ..strokeCap = StrokeCap.round,
      );
    }
  }

  @override
  bool shouldRepaint(_Lines old) =>
      old.shown != shown || old.color != color || old.lines != lines;
}

class _About extends StatelessWidget {
  const _About(this.page);
  final PeoplePage page;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), person = page.now;
    final met = look.words.met(
      person.kind == StoryKind.person ? StoryMet.person : StoryMet.idea,
      person.since,
    );
    return Container(
      padding: const EdgeInsets.fromLTRB(20, 18, 20, 8),
      decoration: BoxDecoration(
        color: look.raised,
        borderRadius: BorderRadius.circular(UiCorner.group),
      ),
      child: Arrive(
        child: Column(
          key: ValueKey(person.id),
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(person.name, style: storyTitle(look, 26)),
            const SizedBox(height: 7),
            Text(
              person.line.isEmpty ? '“${person.met}”' : person.line,
              style: type(18, book: true, color: look.told, height: 1.36),
            ),
            const SizedBox(height: 16),
            SeenBars(person.seen, page.book),
            Press(
              met,
              () => page.doors.passage(person.since, 0),
              radius: 12,
              feel: true,
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 46),
                child: Row(
                  children: [
                    Expanded(
                      child: Text(
                        met,
                        style: type(
                          15,
                          weight: FontWeight.w500,
                          color: look.quiet,
                          tracking: -.15,
                        ),
                      ),
                    ),
                    WpGlyph(Icons.chevron_right, size: 16, color: look.quiet),
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
