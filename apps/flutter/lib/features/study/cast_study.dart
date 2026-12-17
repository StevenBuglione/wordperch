part of 'explorer.dart';

const _castRoutes = {
  Destination.scenePeople,
  Destination.scenePerson,
  Destination.sceneConnections,
  Destination.sceneLife,
  Destination.sceneLore,
};

const _questions = [
  'Why does the map matter?',
  'What does the key mean?',
  'Why teach Mara the tides?',
];
const _readings = [
  'The map gives Mara something the bell can’t. It tells her how much time is left before the river closes the gate.',
  'Jory chose to stay when he could have left. By giving him the key, Mara makes that private promise a shared responsibility.',
  'Elin turns an ordinary map into a clock Mara can carry. At the river, that childhood lesson becomes a way to protect Jory.',
];
const _events = [
  [
    (0, 'Learns to read the tide lines'),
    (1, 'Finds Jory still on watch'),
    (2, 'Leaves him the key'),
  ],
  [(1, 'Stays after his watch ends'), (2, 'Takes the key from Mara')],
  [(0, 'Teaches Mara to read the map'), (2, 'Mara remembers her lesson')],
];

/// Study uses the brief profile before offering a full biography.
class _CastStudy extends StatelessWidget {
  const _CastStudy(this.d, this.page, this.i);
  final Display d;
  final Destination page;
  final int i;

  double get size => d.couch
      ? 36
      : d.split
      ? 23
      : d.short
      ? 17
      : 18;
  double get width => d.short
      ? 726
      : d.couch
      ? 1240
      : d.split
      ? 692
      : 524;
  Widget heading(String caption, String title, [String? body]) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      text(caption, d.caption, color: gold, weight: FontWeight.w500),
      gap(d.space * .45),
      text(
        title,
        d.couch
            ? 73
            : d.split
            ? 49
            : d.short
            ? 30
            : d.w < 380
            ? 32
            : 36,
        book: true,
        height: 1.1,
      ),
      if (body != null) ...[
        gap(d.space * .74),
        text(body, size, color: muted, height: 1.44),
      ],
    ],
  );

  Widget profile(
    int id,
    String caption,
    AppNavigation nav, {
    bool first = false,
  }) {
    final person = people[id];
    return Press(
      person.name,
      () => nav.go(Destination.scenePerson, id: id),
      Padding(
        padding: EdgeInsets.symmetric(vertical: d.space * .5, horizontal: 6),
        child: Row(
          children: [
            PersonBadge(
              StoryMark.from(person.mark),
              d.couch
                  ? 100
                  : d.split
                  ? 78
                  : d.short
                  ? 48
                  : 64,
            ),
            gap(d.space * .8),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  text(person.name, size + 2, weight: FontWeight.w500),
                  text(caption, d.caption, color: muted),
                ],
              ),
            ),
            WpGlyph(Icons.chevron_right, size: d.caption + 2, color: muted),
          ],
        ),
      ),
      radius: 18,
      first: d.couch && first,
    );
  }

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final person = people[i], source = person.source;
    final related = person.relation;
    final children = <Widget>[];
    switch (page) {
      case Destination.scenePeople:
        children.addAll([
          heading('In this book', 'Who’s who'),
          gap(d.space),
          for (final (id, p) in people.indexed)
            profile(id, p.role, nav, first: id == 0),
        ]);
      case Destination.scenePerson:
        children.addAll([
          heading(person.role, person.name, person.detail),
          action(
            'Full biography',
            Icons.menu_book,
            () => nav.go(Destination.sceneBio, id: i),
            flat: true,
            tint: gold,
            tv: d.couch,
          ),
          gap(d.space * .6),
          action(
            'Read Chapter ${moments[source].chapter} passage',
            Icons.menu_book,
            () => nav.go(Destination.scenePassage, id: source),
            flat: !d.couch,
            first: d.couch,
            tint: gold,
            tv: d.couch,
          ),
          gap(d.space),
          Wrap(
            spacing: d.space * .5,
            runSpacing: 8,
            children: [
              action(
                'Connections',
                Icons.people_outline,
                () => nav.go(Destination.sceneConnections, id: i),
                tv: d.couch,
              ),
              action(
                'Timeline',
                Icons.history,
                () => nav.go(Destination.sceneLife, id: i),
                tv: d.couch,
              ),
            ],
          ),
          gap(d.space),
          action(
            _questions[i],
            Icons.auto_awesome_outlined,
            () => nav.go(Destination.sceneLore, id: i),
            flat: !d.couch,
            tv: d.couch,
            tint: gold,
          ),
          profile(related, person.connection, nav),
        ]);
      case Destination.sceneConnections:
        children.addAll([
          heading('Who’s who', 'Connections'),
          gap(d.space * (d.split ? 2 : 1)),
          _Connections(d, i),
        ]);
      case Destination.sceneLife:
        children.addAll([
          heading('${person.name} · Timeline', 'So far'),
          gap(d.space),
          for (final (index, (event, title)) in _events[i].indexed) ...[
            if (index > 0) const Divider(color: Colors.white12),
            Press(
              title,
              () => nav.go(Destination.scenePassage, id: event),
              Padding(
                padding: EdgeInsets.symmetric(
                  vertical: d.space * .75,
                  horizontal: 10,
                ),
                child: Row(
                  children: [
                    WpGlyph(Icons.menu_book, size: d.caption + 6, color: gold),
                    gap(d.space),
                    Expanded(child: text(title, size)),
                    gap(6),
                    text(
                      'Ch. ${moments[event].chapter}',
                      d.caption,
                      color: muted,
                    ),
                  ],
                ),
              ),
              radius: 16,
              first: d.couch && index == 0,
            ),
          ],
        ]);
      case Destination.sceneLore:
        children.addAll([
          heading(
            '${person.name} · Interpretation',
            _questions[i],
            _readings[i],
          ),
          gap(d.space),
          text('From the book', d.caption, color: gold),
          gap(d.space * .45),
          text(moments[source].passage, size, book: true, height: 1.34),
          gap(d.space),
          action(
            'Back to ${person.name}',
            Icons.chevron_left,
            nav.back,
            primary: true,
            tv: d.couch,
            first: d.couch,
          ),
        ]);
      default:
        throw StateError('Unsupported study page');
    }
    return StudyStage(
      d,
      child: Center(
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: width),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              const SizedBox(width: double.infinity),
              ...children,
            ],
          ),
        ),
      ),
    );
  }
}

class _Connections extends StatelessWidget {
  const _Connections(this.d, this.selected);
  final Display d;
  final int selected;

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final wide = d.split;
    final diameter = wide ? (d.couch ? 184.0 : 140.0) : 76.0;
    Widget node(int id) {
      final p = people[id];
      final badge = PersonBadge(StoryMark.from(p.mark), diameter);
      return Press(
        p.name,
        () {
          nav.back();
          nav.go(Destination.scenePerson, id: id);
        },
        Padding(
          padding: EdgeInsets.all(wide ? 14 : 5),
          child: wide
              ? Column(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    badge,
                    gap(d.space * .5),
                    text(p.name, d.couch ? 39 : 26, book: true),
                  ],
                )
              : Row(
                  children: [
                    DecoratedBox(
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        border: id == selected
                            ? Border.all(color: gold, width: 3)
                            : null,
                      ),
                      child: badge,
                    ),
                    gap(d.space),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          text(p.name, 21, weight: FontWeight.w500),
                          text(p.role, d.caption, color: muted),
                        ],
                      ),
                    ),
                    WpGlyph(
                      Icons.chevron_right,
                      size: d.caption + 4,
                      color: muted,
                    ),
                  ],
                ),
        ),
        first: d.couch && id == selected,
        radius: 18,
      );
    }

    Widget line(bool family) => CustomPaint(
      painter: _LinkLine(wide, family),
      size: wide ? Size(double.infinity, d.space) : Size(diameter + 10, 44),
    );
    if (wide) {
      return Row(
        children: [
          for (final id in [2, 0, 1]) ...[
            if (id != 2)
              Expanded(
                child: Padding(
                  padding: EdgeInsets.only(bottom: d.space * 2),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      text(
                        id == 0 ? 'Mother of' : 'Trusts',
                        d.caption,
                        color: gold,
                        align: TextAlign.center,
                      ),
                      line(id == 0),
                    ],
                  ),
                ),
              ),
            node(id),
          ],
        ],
      );
    }
    return Column(
      children: [
        for (final id in [2, 0, 1]) ...[
          if (id != 2)
            Row(
              children: [
                line(id == 0),
                gap(d.space),
                Expanded(
                  child: text(
                    id == 0 ? 'Mother and daughter' : 'Entrusts the key to',
                    d.caption,
                    color: gold,
                  ),
                ),
              ],
            ),
          node(id),
        ],
      ],
    );
  }
}

/// Family is a solid line. The dashed story link does not imply kinship.
class _LinkLine extends CustomPainter {
  const _LinkLine(this.wide, this.family);
  final bool wide, family;
  @override
  void paint(Canvas canvas, Size size) {
    final stroke = Paint()
      ..color = gold
      ..strokeWidth = 2;
    Offset point(double t) => wide
        ? Offset((size.width - 6) * t, size.height * .56)
        : Offset(size.width * .5, size.height * t);
    final count = wide ? 12 : 5;
    if (family) {
      canvas.drawLine(point(0), point(1), stroke);
    } else {
      for (int j = 0; j < count; j++) {
        canvas.drawLine(point(j / count), point((j + .56) / count), stroke);
      }
    }
    if (wide) {
      for (final y in [-7.0, 7.0]) {
        canvas.drawLine(point(1), point(1) + Offset(-9, y), stroke);
      }
    }
  }

  @override
  bool shouldRepaint(_LinkLine old) => old.wide != wide || old.family != family;
}
