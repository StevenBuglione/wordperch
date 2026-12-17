part of 'explorer.dart';

class _Relationship extends StatefulWidget {
  const _Relationship(this.d, this.chapter, this.id);
  final Display d;
  final int chapter, id;
  @override
  State<_Relationship> createState() => _RelationshipState();
}

class _RelationshipState extends State<_Relationship> {
  late bool family = widget.id == 2 || widget.chapter < 6;
  bool later = false;

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final people = _Pair(d, family, widget.chapter, (next) {
      if (next != family) {
        setState(() {
          family = next;
          later = false;
        });
      }
    });
    final evidence = _Evidence(
      d,
      family,
      widget.chapter,
      later,
      (value) => setState(() => later = value),
    );
    if (d.wide || d.short) {
      return _ExplorerFrame(
        d,
        Row(
          children: [
            Expanded(
              child: SingleChildScrollView(
                padding: EdgeInsets.symmetric(vertical: d.space * .6),
                child: people,
              ),
            ),
            gap(d.space * 2),
            Expanded(
              child: SingleChildScrollView(
                padding: EdgeInsets.symmetric(vertical: d.space),
                child: evidence,
              ),
            ),
          ],
        ),
        split: true,
      );
    }
    return _ExplorerFrame(
      d,
      Column(children: [people, gap(d.space), evidence]),
    );
  }
}

class _Pair extends StatelessWidget {
  const _Pair(this.d, this.family, this.chapter, this.select);
  final Display d;
  final bool family;
  final int chapter;
  final ValueChanged<bool> select;

  @override
  Widget build(BuildContext context) {
    final height = d.couch
        ? 420.0
        : d.short
        ? 134.0
        : d.wide
        ? (d.h < 700 ? 222.0 : 300.0)
        : d.split
        ? 310.0
        : d.mobile
        ? 166.0
        : 232.0;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Container(
          height: height,
          decoration: pane(radius: 20),
          child: Row(
            children: [
              for (final id in [0, family ? 2 : 1])
                Expanded(
                  child: Press(
                    'Open ${people[id].name}',
                    () => context.read<AppNavigation>().go(
                      Destination.sceneBio,
                      id: id,
                    ),
                    Center(
                      child: Column(
                        mainAxisSize: MainAxisSize.min,
                        children: [
                          PersonBadge(
                            StoryMark.from(people[id].mark),
                            height * .52,
                          ),
                          gap(d.space * .52),
                          text(
                            people[id].name,
                            d.couch
                                ? 49
                                : d.mobile
                                ? 24
                                : 35,
                            book: true,
                          ),
                        ],
                      ),
                    ),
                    radius: 8,
                  ),
                ),
            ],
          ),
        ),
        gap(d.space * .7),
        Container(
          decoration: pane(),
          padding: const EdgeInsets.all(5),
          child: Row(
            children: [
              for (final option in [true, if (chapter >= 6) false])
                Expanded(
                  child: Press(
                    option ? 'Family' : 'Trust',
                    () => select(option),
                    Container(
                      alignment: Alignment.center,
                      height: d.couch ? 72 : 46,
                      decoration: pane(
                        fill: family == option ? white : Colors.transparent,
                        line: Colors.transparent,
                      ),
                      child: text(
                        option ? 'Family' : 'Trust',
                        d.copy,
                        weight: FontWeight.w500,
                        color: family == option ? base : white,
                      ),
                    ),
                    first: d.couch && family == option,
                  ),
                ),
            ],
          ),
        ),
        if (!d.mobile) ...[
          gap(d.space * .7),
          text(
            family
                ? 'Mother and daughter   ·   The harbour map'
                : 'A shared responsibility   ·   The gate key',
            d.caption,
            color: muted,
          ),
        ],
      ],
    );
  }
}

class _Evidence extends StatelessWidget {
  const _Evidence(this.d, this.family, this.chapter, this.later, this.select);
  final Display d;
  final bool family, later;
  final int chapter;
  final ValueChanged<bool> select;

  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final earlier = family ? 0 : 1, clue = family ? 1 : 2;
    final source = later ? 2 : earlier;
    final fact = family
        ? later
              ? 'At the crossing, Mara uses the lesson from the kitchen table.'
              : 'Elin taught her daughter to count the hours before the gate closes.'
        : later
        ? 'With the river rising, Mara leaves Jory in charge of the key.'
        : 'Jory stays at the gate after his watch ends. Nobody asked him to.';
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text(
          family ? 'Mara & Elin' : 'Mara & Jory',
          d.headline,
          book: true,
          height: 1.14,
        ),
        gap(6),
        text('Through Chapter $chapter', d.caption, color: muted),
        gap(d.space * .68),
        Row(
          children: [
            for (final last in [false, if (chapter == 7) true]) ...[
              if (last) gap(d.space * .7),
              Expanded(
                child: Press(
                  'Chapter ${moments[last ? 2 : earlier].chapter}',
                  () => select(last),
                  Container(
                    constraints: BoxConstraints(minHeight: d.couch ? 72 : 50),
                    child: Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        text(
                          'Chapter ${moments[last ? 2 : earlier].chapter}',
                          d.caption,
                          bold: later == last,
                          color: later == last ? gold : muted,
                        ),
                        gap(9),
                        Container(
                          height: later == last ? 3 : 1,
                          color: later == last ? gold : Colors.white24,
                        ),
                      ],
                    ),
                  ),
                  radius: 6,
                ),
              ),
            ],
          ],
        ),
        gap(d.space * .27),
        text(fact, d.copy * 1.19, book: true, height: 1.4),
        action(
          'Read Chapter ${moments[source].chapter} passage',
          Icons.menu_book,
          () => nav.go(Destination.scenePassage, id: source),
          tv: d.couch,
          flat: !d.couch,
          tint: gold,
        ),
        if (chapter == 7) ...[
          Divider(color: Colors.white24, height: d.space),
          gap(d.space * .55),
          text('One interpretation', d.caption, color: gold),
          gap(4),
          text(
            family
                ? 'Mara can still hear her mother’s voice in the way she counts.'
                : 'Mara may trust him because he stayed. His reason for waiting is still unknown.',
            d.copy,
            color: muted,
            height: 1.4,
          ),
          gap(d.space * .5),
          ToolRow(
            d,
            family ? 'How does Elin guide Mara?' : 'Why give Jory the key?',
            () {
              nav.go(
                Destination.kinship,
                idea: Discovery(
                  Destination.kinship,
                  books.first,
                  excerpts[6],
                  family: family,
                ),
              );
            },
            icon: Icons.chat_bubble_outline,
          ),
          gap(d.space * .42),
          ToolRow(
            d,
            entries[clue].$1,
            () => nav.go(Destination.sceneEntry, id: clue),
            subtitle: 'See the object in context',
            icon: Icons.menu_book,
          ),
        ],
      ],
    );
  }
}
