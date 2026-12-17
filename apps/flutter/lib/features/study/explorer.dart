import '../../ui/person_badge.dart';
import 'person_link.dart';
import '../../ui/wp_glyph.dart';
import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/explorer.dart';
import '../../catalog/samples.dart';
import '../../kit.dart';
import '../../books.dart' show books, excerpts;
import '../../presets.dart';
import '../../ui/tool_page.dart';
import '../library/covers.dart';
import '../library/reading_list.dart';
import '../ideas/discovery.dart';

part 'explorer_frame.dart';

const explorerRoutes = {
  Destination.sceneExplore,
  Destination.scenePeople,
  Destination.scenePerson,
  Destination.sceneBio,
  Destination.sceneInquiry,
  Destination.sceneEntry,
  Destination.scenePassage,
  Destination.sceneConnections,
  Destination.sceneBond,
  Destination.sceneLife,
  Destination.sceneLore,
};
const _topics = ['Trust', 'Family'];

class Explorer extends StatelessWidget {
  const Explorer(this.d, this.route, this.id, {super.key});
  final Display d;
  final Destination route;
  final int id;
  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingList>();
    final n = context.read<AppNavigation>();
    final chapter = r.finished(0)
        ? 7
        : r.started(0)
        ? r.at(0).chapter + 1
        : 1;
    final i = id % 3;
    final subtitle = 'Through Chapter $chapter';
    final peoplePages = {Destination.scenePeople, Destination.sceneExplore};
    if (peoplePages.contains(route)) return _Index(d, chapter);
    if (route == Destination.scenePassage) {
      final m = moments[i];
      if (m.chapter > chapter) return _Index(d, chapter);
      return ToolPage(
        d,
        'The River Gate   ·   Chapter ${m.chapter}',
        m.title,
        m.detail,
        icon: Icons.format_quote,
        controls: [
          SelectableText(
            m.passage,
            style: type(d.meta * 1.4, book: true, height: 1.46),
          ),
          ToolRow(
            d,
            'Open chapter',
            () {
              n.data.choose(0, m.chapter - 1);
              n.go(Destination.page);
            },
            icon: Icons.menu_book,
            first: true,
          ),
          ToolRow(d, 'Save to Notebook', () {
            n.data.contextBook = 0;
            n.data.create(
              m.title,
              '“${m.passage}”\n— The River Gate · Chapter ${m.chapter}',
            );
            n.open(Scene.blank);
          }, icon: Icons.edit_note),
        ],
      );
    }
    if (chapter < (i == 1 ? 6 : 2) && route != Destination.sceneEntry) {
      return _Index(d, chapter);
    }
    if (route == Destination.sceneEntry || route == Destination.sceneLore) {
      final (title, description, source, who) = entries[i];
      if (moments[source].chapter > chapter) return _Index(d, chapter);
      return ToolPage(
        d,
        'Story guide   ·   $subtitle',
        title,
        description,
        controls: [_Source(d, source), PersonLink(d, who)],
      );
    }
    if (route == Destination.sceneInquiry) {
      final (title, answer, source) = inquiries[id % inquiries.length];
      if (chapter < 7) return _Index(d, chapter);
      return ToolPage(
        d,
        'AI interpretation   ·   $subtitle',
        title,
        answer,
        icon: Icons.auto_awesome_outlined,
        controls: [
          _Source(d, source),
          text('Follow up', d.sectionSize, bold: true),
          _Inquiry(d, (id + 3) % 6),
          PersonLink(d, i),
          ToolRow(d, 'Ask a follow-up', () {
            n.data.contextBook = 0;
            n.open(Scene.ask);
          }, icon: Icons.chat_bubble_outline),
        ],
      );
    }
    if (route == Destination.sceneBond ||
        route == Destination.sceneConnections) {
      return _Relationship(d, chapter, i);
    }
    return _Biography(d, i, chapter);
  }
}

class _Index extends StatefulWidget {
  const _Index(this.d, this.chapter);
  final Display d;
  final int chapter;
  @override
  State<_Index> createState() => _IndexState();
}

class _IndexState extends State<_Index> {
  String query = '';
  int category = 0;
  @override
  Widget build(BuildContext context) {
    final d = widget.d, n = context.read<AppNavigation>();
    final searching = query.trim().isNotEmpty;
    bool match(String v) =>
        v.toLowerCase().contains(query.toLowerCase().trim());
    final results = <Widget>[
      for (final (i, p) in people.indexed)
        if ((searching || category == 0) &&
            match('${p.name} ${p.role}') &&
            widget.chapter >= (i == 1 ? 6 : 2))
          PersonLink(d, i),
      for (final (i, lore) in entries.indexed)
        if ((searching || category == (i == 0 ? 1 : 2)) &&
            match(lore.$1) &&
            moments[lore.$3].chapter <= widget.chapter)
          ToolRow(
            d,
            lore.$1,
            () => n.go(Destination.sceneEntry, id: i),
            icon: i == 0 ? Icons.location_on_outlined : Icons.key_outlined,
          ),
    ];
    return _ExplorerFrame(
      d,
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          text(
            'The River Gate    ·    Through Chapter ${widget.chapter}',
            d.caption,
            color: gold,
          ),
          gap(d.space * .48),
          text('Book explorer', d.headline, book: true),
          gap(d.space * .48),
          if (!d.couch)
            TextField(
              onChanged: (s) => setState(() => query = s),
              decoration: InputDecoration(
                hintText: 'Find a person, place or object',
                prefixIcon: const WpGlyph(Icons.search),
                filled: true,
                fillColor: glass,
                border: OutlineInputBorder(
                  borderRadius: BorderRadius.circular(24),
                  borderSide: BorderSide.none,
                ),
              ),
            ),
          if (!searching)
            Padding(
              padding: EdgeInsets.symmetric(vertical: d.space * .8),
              child: Wrap(
                spacing: d.space * .55,
                runSpacing: 8,
                children: [
                  for (final (i, label) in [
                    'People',
                    'Places',
                    'Objects',
                  ].indexed)
                    Press(
                      label,
                      () => setState(() => category = i),
                      Container(
                        constraints: const BoxConstraints(minHeight: 44),
                        padding: EdgeInsets.symmetric(
                          horizontal: d.space * .84,
                          vertical: d.space * .59,
                        ),
                        decoration: pane(fill: category == i ? white : glass),
                        child: Text(
                          label,
                          style: type(
                            d.copy,
                            color: category == i ? base : white,
                          ),
                        ),
                      ),
                    ),
                ],
              ),
            )
          else
            gap(d.space),
          if (results.isEmpty)
            text(
              'No matches through Chapter ${widget.chapter}.',
              d.copy,
              color: muted,
            )
          else
            ...results,
        ],
      ),
      browsing: true,
    );
  }
}

class _Source extends StatelessWidget {
  const _Source(this.d, this.id);
  final Display d;
  final int id;
  @override
  Widget build(BuildContext context) => ToolRow(
    d,
    moments[id].title,
    () => context.read<AppNavigation>().go(Destination.scenePassage, id: id),
    icon: Icons.format_quote,
    subtitle: 'Chapter ${moments[id].chapter} · View passage',
  );
}

class _Inquiry extends StatelessWidget {
  const _Inquiry(this.d, this.id);
  final Display d;
  final int id;
  @override
  Widget build(BuildContext context) => ToolRow(
    d,
    inquiries[id].$1,
    () => context.read<AppNavigation>().go(Destination.sceneInquiry, id: id),
    icon: Icons.auto_awesome_outlined,
  );
}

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
    final d = widget.d, other = family ? 2 : 1;
    final source = later
        ? 2
        : family
        ? 0
        : 1;
    return ToolPage(
      d,
      'Relationships',
      _topics[family ? 1 : 0],
      moments[source].detail,
      lead: Row(
        children: [
          _Node(d, 0),
          const Expanded(child: Divider(color: gold)),
          _Node(d, other),
        ],
      ),
      controls: [
        if (widget.chapter >= 6)
          ToolRow(
            d,
            family ? 'Explore trust' : 'Explore family',
            () => setState(() {
              family = !family;
              later = false;
            }),
            icon: Icons.swap_horiz,
          ),
        if (widget.chapter == 7)
          ToolRow(
            d,
            'Later evidence',
            () => setState(() => later = !later),
            checked: later,
          ),
        _Source(d, source),
        if (widget.chapter == 7) _Inquiry(d, other),
      ],
    );
  }
}

class _Node extends StatelessWidget {
  const _Node(this.d, this.id);
  final Display d;
  final int id;
  @override
  Widget build(BuildContext context) => Press(
    people[id].name,
    () => context.read<AppNavigation>().go(Destination.sceneBio, id: id),
    Column(
      children: [
        PersonBadge(
          StoryMark.from(people[id].mark),
          d.couch
              ? 132
              : d.split
              ? 100
              : 76,
        ),
        gap(8),
        text(people[id].name, d.meta * 1.2, book: true),
      ],
    ),
  );
}
