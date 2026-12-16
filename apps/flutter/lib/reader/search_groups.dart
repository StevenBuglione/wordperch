import 'i18n/language.dart';
import 'package:flutter/material.dart';
import '../data/browse.dart';
import '../kit.dart';
import 'collection_page.dart';
import 'components.dart';
import 'inbox.dart';
import 'library_session.dart';
import 'shelves.dart';

class GroupRow extends StatelessWidget {
  const GroupRow(this.session, this.open, this.group, {super.key});
  final LibrarySession session;
  final BookAction open;
  final CollectionRef group;
  @override
  Widget build(BuildContext context) {
    final series = group.type == GroupType.series, cover = group.cover;
    final icon = Icon(
      series ? Icons.collections_bookmark_outlined : Icons.person_outline,
    );
    final count = group.count;
    return ListTile(
      leading: SizedBox(
        width: 40,
        height: 54,
        child: cover == null
            ? icon
            : FutureBuilder(
                future: session.cover(cover),
                builder: (c, s) => s.data == null
                    ? icon
                    : ClipRRect(
                        borderRadius: BorderRadius.circular(4),
                        child: Image(
                          image: s.data!,
                          fit: BoxFit.cover,
                          excludeFromSemantics: true,
                        ),
                      ),
              ),
      ),
      title: Text(group.name, maxLines: 2, overflow: TextOverflow.ellipsis),
      subtitle: Text(
        [
          series ? 'Series' : 'Author',
          if (count != null) '${group.read} of $count read',
        ].join('  ·  '),
      ),
      trailing: const Icon(Icons.chevron_right),
      onTap: () => showGroup(context, session, open, group.type, group.id),
    );
  }
}

class GroupIndex extends StatefulWidget {
  const GroupIndex(
    this.session,
    this.open,
    this.type, {
    this.tab = false,
    super.key,
  });
  final bool tab;
  final LibrarySession session;
  final BookAction open;
  final GroupType type;
  @override
  State<GroupIndex> createState() => _GroupIndex();
}

class _GroupIndex extends State<GroupIndex> {
  late Future<List<CollectionRef>> items = widget.session.browse.index(
    widget.type,
  );
  String query = '';
  @override
  Widget build(BuildContext context) {
    final body = Align(
      alignment: Alignment.topCenter,
      child: ConstrainedBox(
        constraints: const BoxConstraints(maxWidth: 840),
        child: Pending(
          items,
          (list) {
            if (list.isEmpty) {
              return Notice(context.words.clientThereAreNoMatchesInThisLibrary);
            }
            final visible = list
                .where((v) => v.name.toLowerCase().contains(query))
                .toList();
            return Column(
              children: [
                Padding(
                  padding: const EdgeInsets.all(16),
                  child: TextField(
                    decoration: InputDecoration(
                      prefixIcon: Icon(Icons.search),
                      hintText: context.words.clientFindByName,
                    ),
                    onChanged: (v) =>
                        setState(() => query = v.trim().toLowerCase()),
                  ),
                ),
                Expanded(
                  child: visible.isEmpty
                      ? Notice(context.words.clientNoMatches)
                      : ListView.builder(
                          itemCount: visible.length,
                          itemBuilder: (c, i) =>
                              GroupRow(widget.session, widget.open, visible[i]),
                        ),
                ),
              ],
            );
          },
          retry: () => setState(() {
            items = widget.session.browse.index(widget.type);
          }),
        ),
      ),
    );
    if (widget.tab) return body;
    return Subpage(
      widget.type == GroupType.author
          ? context.words.appTabAuthors
          : context.words.appTabSeries,
      body,
    );
  }
}

class RelatedMatches extends StatelessWidget {
  const RelatedMatches(
    this.session,
    this.open,
    this.matches,
    this.suggest, {
    super.key,
  });
  final LibrarySession session;
  final BookAction open;
  final Matches matches;
  final ValueChanged<String> suggest;
  @override
  Widget build(BuildContext context) {
    final result = matches;
    final items = [
      if (result.suggestion case final String q)
        ListTile(
          leading: const Icon(Icons.search),
          title: Text('Search for “$q” instead'),
          onTap: () => suggest(q),
        ),
      for (final group in result.groups) GroupRow(session, open, group),
      for (final person in result.people)
        ListTile(
          leading: const Icon(Icons.auto_stories_outlined),
          title: Text(person['name'] as String),
          subtitle: Text(
            '${person['bookTitle']} · Chapter ${person['firstChapter']}',
          ),
          trailing: const Icon(Icons.chevron_right),
          onTap: () =>
              fromAccount(context, session, person['bookId'] as String, open),
        ),
    ];
    if (items.isEmpty) return const SizedBox.shrink();
    final d = displayOf(context);
    return Padding(
      padding: EdgeInsets.fromLTRB(d.inset, 0, d.inset, 18),
      child: Column(
        children: [
          for (final item in items.take(3)) item,
          if (items.length > 3)
            ExpansionTile(
              title: Text('${items.length - 3} more matches'),
              children: items.skip(3).toList(),
            ),
          gap(14),
        ],
      ),
    );
  }
}
