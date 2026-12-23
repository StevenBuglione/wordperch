import 'package:material_ui/material_ui.dart';

import '../data/browse.dart';
import '../ui/typography.dart';
import '../ui/wp_glyph.dart';
import 'collection_chrome.dart';
import 'collection_page.dart';
import 'components.dart';
import 'i18n/language.dart';
import 'library_session.dart';
import 'page_top.dart';
import 'phone_chrome.dart';
import 'settings/heading.dart';
import 'shelves.dart';

class GroupRow extends StatelessWidget {
  const GroupRow(this.session, this.open, this.group, {super.key});
  final LibrarySession session;
  final BookAction open;
  final CollectionRef group;
  @override
  Widget build(BuildContext context) {
    final series = group.type == GroupType.series, cover = group.cover;
    final icon = WpGlyph(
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
      trailing: const WpGlyph(Icons.chevron_right),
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
    final title = widget.type == GroupType.author
        ? context.words.appTabAuthors
        : context.words.appTabSeries;
    final heading = widget.tab && displayOf(context).mobile;
    Widget body(BuildContext context, double status) => Align(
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
            return CustomScrollView(
              slivers: [
                const SliverToBoxAdapter(child: HeadingRoom()),
                if (status > 0) StatusRoom(status),
                if (heading)
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.fromLTRB(20, 7, 20, 0),
                      child: Row(
                        children: [
                          Expanded(
                            child: Semantics(
                              header: true,
                              child: PhoneTitle(
                                title,
                                landscape: displayOf(context).short,
                              ),
                            ),
                          ),
                          ?PhoneChrome.accountOf(context),
                        ],
                      ),
                    ),
                  ),
                SliverToBoxAdapter(
                  child: Padding(
                    padding: const EdgeInsets.all(16),
                    child: TextField(
                      decoration: InputDecoration(
                        prefixIcon: const WpGlyph(Icons.search),
                        hintText: context.words.clientFindByName,
                      ),
                      onChanged: (v) =>
                          setState(() => query = v.trim().toLowerCase()),
                    ),
                  ),
                ),
                if (visible.isEmpty)
                  SliverFillRemaining(
                    hasScrollBody: false,
                    child: Notice(context.words.clientNoMatches),
                  )
                else
                  SliverList.builder(
                    itemCount: visible.length,
                    itemBuilder: (_, i) =>
                        GroupRow(widget.session, widget.open, visible[i]),
                  ),
                if (widget.tab)
                  SliverToBoxAdapter(
                    child: SizedBox(height: PhoneChrome.clearanceOf(context)),
                  )
                else
                  const SliverToBoxAdapter(child: CollectionClearance()),
              ],
            );
          },
          retry: () => setState(() {
            items = widget.session.browse.index(widget.type);
          }),
        ),
      ),
    );
    if (widget.tab) return ReachTop(body);
    return Subpage.flowing(title, (context) => body(context, 0));
  }
}
