import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/discovery.dart';
import '../../kit.dart';
import '../../ui/whole_label.dart';
import '../../ui/wp_glyph.dart';
import '../account_controls.dart';
import '../components.dart';
import '../i18n/language.dart';
import '../library_session.dart';
import '../settings/heading.dart';
import '../settings/phone_rows.dart';
import 'rule_pages.dart';

class Membership extends StatefulWidget {
  const Membership(this.session, this.book, {super.key, required this.lists});
  final LibrarySession session;
  final String book;
  final bool lists;
  @override
  State<Membership> createState() => _Membership();
}

class _Membership extends State<Membership> {
  final name = TextEditingController();
  @override
  void dispose() {
    name.dispose();
    super.dispose();
  }

  Future<List<Json>> fetch() async {
    final repo = widget.session.shelves;
    if (widget.lists) return repo.lists(book: widget.book);
    final data = await repo.shelves(book: widget.book);
    return items(data, 'mine').where((e) => e['kind'] == 'collection').toList();
  }

  @override
  Widget build(BuildContext context) {
    final lists = widget.lists;
    final repo = widget.session.shelves;
    final title = lists
        ? context.words.libraryMenuNewList
        : context.words.libraryShelfNewCollection;
    return AccountPanel<List<Json>>(
      lists
          ? context.words.libraryMenuAddToList
          : context.words.libraryMenuAddToCollection,
      fetch,
      (context, rows, update) {
        void apply([Json? entry]) => update(() async {
          final value = name.text.trim();
          if (entry == null && value.isEmpty) return rows;
          if (widget.session.api.isDisplay) return rows;
          if (lists) {
            final result = await repo.updateList(
              widget.book,
              title: entry == null ? value : null,
              list: entry,
            );
            if (entry == null && mounted) name.clear();
            widget.session.refresh();
            return result;
          }
          final collection =
              entry ?? await repo.save({'name': value, 'kind': 'collection'});
          if (entry == null && mounted) name.clear();
          try {
            await repo.change(
              collection['id'] as String,
              widget.book,
              remove: entry?['holds'] == true,
            );
          } finally {
            widget.session.refresh();
          }
          return fetch();
        });
        if (displayOf(context).mobile) {
          return ListView(
            keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
            padding: accountInsets(context) + HeadingRoom.inset(context),
            children: [
              PhoneGroup([
                ListenableBuilder(
                  listenable: name,
                  builder: (context, _) => RuleField(
                    title,
                    input: name,
                    done: (_) => apply(),
                    end: name.text.trim().isEmpty
                        ? null
                        : IconButton(
                            tooltip: context.words.settingsAdd,
                            icon: const WpGlyph(Icons.add),
                            onPressed: apply,
                          ),
                  ),
                ),
              ]),
              if (rows.isNotEmpty)
                PhoneGroup([
                  for (final row in rows)
                    PhoneRow(
                      row[lists ? 'title' : 'name'] as String,
                      disclosure: false,
                      selected: row[lists ? 'has' : 'holds'] == true,
                      trailing: PhoneCheck(
                        row[lists ? 'has' : 'holds'] == true,
                      ),
                      onTap: () => apply(row),
                    ),
                ]),
            ],
          );
        }
        return ListView(
          padding: flowInsets(context, const EdgeInsets.all(18)),
          children: [
            for (final row in rows)
              CheckboxListTile(
                value: row[lists ? 'has' : 'holds'] == true,
                title: Text(row[lists ? 'title' : 'name'] as String),
                onChanged: (_) => apply(row),
              ),
            gap(16),
            Row(
              children: [
                Expanded(
                  child: TextField(
                    controller: name,
                    decoration: labelled(context, title),
                    onSubmitted: (_) => apply(),
                  ),
                ),
                gap(8),
                action(context.words.settingsAdd, Icons.add, apply),
              ],
            ),
          ],
        );
      },
    );
  }
}
