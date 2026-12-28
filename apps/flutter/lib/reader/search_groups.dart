import 'package:material_ui/material_ui.dart';

import '../data/browse.dart';
import '../data/catalog.dart';
import '../kit.dart';
import '../ui/wp_glyph.dart';
import 'collection_page.dart';
import 'components.dart';
import 'cover_slot.dart';
import 'front/couch/groups.dart';
import 'front/groups_page.dart';
import 'i18n/language.dart';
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
    final icon = WpGlyph(
      series ? Icons.auto_awesome_motion_outlined : Icons.history_edu_outlined,
    );
    final count = group.count;
    final phone = displayOf(context).mobile;
    return ListTile(
      minTileHeight: phone ? 72 : null,
      leading: SizedBox(
        width: 40,
        height: 54,
        child: cover == null
            ? icon
            : FutureBuilder(
                future: session.cover(
                  cover,
                  (54 * MediaQuery.devicePixelRatioOf(context)).ceil(),
                ),
                builder: (c, s) => s.data == null
                    ? icon
                    : CoverSlot(
                        session,
                        CoverRef(id: cover, title: group.name),
                        const Size(40, 54),
                        (context, size) => ClipRRect(
                          borderRadius: BorderRadius.circular(4),
                          child: SizedBox.fromSize(
                            size: size,
                            child: Image(
                              image: s.data!,
                              fit: BoxFit.cover,
                              excludeFromSemantics: true,
                            ),
                          ),
                        ),
                      ),
              ),
      ),
      title: Text(group.name, maxLines: 2, overflow: TextOverflow.ellipsis),
      subtitle: Text(
        [
          series
              ? context.words.settingsSeries
              : context.words.librarySortAuthor,
          if (count != null)
            context.words.librarySeriesReadOf(group.read, count),
        ].join('  ·  '),
      ),
      trailing: WpGlyph(
        Icons.chevron_right,
        size: phone ? 18 : null,
        color: phone ? Tones.of(context).secondary : null,
      ),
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
    final display = displayOf(context);
    if (display.couch) {
      return CouchGroups(widget.session, widget.open, widget.type);
    }
    return FrontGroups(
      widget.session,
      widget.open,
      widget.type,
      tab: widget.tab,
    );
  }
}
